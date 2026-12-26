//! Headless CLI for `cuefx` cut-accurate transitions, micro-SFX, and timeline stems.

mod mcp;

use clap::{Parser, Subcommand, ValueEnum};
use cuefx_core::{
    render_cue, render_timeline, transform_buffer, CuePreset, TimelineSheet, TransformMode,
};
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use serde::Serialize;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "cuefx",
    version,
    about = "Procedural cut-accurate transitions & micro-SFX generator (zero bundled WAVs)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Render a single .json cue preset to a stereo WAV file.
    Render {
        preset: PathBuf,
        output: PathBuf,
        #[arg(long)]
        duration_ms: Option<f64>,
        /// Compute exact duration from tempo (pairs with --bars).
        #[arg(long)]
        bpm: Option<f64>,
        /// Number of 4/4 bars when using --bpm (e.g. 0.5, 1, 2, 4).
        #[arg(long)]
        bars: Option<f64>,
        /// Generate N uniquely seeded variations (appends _v1, _v2, ...).
        #[arg(long, default_value_t = 1)]
        variations: u32,
        #[arg(long, default_value_t = 48_000)]
        sample_rate: u32,
        #[arg(long)]
        seed: Option<u64>,
        #[arg(long, value_enum, default_value_t = BitDepth::Int24)]
        bit_depth: BitDepth,
        #[arg(long)]
        json: bool,
    },
    /// Render a JSON timeline cue sheet into one sample-accurate stereo SFX stem.
    Timeline {
        sheet: PathBuf,
        output: PathBuf,
        #[arg(long, value_enum, default_value_t = BitDepth::Int24)]
        bit_depth: BitDepth,
        #[arg(long)]
        json: bool,
    },
    /// Transform an existing WAV clip into a custom transition/SFX.
    Transform {
        input: PathBuf,
        output: PathBuf,
        #[arg(long, value_enum)]
        mode: TransformArg,
        #[arg(long, default_value_t = -1.0)]
        peak_db: f32,
        #[arg(long, value_enum, default_value_t = BitDepth::Int24)]
        bit_depth: BitDepth,
        #[arg(long)]
        json: bool,
    },
    /// Inspect, list, or create preset JSON files.
    Preset {
        #[command(subcommand)]
        action: PresetCommands,
    },
    /// Serve MCP (JSON-RPC 2.0) over stdin and stdout.
    Mcp,
}

#[derive(Subcommand)]
enum PresetCommands {
    Init {
        path: PathBuf,
    },
    Show {
        path: PathBuf,
    },
    /// List preset JSON files in a directory (auto-detects Homebrew pkgshare when omitted).
    List {
        dir: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum BitDepth {
    #[value(name = "16")]
    Int16,
    #[value(name = "24")]
    Int24,
    #[value(name = "32f")]
    Float32,
}

impl BitDepth {
    pub(crate) fn as_label(self) -> &'static str {
        match self {
            BitDepth::Int16 => "16-bit int",
            BitDepth::Int24 => "24-bit int",
            BitDepth::Float32 => "32-bit float",
        }
    }
}

#[derive(Serialize)]
pub(crate) struct RenderReport {
    pub(crate) preset: String,
    pub(crate) preset_name: String,
    pub(crate) output: String,
    pub(crate) bit_depth: String,
    pub(crate) sample_rate: u32,
    pub(crate) frames: usize,
    pub(crate) duration_ms: f64,
    pub(crate) peak_offset_ms: f64,
    pub(crate) peak_db: f32,
    pub(crate) seed: u64,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum TransformArg {
    ReverseSwell,
    TapeStop,
    FilterWhoosh,
    Stutter,
}

impl From<TransformArg> for TransformMode {
    fn from(m: TransformArg) -> Self {
        match m {
            TransformArg::ReverseSwell => TransformMode::ReverseSwell,
            TransformArg::TapeStop => TransformMode::TapeStop,
            TransformArg::FilterWhoosh => TransformMode::FilterWhoosh,
            TransformArg::Stutter => TransformMode::Stutter,
        }
    }
}

pub(crate) fn read_wav_stereo(path: &Path) -> Result<(Vec<(f32, f32)>, u32), String> {
    let mut reader =
        WavReader::open(path).map_err(|e| format!("failed to open WAV {}: {e}", path.display()))?;
    let spec = reader.spec();
    let channels = spec.channels as usize;
    if channels == 0 || channels > 2 {
        return Err(format!(
            "unsupported channel count: {channels} (expected mono or stereo)"
        ));
    }
    let samples: Vec<f32> = match spec.sample_format {
        SampleFormat::Float => reader
            .samples::<f32>()
            .map(|s| s.map_err(|e| format!("read error: {e}")))
            .collect::<Result<_, _>>()?,
        SampleFormat::Int => {
            let max_val = (1_i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| {
                    s.map(|v| v as f32 / max_val)
                        .map_err(|e| format!("read error: {e}"))
                })
                .collect::<Result<_, _>>()?
        }
    };
    let mut stereo = Vec::with_capacity(samples.len() / channels);
    if channels == 1 {
        for s in samples {
            stereo.push((s, s));
        }
    } else {
        for &[l, r] in samples.as_chunks::<2>().0 {
            stereo.push((l, r));
        }
    }
    Ok((stereo, spec.sample_rate))
}

fn print_line_safe(line: &str) -> Result<(), String> {
    let mut out = io::stdout().lock();
    match writeln!(out, "{line}") {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(format!("stdout error: {e}")),
    }
}

pub(crate) fn write_wav(
    path: &Path,
    buf: &[(f32, f32)],
    sample_rate: u32,
    depth: BitDepth,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create dir {}: {e}", parent.display()))?;
        }
    }
    let spec = match depth {
        BitDepth::Int16 => WavSpec {
            channels: 2,
            sample_rate,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        },
        BitDepth::Int24 => WavSpec {
            channels: 2,
            sample_rate,
            bits_per_sample: 24,
            sample_format: SampleFormat::Int,
        },
        BitDepth::Float32 => WavSpec {
            channels: 2,
            sample_rate,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        },
    };
    let mut writer = WavWriter::create(path, spec)
        .map_err(|e| format!("failed to create WAV {}: {e}", path.display()))?;

    for &(l, r) in buf {
        match depth {
            BitDepth::Int16 => {
                let scale = i16::MAX as f32;
                writer
                    .write_sample((l.clamp(-1.0, 1.0) * scale).round() as i16)
                    .map_err(|e| format!("write error: {e}"))?;
                writer
                    .write_sample((r.clamp(-1.0, 1.0) * scale).round() as i16)
                    .map_err(|e| format!("write error: {e}"))?;
            }
            BitDepth::Int24 => {
                let scale = 8_388_607.0_f32;
                writer
                    .write_sample((l.clamp(-1.0, 1.0) * scale).round() as i32)
                    .map_err(|e| format!("write error: {e}"))?;
                writer
                    .write_sample((r.clamp(-1.0, 1.0) * scale).round() as i32)
                    .map_err(|e| format!("write error: {e}"))?;
            }
            BitDepth::Float32 => {
                writer
                    .write_sample(l)
                    .map_err(|e| format!("write error: {e}"))?;
                writer
                    .write_sample(r)
                    .map_err(|e| format!("write error: {e}"))?;
            }
        }
    }
    writer
        .finalize()
        .map_err(|e| format!("failed to finalize WAV: {e}"))
}

pub(crate) fn variation_path(base: &Path, index: u32, count: u32) -> PathBuf {
    if count <= 1 {
        return base.to_path_buf();
    }
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("cue");
    let ext = base.extension().and_then(|s| s.to_str()).unwrap_or("wav");
    base.with_file_name(format!("{stem}_v{}.{ext}", index + 1))
}

pub(crate) fn default_presets_dir() -> PathBuf {
    let local = PathBuf::from("presets");
    if local.is_dir() {
        return local;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(share) = exe
            .parent()
            .and_then(Path::parent)
            .map(|p| p.join("share/cuefx/presets"))
        {
            if share.is_dir() {
                return share;
            }
        }
    }
    local
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Render {
            preset: preset_path,
            output,
            duration_ms,
            bpm,
            bars,
            variations,
            sample_rate,
            seed,
            bit_depth,
            json,
        } => {
            let preset = CuePreset::load_json(&preset_path)?;
            let computed_ms = match (bpm, bars) {
                (Some(b), Some(n)) if b.is_finite() && b > 0.0 && n.is_finite() && n > 0.0 => {
                    Some((60_000.0 / b) * 4.0 * n)
                }
                (Some(_), Some(_)) => {
                    return Err("--bpm and --bars must be finite numbers > 0".to_string());
                }
                (Some(_), None) | (None, Some(_)) => {
                    return Err("specify both --bpm and --bars together".to_string());
                }
                _ => duration_ms,
            };
            let count = variations.max(1);
            let base_seed = seed.unwrap_or(preset.seed);
            let mut reports = Vec::with_capacity(count as usize);

            for v in 0..count {
                let out_path = variation_path(&output, v, count);
                let cur_seed = base_seed.wrapping_add(v as u64 * 1009);
                let (buf, stats) = render_cue(&preset, sample_rate, computed_ms, Some(cur_seed))?;
                write_wav(&out_path, &buf, sample_rate, bit_depth)?;
                reports.push(RenderReport {
                    preset: preset_path.display().to_string(),
                    preset_name: preset.name.clone(),
                    output: out_path.display().to_string(),
                    bit_depth: bit_depth.as_label().to_string(),
                    sample_rate: stats.sample_rate,
                    frames: stats.frames,
                    duration_ms: stats.duration_ms,
                    peak_offset_ms: stats.peak_offset_ms,
                    peak_db: stats.peak_db,
                    seed: stats.seed,
                });
            }

            if json {
                let payload = if reports.len() == 1 {
                    serde_json::to_value(&reports[0])
                } else {
                    serde_json::to_value(&reports)
                }
                .map_err(|e| format!("serialize error: {e}"))?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload)
                        .map_err(|e| format!("serialize error: {e}"))?
                );
            } else {
                for report in &reports {
                    println!(
                        "Rendered '{}' -> {} ({:.0}ms, peak@{:.0}ms, {}, seed={}, peak={:.1} dBFS)",
                        report.preset_name,
                        report.output,
                        report.duration_ms,
                        report.peak_offset_ms,
                        report.bit_depth,
                        report.seed,
                        report.peak_db
                    );
                }
            }
            Ok(())
        }
        Commands::Timeline {
            sheet: sheet_path,
            output,
            bit_depth,
            json,
        } => {
            let text = fs::read_to_string(&sheet_path)
                .map_err(|e| format!("failed to read {}: {e}", sheet_path.display()))?;
            let sheet: TimelineSheet = serde_json::from_str(&text)
                .map_err(|e| format!("failed to parse {}: {e}", sheet_path.display()))?;
            let (buf, frames) = render_timeline(&sheet)?;
            write_wav(&output, &buf, sheet.sample_rate, bit_depth)?;
            let dur_ms = frames as f64 / sheet.sample_rate as f64 * 1000.0;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "output": output.display().to_string(),
                        "events": sheet.events.len(),
                        "frames": frames,
                        "sample_rate": sheet.sample_rate,
                        "duration_ms": dur_ms
                    }))
                    .map_err(|e| format!("serialize error: {e}"))?
                );
            } else {
                println!(
                    "Rendered timeline ({} cue(s)) -> {} ({:.0}ms, {} Hz)",
                    sheet.events.len(),
                    output.display(),
                    dur_ms,
                    sheet.sample_rate
                );
            }
            Ok(())
        }
        Commands::Transform {
            input,
            output,
            mode,
            peak_db,
            bit_depth,
            json,
        } => {
            let (src, sr) = read_wav_stereo(&input)?;
            let transformed = transform_buffer(&src, sr, mode.into(), peak_db)?;
            write_wav(&output, &transformed, sr, bit_depth)?;
            let dur_ms = transformed.len() as f64 / sr as f64 * 1000.0;
            if json {
                let s = serde_json::to_string_pretty(&serde_json::json!({
                    "input": input.display().to_string(),
                    "output": output.display().to_string(),
                    "sample_rate": sr,
                    "frames": transformed.len(),
                    "duration_ms": dur_ms,
                    "peak_db": peak_db
                }))
                .map_err(|e| format!("serialize error: {e}"))?;
                print_line_safe(&s)?;
            } else {
                print_line_safe(&format!(
                    "Transformed {} -> {} ({:.0}ms, {} Hz, peak={:.1} dBFS)",
                    input.display(),
                    output.display(),
                    dur_ms,
                    sr,
                    peak_db
                ))?;
            }
            Ok(())
        }
        Commands::Preset { action } => match action {
            PresetCommands::Init { path } => {
                CuePreset::default().save_json(&path)?;
                println!("Wrote default preset to {}", path.display());
                Ok(())
            }
            PresetCommands::Show { path } => {
                let preset = CuePreset::load_json(&path)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&preset)
                        .map_err(|e| format!("format error: {e}"))?
                );
                Ok(())
            }
            PresetCommands::List { dir } => {
                let dir = dir.unwrap_or_else(default_presets_dir);
                let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
                    .map_err(|e| format!("failed to read {}: {e}", dir.display()))?
                    .filter_map(|e| e.ok().map(|entry| entry.path()))
                    .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
                    .collect();
                entries.sort();
                for path in entries {
                    match CuePreset::load_json(&path) {
                        Ok(p) => {
                            print_line_safe(&format!(
                                "{}  —  {} ({:.0}ms, seed={})",
                                path.display(),
                                p.name,
                                p.duration_ms,
                                p.seed
                            ))?;
                            if !p.description.is_empty() {
                                print_line_safe(&format!("    {}", p.description))?;
                            }
                        }
                        Err(err) => {
                            print_line_safe(&format!("{}  —  [INVALID: {err}]", path.display()))?;
                        }
                    }
                }
                Ok(())
            }
        },
        Commands::Mcp => mcp::serve_stdio(),
    }
}

fn main() -> ExitCode {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

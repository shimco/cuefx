//! Versioned `.json` preset and timeline cue-sheet schemas for `cuefx`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CuePreset {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_duration_ms")]
    pub duration_ms: f64,
    #[serde(default = "default_peak_db")]
    pub peak_db: f32,
    #[serde(default = "default_space")]
    pub space: f32,
    pub fx: FxKind,
}

fn default_schema() -> u32 {
    SCHEMA_VERSION
}
fn default_seed() -> u64 {
    42
}
fn default_duration_ms() -> f64 {
    1200.0
}
fn default_peak_db() -> f32 {
    -1.0
}
fn default_space() -> f32 {
    0.2
}
fn default_half() -> f32 {
    0.5
}
fn default_root() -> f32 {
    110.0
}
fn default_tone() -> f32 {
    0.5
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FxKind {
    /// Sweeping stereo air/noise transition (`pan_dir`: -1.0 L->R, 0.0 center, 1.0 R->L).
    Whoosh {
        #[serde(default = "default_tone")]
        start_hz: f32,
        #[serde(default = "default_whoosh_peak")]
        peak_hz: f32,
        #[serde(default = "default_whoosh_end")]
        end_hz: f32,
        #[serde(default = "default_half")]
        sharpness: f32,
        #[serde(default = "default_pan_dir")]
        pan_dir: f32,
    },
    /// Tension builder rising smoothly toward the end cut/downbeat.
    Riser {
        #[serde(default = "default_riser_start")]
        start_hz: f32,
        #[serde(default = "default_riser_end")]
        end_hz: f32,
        #[serde(default = "default_half")]
        tonal_mix: f32,
        #[serde(default = "default_root")]
        root_hz: f32,
    },
    /// Downlifter releasing smoothly after a drop or reveal.
    Fall {
        #[serde(default = "default_riser_end")]
        start_hz: f32,
        #[serde(default = "default_riser_start")]
        end_hz: f32,
        #[serde(default = "default_half")]
        tonal_mix: f32,
        #[serde(default = "default_root")]
        root_hz: f32,
    },
    /// Clean pitch-dropping sub-bass boom for logo cuts and drops.
    SubDrop {
        #[serde(default = "default_sub_start")]
        start_hz: f32,
        #[serde(default = "default_sub_end")]
        end_hz: f32,
        #[serde(default = "default_drive")]
        drive: f32,
    },
    /// Dramatic title/logo slam combining sub punch + transient noise burst + tail.
    Impact {
        #[serde(default = "default_impact_sub")]
        sub_hz: f32,
        #[serde(default = "default_half")]
        punch: f32,
        #[serde(default = "default_half")]
        brightness: f32,
    },
    /// Reverse-style exponential wash that cuts cleanly on the final frame.
    Swell {
        #[serde(default = "default_root")]
        root_hz: f32,
        #[serde(default = "default_half")]
        brightness: f32,
        #[serde(default = "default_half")]
        tonal_mix: f32,
    },
    /// Short rounded pop/bubble for text, icons, and social captions.
    Pop {
        #[serde(default = "default_pop_hz")]
        freq_hz: f32,
        #[serde(default = "default_half")]
        pitch_rise: f32,
    },
    /// Crisp subtle UI tap/click.
    Click {
        #[serde(default = "default_click_hz")]
        freq_hz: f32,
        #[serde(default = "default_half")]
        crispness: f32,
    },
    /// Key-locked soft notification/callout chime.
    Chime {
        #[serde(default = "default_chime_hz")]
        freq_hz: f32,
        #[serde(default = "default_half")]
        shimmer: f32,
    },
    /// Mechanical camera shutter snap.
    Shutter {
        #[serde(default = "default_half")]
        weight: f32,
    },
    /// Short digital stutter/blip accent for jump cuts.
    Glitch {
        #[serde(default = "default_half")]
        intensity: f32,
    },
    /// Analog tape brake / pitch-down stop effect.
    TapeStop {
        #[serde(default = "default_chime_hz")]
        start_hz: f32,
        #[serde(default = "default_half")]
        grit: f32,
    },
    /// Suspense countdown / clock ticking sequence.
    ClockTick {
        #[serde(default = "default_tick_bpm")]
        bpm: f32,
        #[serde(default = "default_half")]
        warmth: f32,
    },
    /// Humanized mechanical keyboard typing burst for captions and tech videos.
    TypeBurst {
        #[serde(default = "default_keys_per_sec")]
        keys_per_sec: f32,
        #[serde(default = "default_half")]
        clickiness: f32,
    },
    /// Tight lens/camera zoom or pan swipe.
    ZoomSwipe {
        #[serde(default = "default_zoom_start")]
        start_hz: f32,
        #[serde(default = "default_zoom_end")]
        end_hz: f32,
        #[serde(default = "default_half")]
        focus: f32,
    },
    /// Crisp game-show / callout cue (`positive: true` = ding/correct, `false` = low buzz).
    Buzzer {
        #[serde(default = "default_true")]
        positive: bool,
        #[serde(default = "default_chime_hz")]
        root_hz: f32,
    },
    /// Crisp organic paper-turn / document slide foley.
    PaperSwish {
        #[serde(default = "default_half")]
        crispness: f32,
    },
    /// Tactile single or double mouse click for screen recordings and SaaS demos.
    MouseClick {
        #[serde(default)]
        double: bool,
        #[serde(default = "default_half")]
        crispness: f32,
    },
    /// Felt-tip pen or highlighter swipe across paper (great for explainers).
    MarkerStroke {
        #[serde(default = "default_half")]
        brightness: f32,
        #[serde(default = "default_half")]
        pressure: f32,
    },
    /// Bright upward coin / sparkle win accent tuned to `root_hz`.
    Coin {
        #[serde(default = "default_chime_hz")]
        root_hz: f32,
        #[serde(default = "default_half")]
        shimmer: f32,
    },
    /// Low cinematic double-thump suspense heartbeat synced to `bpm`.
    Heartbeat {
        #[serde(default = "default_heart_bpm")]
        bpm: f32,
        #[serde(default = "default_half")]
        depth: f32,
    },
    /// Endless Shepard / Risset pitch sweep for hypnotic tension or falling drops.
    Shepard {
        #[serde(default = "default_true")]
        rising: bool,
        #[serde(default = "default_half")]
        speed: f32,
        #[serde(default = "default_root")]
        root_hz: f32,
    },
    /// Airy metallic reverse cymbal wash cutting sharply on the final frame.
    ReverseCymbal {
        #[serde(default = "default_half")]
        brightness: f32,
    },
    /// Camera autofocus lock or record indicator beep for vlogs.
    CameraBeep {
        #[serde(default = "default_beep_hz")]
        freq_hz: f32,
        #[serde(default)]
        double: bool,
    },
    /// Quick DJ vinyl backspin / scratch accent.
    Scratch {
        #[serde(default = "default_half")]
        intensity: f32,
        #[serde(default = "default_pan_dir")]
        direction: f32,
    },
}

fn default_whoosh_peak() -> f32 {
    2400.0
}
fn default_whoosh_end() -> f32 {
    320.0
}
fn default_pan_dir() -> f32 {
    -1.0
}
fn default_riser_start() -> f32 {
    180.0
}
fn default_riser_end() -> f32 {
    6800.0
}
fn default_sub_start() -> f32 {
    140.0
}
fn default_sub_end() -> f32 {
    36.0
}
fn default_drive() -> f32 {
    0.25
}
fn default_impact_sub() -> f32 {
    95.0
}
fn default_pop_hz() -> f32 {
    520.0
}
fn default_click_hz() -> f32 {
    2400.0
}
fn default_chime_hz() -> f32 {
    880.0
}
fn default_tick_bpm() -> f32 {
    120.0
}
fn default_keys_per_sec() -> f32 {
    9.5
}
fn default_zoom_start() -> f32 {
    380.0
}
fn default_zoom_end() -> f32 {
    1900.0
}
fn default_true() -> bool {
    true
}
fn default_heart_bpm() -> f32 {
    72.0
}
fn default_beep_hz() -> f32 {
    1980.0
}

impl Default for CuePreset {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: "Whip Whoosh".to_string(),
            description: "Stereo sweeping transition whoosh peaking squarely at the center cut."
                .to_string(),
            seed: 42,
            duration_ms: 900.0,
            peak_db: -1.0,
            space: 0.18,
            fx: FxKind::Whoosh {
                start_hz: 220.0,
                peak_hz: 2800.0,
                end_hz: 260.0,
                sharpness: 0.65,
                pan_dir: -1.0,
            },
        }
    }
}

impl CuePreset {
    pub fn load_json(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("failed to read preset {}: {e}", path.display()))?;
        let preset: Self = serde_json::from_str(&text)
            .map_err(|e| format!("failed to parse preset {}: {e}", path.display()))?;
        preset.validate()?;
        Ok(preset)
    }

    pub fn save_json(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize preset: {e}"))?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create dir {}: {e}", parent.display()))?;
            }
        }
        fs::write(path, format!("{text}\n"))
            .map_err(|e| format!("failed to write preset {}: {e}", path.display()))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema_version {} (expected {SCHEMA_VERSION})",
                self.schema_version
            ));
        }
        if !self.duration_ms.is_finite() || self.duration_ms < 20.0 || self.duration_ms > 60_000.0 {
            return Err(format!(
                "duration_ms must be in [20, 60000], got {}",
                self.duration_ms
            ));
        }
        if !self.peak_db.is_finite() || self.peak_db < -60.0 || self.peak_db > 0.0 {
            return Err(format!(
                "peak_db must be in [-60.0, 0.0], got {}",
                self.peak_db
            ));
        }
        if !self.space.is_finite() || !(0.0..=1.0).contains(&self.space) {
            return Err("space must be in [0.0, 1.0]".to_string());
        }
        let check = |name: &str, v: f32| -> Result<(), String> {
            if !v.is_finite() {
                Err(format!("fx field '{name}' must be finite"))
            } else {
                Ok(())
            }
        };
        match self.fx {
            FxKind::Whoosh {
                start_hz,
                peak_hz,
                end_hz,
                sharpness,
                pan_dir,
            } => {
                check("start_hz", start_hz)?;
                check("peak_hz", peak_hz)?;
                check("end_hz", end_hz)?;
                check("sharpness", sharpness)?;
                check("pan_dir", pan_dir)?;
            }
            FxKind::Riser {
                start_hz,
                end_hz,
                tonal_mix,
                root_hz,
            }
            | FxKind::Fall {
                start_hz,
                end_hz,
                tonal_mix,
                root_hz,
            } => {
                check("start_hz", start_hz)?;
                check("end_hz", end_hz)?;
                check("tonal_mix", tonal_mix)?;
                check("root_hz", root_hz)?;
            }
            FxKind::SubDrop {
                start_hz,
                end_hz,
                drive,
            } => {
                check("start_hz", start_hz)?;
                check("end_hz", end_hz)?;
                check("drive", drive)?;
            }
            FxKind::Impact {
                sub_hz,
                punch,
                brightness,
            } => {
                check("sub_hz", sub_hz)?;
                check("punch", punch)?;
                check("brightness", brightness)?;
            }
            FxKind::Swell {
                root_hz,
                brightness,
                tonal_mix,
            } => {
                check("root_hz", root_hz)?;
                check("brightness", brightness)?;
                check("tonal_mix", tonal_mix)?;
            }
            FxKind::Pop {
                freq_hz,
                pitch_rise,
            } => {
                check("freq_hz", freq_hz)?;
                check("pitch_rise", pitch_rise)?;
            }
            FxKind::Click { freq_hz, crispness } => {
                check("freq_hz", freq_hz)?;
                check("crispness", crispness)?;
            }
            FxKind::Chime { freq_hz, shimmer } => {
                check("freq_hz", freq_hz)?;
                check("shimmer", shimmer)?;
            }
            FxKind::Shutter { weight } => check("weight", weight)?,
            FxKind::Glitch { intensity } => check("intensity", intensity)?,
            FxKind::TapeStop { start_hz, grit } => {
                check("start_hz", start_hz)?;
                check("grit", grit)?;
            }
            FxKind::ClockTick { bpm, warmth } => {
                check("bpm", bpm)?;
                check("warmth", warmth)?;
            }
            FxKind::TypeBurst {
                keys_per_sec,
                clickiness,
            } => {
                check("keys_per_sec", keys_per_sec)?;
                check("clickiness", clickiness)?;
            }
            FxKind::ZoomSwipe {
                start_hz,
                end_hz,
                focus,
            } => {
                check("start_hz", start_hz)?;
                check("end_hz", end_hz)?;
                check("focus", focus)?;
            }
            FxKind::Buzzer { root_hz, .. } => check("root_hz", root_hz)?,
            FxKind::PaperSwish { crispness } => check("crispness", crispness)?,
            FxKind::MouseClick { crispness, .. } => check("crispness", crispness)?,
            FxKind::MarkerStroke {
                brightness,
                pressure,
            } => {
                check("brightness", brightness)?;
                check("pressure", pressure)?;
            }
            FxKind::Coin { root_hz, shimmer } => {
                check("root_hz", root_hz)?;
                check("shimmer", shimmer)?;
            }
            FxKind::Heartbeat { bpm, depth } => {
                check("bpm", bpm)?;
                check("depth", depth)?;
            }
            FxKind::Shepard { speed, root_hz, .. } => {
                check("speed", speed)?;
                check("root_hz", root_hz)?;
            }
            FxKind::ReverseCymbal { brightness } => check("brightness", brightness)?,
            FxKind::CameraBeep { freq_hz, .. } => check("freq_hz", freq_hz)?,
            FxKind::Scratch {
                intensity,
                direction,
            } => {
                check("intensity", intensity)?;
                check("direction", direction)?;
            }
        }
        Ok(())
    }
}

/// Timeline cue sheet for rendering one sample-accurate stereo SFX stem.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimelineSheet {
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
    /// Optional explicit total stem duration in ms; defaults to end of last event + 250ms.
    #[serde(default)]
    pub total_duration_ms: Option<f64>,
    pub events: Vec<TimelineEvent>,
}

fn default_sample_rate() -> u32 {
    48_000
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimelineEvent {
    /// Start timestamp in ms (mutually exclusive with `peak_at_ms`).
    #[serde(default)]
    pub at_ms: Option<f64>,
    /// Align the cue's peak/cut point (end for riser/swell, center for whoosh) to this ms.
    #[serde(default)]
    pub peak_at_ms: Option<f64>,
    /// Path to preset JSON file (optional if `preset` inline object is provided).
    #[serde(default)]
    pub preset_path: Option<String>,
    /// Inline preset override.
    #[serde(default)]
    pub preset: Option<CuePreset>,
    #[serde(default)]
    pub duration_ms: Option<f64>,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub gain_db: Option<f32>,
}

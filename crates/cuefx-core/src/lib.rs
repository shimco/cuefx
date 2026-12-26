//! Pure Rust procedural transitions & micro-SFX core for video editors, ads, and music.

pub mod dsp;
pub mod preset;
pub mod rng;
pub mod synth;
pub mod transform;

pub use preset::{CuePreset, FxKind, TimelineEvent, TimelineSheet};
pub use synth::{peak_fraction, render_cue, RenderStats};
pub use transform::{transform_buffer, TransformMode};

use std::path::Path;

type RenderedCue = (usize, Vec<(f32, f32)>, f32);

/// Render a full JSON timeline cue sheet into one sample-accurate stereo SFX stem.
pub fn render_timeline(sheet: &TimelineSheet) -> Result<(Vec<(f32, f32)>, usize), String> {
    let sr = sheet.sample_rate;
    if !(8000..=384_000).contains(&sr) {
        return Err(format!("sample_rate {sr} out of range [8000, 384000]"));
    }
    if sheet.events.is_empty() {
        return Err("timeline must contain at least one event".to_string());
    }

    let mut rendered: Vec<RenderedCue> = Vec::with_capacity(sheet.events.len());
    let mut max_end_frames = 0_usize;

    for (idx, ev) in sheet.events.iter().enumerate() {
        let preset = match (&ev.preset, &ev.preset_path) {
            (Some(p), _) => p.clone(),
            (None, Some(path)) => CuePreset::load_json(Path::new(path))?,
            (None, None) => {
                return Err(format!("event {idx}: provide 'preset_path' or 'preset'"));
            }
        };
        let (buf, stats) = render_cue(&preset, sr, ev.duration_ms, ev.seed)?;
        let start_ms = if let Some(peak_ms) = ev.peak_at_ms {
            (peak_ms - stats.peak_offset_ms).max(0.0)
        } else {
            ev.at_ms.unwrap_or(0.0).max(0.0)
        };
        let start_frame = ((start_ms * 0.001) * sr as f64).round() as usize;
        let gain = dsp::db_to_gain(ev.gain_db.unwrap_or(0.0));
        max_end_frames = max_end_frames.max(start_frame + buf.len());
        rendered.push((start_frame, buf, gain));
    }

    let total_frames = match sheet.total_duration_ms {
        Some(ms) if ms.is_finite() && ms > 0.0 => ((ms * 0.001) * sr as f64).round() as usize,
        _ => max_end_frames + (sr as usize / 4), // +250 ms pad
    };

    let mut mix = vec![(0.0_f32, 0.0_f32); total_frames];
    for (start, buf, gain) in rendered {
        for (i, &(l, r)) in buf.iter().enumerate() {
            if let Some(dst) = mix.get_mut(start + i) {
                dst.0 += l * gain;
                dst.1 += r * gain;
            }
        }
    }

    // Soft-limit only if overlapping cues push past 0 dBFS.
    for (l, r) in &mut mix {
        if l.abs() > 0.99 || r.abs() > 0.99 {
            *l = l.tanh();
            *r = r.tanh();
        }
    }

    Ok((mix, total_frames))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_fx() -> Vec<FxKind> {
        vec![
            FxKind::Whoosh {
                start_hz: 220.0,
                peak_hz: 2800.0,
                end_hz: 260.0,
                sharpness: 0.65,
                pan_dir: -1.0,
            },
            FxKind::Riser {
                start_hz: 180.0,
                end_hz: 6800.0,
                tonal_mix: 0.45,
                root_hz: 110.0,
            },
            FxKind::Fall {
                start_hz: 6400.0,
                end_hz: 160.0,
                tonal_mix: 0.45,
                root_hz: 110.0,
            },
            FxKind::SubDrop {
                start_hz: 140.0,
                end_hz: 36.0,
                drive: 0.25,
            },
            FxKind::Impact {
                sub_hz: 95.0,
                punch: 0.6,
                brightness: 0.5,
            },
            FxKind::Swell {
                root_hz: 110.0,
                brightness: 0.6,
                tonal_mix: 0.5,
            },
            FxKind::Pop {
                freq_hz: 520.0,
                pitch_rise: 0.6,
            },
            FxKind::Click {
                freq_hz: 2400.0,
                crispness: 0.6,
            },
            FxKind::Chime {
                freq_hz: 880.0,
                shimmer: 0.5,
            },
            FxKind::Shutter { weight: 0.5 },
            FxKind::Glitch { intensity: 0.6 },
            FxKind::TapeStop {
                start_hz: 440.0,
                grit: 0.4,
            },
            FxKind::ClockTick {
                bpm: 120.0,
                warmth: 0.5,
            },
            FxKind::TypeBurst {
                keys_per_sec: 10.0,
                clickiness: 0.6,
            },
            FxKind::ZoomSwipe {
                start_hz: 380.0,
                end_hz: 1900.0,
                focus: 0.6,
            },
            FxKind::Buzzer {
                positive: true,
                root_hz: 880.0,
            },
            FxKind::Buzzer {
                positive: false,
                root_hz: 440.0,
            },
            FxKind::PaperSwish { crispness: 0.6 },
            FxKind::MouseClick {
                double: true,
                crispness: 0.6,
            },
            FxKind::MarkerStroke {
                brightness: 0.5,
                pressure: 0.6,
            },
            FxKind::Coin {
                root_hz: 987.77,
                shimmer: 0.55,
            },
            FxKind::Heartbeat {
                bpm: 72.0,
                depth: 0.6,
            },
            FxKind::Shepard {
                rising: true,
                speed: 0.5,
                root_hz: 110.0,
            },
            FxKind::Shepard {
                rising: false,
                speed: 0.5,
                root_hz: 110.0,
            },
            FxKind::ReverseCymbal { brightness: 0.6 },
            FxKind::CameraBeep {
                freq_hz: 1980.0,
                double: true,
            },
            FxKind::Scratch {
                intensity: 0.65,
                direction: -1.0,
            },
        ]
    }

    #[test]
    fn all_transforms_produce_finite_normalized_output() {
        let src: Vec<(f32, f32)> = (0..24_000)
            .map(|i| {
                let s = ((i as f32 / 48_000.0) * 440.0 * std::f32::consts::TAU).sin() * 0.5;
                (s, s)
            })
            .collect();
        for mode in [
            TransformMode::ReverseSwell,
            TransformMode::TapeStop,
            TransformMode::FilterWhoosh,
            TransformMode::Stutter,
        ] {
            let out = transform_buffer(&src, 48_000, mode, -1.0).unwrap();
            assert_eq!(out.len(), src.len());
            assert!(out.iter().all(|(l, r)| l.is_finite() && r.is_finite()));
        }
    }

    #[test]
    fn all_fx_render_cleanly_normalized_and_deterministic() {
        for fx in all_fx() {
            let preset = CuePreset {
                name: "Test".to_string(),
                fx,
                ..CuePreset::default()
            };
            let (b1, s1) = render_cue(&preset, 48_000, Some(600.0), Some(7)).unwrap();
            let (b2, _) = render_cue(&preset, 48_000, Some(600.0), Some(7)).unwrap();
            assert_eq!(b1, b2);
            assert_eq!(s1.frames, 28_800);
            assert!(b1.iter().all(|(l, r)| l.is_finite() && r.is_finite()));
            assert!(
                (s1.peak_db - preset.peak_db).abs() < 0.05,
                "peak mismatch: got {} expected {}",
                s1.peak_db,
                preset.peak_db
            );
        }
    }

    #[test]
    fn timeline_aligns_peak_at_ms_cleanly() {
        let whoosh = CuePreset::default();
        let sheet = TimelineSheet {
            sample_rate: 48_000,
            total_duration_ms: Some(3000.0),
            events: vec![TimelineEvent {
                at_ms: None,
                peak_at_ms: Some(1500.0),
                preset_path: None,
                preset: Some(whoosh),
                duration_ms: Some(1000.0),
                seed: Some(11),
                gain_db: Some(0.0),
            }],
        };
        let (buf, frames) = render_timeline(&sheet).unwrap();
        assert_eq!(frames, 144_000);
        // Should be silent at 0 ms since the 1000ms whoosh starts at 1000ms to peak at 1500ms.
        assert_eq!(buf[0], (0.0, 0.0));
        let max_energy = buf
            .iter()
            .map(|(l, r)| l.abs().max(r.abs()))
            .fold(0.0_f32, f32::max);
        assert!(max_energy > 0.5);
    }
}

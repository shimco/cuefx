//! Transform an existing stereo audio clip into a custom transition/SFX.

use crate::dsp::{db_to_gain, exp_interp, Svf};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformMode {
    /// Reverse the clip with an exponential swell cutting cleanly on the final frame.
    ReverseSwell,
    /// Exponential speed/pitch brake down to a halt.
    TapeStop,
    /// Stereo resonant bandpass sweep across the clip.
    FilterWhoosh,
    /// Rhythmic slice stutter / glitch repeat.
    Stutter,
}

/// Apply `mode` to a stereo `f32` buffer and normalize cleanly to `peak_db`.
pub fn transform_buffer(
    input: &[(f32, f32)],
    sample_rate: u32,
    mode: TransformMode,
    peak_db: f32,
) -> Result<Vec<(f32, f32)>, String> {
    if input.is_empty() {
        return Err("input buffer is empty".to_string());
    }
    if !(8000..=384_000).contains(&sample_rate) {
        return Err(format!(
            "sample_rate {sample_rate} out of range [8000, 384000]"
        ));
    }
    if !peak_db.is_finite() || !(-60.0..=0.0).contains(&peak_db) {
        return Err(format!("peak_db must be in [-60.0, 0.0], got {peak_db}"));
    }

    let n = input.len();
    let sr = sample_rate as f32;
    let mut out = Vec::with_capacity(n);

    match mode {
        TransformMode::ReverseSwell => {
            for i in 0..n {
                let u = if n > 1 {
                    i as f32 / (n - 1) as f32
                } else {
                    1.0
                };
                let (l, r) = input[n - 1 - i];
                let env = u.powf(2.6);
                let end_cut = if u > 0.985 { (1.0 - u) / 0.015 } else { 1.0 };
                out.push((l * env * end_cut, r * env * end_cut));
            }
        }
        TransformMode::TapeStop => {
            let mut pos = 0.0_f64;
            for i in 0..n {
                let u = if n > 1 {
                    i as f32 / (n - 1) as f32
                } else {
                    1.0
                };
                // Decelerate read speed smoothly from 1.0 -> ~0.04.
                let speed = (1.0 - u).max(0.0).powf(1.8) * 0.96 + 0.04;
                let idx = (pos as usize).min(n - 1);
                let next = (idx + 1).min(n - 1);
                let frac = (pos - idx as f64) as f32;
                let l = input[idx].0 + (input[next].0 - input[idx].0) * frac;
                let r = input[idx].1 + (input[next].1 - input[idx].1) * frac;
                let fade = ((1.0 - u) / 0.08).clamp(0.0, 1.0);
                out.push((l * fade, r * fade));
                pos += speed as f64;
            }
        }
        TransformMode::FilterWhoosh => {
            let mut svf_l = Svf::new(sr, 400.0, 1.8);
            let mut svf_r = Svf::new(sr, 400.0, 1.8);
            for (i, &(l, r)) in input.iter().enumerate() {
                let u = if n > 1 {
                    i as f32 / (n - 1) as f32
                } else {
                    0.5
                };
                let fc = if u < 0.5 {
                    exp_interp(220.0, 4200.0, u * 2.0)
                } else {
                    exp_interp(4200.0, 260.0, (u - 0.5) * 2.0)
                };
                let shape = (u * std::f32::consts::PI).sin().max(0.0).powf(1.2);
                svf_l.set_params(sr, fc, 2.0);
                svf_r.set_params(sr, fc * 1.06, 2.0);
                let (_, bl, _) = svf_l.process(l);
                let (_, br, _) = svf_r.process(r);
                out.push((bl * shape * 1.8, br * shape * 1.8));
            }
        }
        TransformMode::Stutter => {
            let slice = ((sr * 0.0625).round() as usize).max(64).min(n); // 1/16th-ish @ 120 BPM
            for i in 0..n {
                let u = if n > 1 {
                    i as f32 / (n - 1) as f32
                } else {
                    0.0
                };
                let block = (i / slice) % 2;
                let src_idx = if block == 0 {
                    i % slice
                } else {
                    (i / 2) % slice
                }
                .min(n - 1);
                let (l, r) = input[src_idx];
                let env = ((1.0 - u) / 0.04).clamp(0.0, 1.0);
                out.push((l * env, r * env));
            }
        }
    }

    // Peak normalize safely.
    let max_abs = out
        .iter()
        .map(|(l, r)| l.abs().max(r.abs()))
        .fold(0.0_f32, f32::max);
    let scale = if max_abs > 1.0e-6 {
        db_to_gain(peak_db) / max_abs
    } else {
        0.0
    };
    for (l, r) in &mut out {
        *l *= scale;
        *r *= scale;
    }
    Ok(out)
}

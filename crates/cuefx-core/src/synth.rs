//! Deterministic procedural synthesizers for all 12 `cuefx` transition & micro-SFX engines.

use crate::dsp::{db_to_gain, exp_interp, gain_to_db, pan_gains, PinkNoise, Svf, TailSpace};
use crate::preset::{CuePreset, FxKind};
use crate::rng::Rng;
use std::f32::consts::TAU;

#[derive(Clone, Debug, serde::Serialize)]
pub struct RenderStats {
    pub frames: usize,
    pub sample_rate: u32,
    pub duration_ms: f64,
    pub peak_db: f32,
    pub seed: u64,
    pub peak_offset_ms: f64,
}

/// Returns the perceptual peak/cut alignment offset in `[0.0, 1.0]` for `peak_at_ms` placement.
pub fn peak_fraction(fx: &FxKind) -> f64 {
    match fx {
        FxKind::Whoosh { .. } => 0.5,
        FxKind::Riser { .. } | FxKind::Swell { .. } => 0.98,
        FxKind::Fall { .. }
        | FxKind::SubDrop { .. }
        | FxKind::Impact { .. }
        | FxKind::Pop { .. }
        | FxKind::Click { .. }
        | FxKind::Chime { .. }
        | FxKind::Shutter { .. }
        | FxKind::Glitch { .. }
        | FxKind::TapeStop { .. } => 0.0,
    }
}

/// Render a single `CuePreset` deterministically to a stereo `f32` buffer.
pub fn render_cue(
    preset: &CuePreset,
    sample_rate: u32,
    duration_override_ms: Option<f64>,
    seed_override: Option<u64>,
) -> Result<(Vec<(f32, f32)>, RenderStats), String> {
    preset.validate()?;
    if !(8000..=384_000).contains(&sample_rate) {
        return Err(format!(
            "sample_rate {sample_rate} out of range [8000, 384000]"
        ));
    }
    let duration_ms = duration_override_ms.unwrap_or(preset.duration_ms);
    if !duration_ms.is_finite() || !(20.0..=60_000.0).contains(&duration_ms) {
        return Err(format!(
            "duration_ms must be in [20, 60000], got {duration_ms}"
        ));
    }

    let sr = sample_rate as f32;
    let frames = ((duration_ms * 0.001) * sr as f64).round() as usize;
    let seed = seed_override.unwrap_or(preset.seed);
    let mut rng = Rng::new(seed);
    let mut pink_l = PinkNoise::default();
    let mut pink_r = PinkNoise::default();
    let mut svf_l = Svf::new(sr, 800.0, 1.5);
    let mut svf_r = Svf::new(sr, 800.0, 1.5);
    let mut tail = TailSpace::new(sr);
    let mut phase = 0.0_f32;
    let mut phase_2 = 0.0_f32;
    let mut out = Vec::with_capacity(frames);

    let mut glitch_hold_l = 0.0_f32;
    let mut glitch_hold_r = 0.0_f32;
    let mut glitch_counter = 0_usize;

    for i in 0..frames {
        let u = if frames > 1 {
            i as f32 / (frames - 1) as f32
        } else {
            0.0
        };
        let t_sec = i as f32 / sr;
        let nl = pink_l.process(rng.next_bipolar());
        let nr = pink_r.process(rng.next_bipolar());

        let (raw_l, raw_r) = match preset.fx {
            FxKind::Whoosh {
                start_hz,
                peak_hz,
                end_hz,
                sharpness,
                pan_dir,
            } => {
                let shape = (u * std::f32::consts::PI)
                    .sin()
                    .max(0.0)
                    .powf(1.2 + 2.2 * sharpness);
                let fc = if u < 0.5 {
                    exp_interp(start_hz, peak_hz, u * 2.0)
                } else {
                    exp_interp(peak_hz, end_hz, (u - 0.5) * 2.0)
                };
                let q = 0.9 + 2.6 * sharpness;
                svf_l.set_params(sr, fc, q);
                svf_r.set_params(sr, fc * 1.04, q);
                let (_, bl, _) = svf_l.process(nl);
                let (_, br, _) = svf_r.process(nr);
                let pan = ((u * 2.0 - 1.0) * -pan_dir).clamp(-1.0, 1.0);
                let (gl, gr) = pan_gains(pan);
                (bl * shape * gl * 2.2, br * shape * gr * 2.2)
            }
            FxKind::Riser {
                start_hz,
                end_hz,
                tonal_mix,
                root_hz,
            } => {
                let env = u.powf(2.0);
                let fc = exp_interp(start_hz, end_hz, u);
                svf_l.set_params(sr, fc, 1.8);
                svf_r.set_params(sr, fc * 1.05, 1.8);
                let (_, bl, _) = svf_l.process(nl);
                let (_, br, _) = svf_r.process(nr);
                let tone_hz = exp_interp(root_hz, root_hz * 4.0, u);
                phase = (phase + tone_hz / sr) % 1.0;
                phase_2 = (phase_2 + (tone_hz * 1.005) / sr) % 1.0;
                let tone_l = (phase * TAU).sin() * 0.5 + ((phase * 2.0) * TAU).sin() * 0.25;
                let tone_r = (phase_2 * TAU).sin() * 0.5 + ((phase_2 * 2.0) * TAU).sin() * 0.25;
                let m = tonal_mix.clamp(0.0, 1.0);
                let end_cut = if u > 0.985 { (1.0 - u) / 0.015 } else { 1.0 };
                (
                    (bl * (1.0 - m) * 1.8 + tone_l * m) * env * end_cut,
                    (br * (1.0 - m) * 1.8 + tone_r * m) * env * end_cut,
                )
            }
            FxKind::Fall {
                start_hz,
                end_hz,
                tonal_mix,
                root_hz,
            } => {
                let atk = (u / 0.02).min(1.0);
                let env = atk * (1.0 - u).max(0.0).powf(1.6);
                let fc = exp_interp(start_hz, end_hz, u);
                svf_l.set_params(sr, fc, 1.6);
                svf_r.set_params(sr, fc * 1.04, 1.6);
                let (_, bl, _) = svf_l.process(nl);
                let (_, br, _) = svf_r.process(nr);
                let tone_hz = exp_interp(root_hz * 4.0, root_hz * 0.5, u);
                phase = (phase + tone_hz / sr) % 1.0;
                let tone = (phase * TAU).sin() * 0.6;
                let m = tonal_mix.clamp(0.0, 1.0);
                (
                    (bl * (1.0 - m) * 1.8 + tone * m) * env,
                    (br * (1.0 - m) * 1.8 + tone * m) * env,
                )
            }
            FxKind::SubDrop {
                start_hz,
                end_hz,
                drive,
            } => {
                let atk = (t_sec / 0.008).min(1.0);
                let env = atk * (1.0 - u).max(0.0).powf(1.5);
                let hz = exp_interp(start_hz, end_hz, u.powf(0.55));
                phase = (phase + hz / sr) % 1.0;
                let raw = (phase * TAU).sin() * (1.0 + drive.clamp(0.0, 1.0) * 2.5);
                let s = raw.tanh() * env;
                (s, s)
            }
            FxKind::Impact {
                sub_hz,
                punch,
                brightness,
            } => {
                let atk = (t_sec / 0.004).min(1.0);
                let sub_env = atk * (-t_sec * 3.8).exp();
                let burst_env = atk * (-t_sec * (10.0 - 5.0 * brightness)).exp();
                let hz = exp_interp(sub_hz * 1.6, sub_hz * 0.48, u.powf(0.35));
                phase = (phase + hz / sr) % 1.0;
                let sub = (phase * TAU).sin() * (1.0 + punch * 1.8);
                let sub = sub.tanh() * sub_env;
                let cut = 900.0 + 5200.0 * brightness;
                svf_l.set_params(sr, cut, 0.8);
                svf_r.set_params(sr, cut * 1.05, 0.8);
                let (bl, _, _) = svf_l.process(nl);
                let (br, _, _) = svf_r.process(nr);
                let tail_fade = if u > 0.9 { (1.0 - u) / 0.1 } else { 1.0 };
                (
                    (sub * 0.85 + bl * burst_env * 1.5) * tail_fade,
                    (sub * 0.85 + br * burst_env * 1.5) * tail_fade,
                )
            }
            FxKind::Swell {
                root_hz,
                brightness,
                tonal_mix,
            } => {
                let env = u.powf(3.0);
                let end_cut = if u > 0.985 { (1.0 - u) / 0.015 } else { 1.0 };
                let fc = exp_interp(220.0, 1800.0 + 6000.0 * brightness, u);
                svf_l.set_params(sr, fc, 1.0);
                svf_r.set_params(sr, fc * 1.06, 1.0);
                let (lp_l, _, _) = svf_l.process(nl);
                let (lp_r, _, _) = svf_r.process(nr);
                phase = (phase + root_hz / sr) % 1.0;
                phase_2 = (phase_2 + (root_hz * 1.5) / sr) % 1.0;
                let pad = (phase * TAU).sin() * 0.55 + (phase_2 * TAU).sin() * 0.35;
                let m = tonal_mix.clamp(0.0, 1.0);
                (
                    (lp_l * (1.0 - m) * 2.0 + pad * m) * env * end_cut,
                    (lp_r * (1.0 - m) * 2.0 + pad * m) * env * end_cut,
                )
            }
            FxKind::Pop {
                freq_hz,
                pitch_rise,
            } => {
                let atk = (t_sec / 0.0025).min(1.0);
                let env = atk * (1.0 - u).max(0.0).powf(2.2);
                let hz = exp_interp(freq_hz, freq_hz * (1.0 + 1.4 * pitch_rise), u);
                phase = (phase + hz / sr) % 1.0;
                let s = (phase * TAU).sin() * env;
                (s, s)
            }
            FxKind::Click { freq_hz, crispness } => {
                let atk = (t_sec / 0.0008).min(1.0);
                let env = atk * (-t_sec * 160.0).exp();
                svf_l.set_params(sr, freq_hz, 2.0 + 4.0 * crispness);
                let (_, bp, _) = svf_l.process(rng.next_bipolar());
                phase = (phase + freq_hz / sr) % 1.0;
                let s = (bp * 1.2 + (phase * TAU).sin() * 0.35) * env;
                (s, s)
            }
            FxKind::Chime { freq_hz, shimmer } => {
                let atk = (t_sec / 0.004).min(1.0);
                let env = atk * (-t_sec * 3.5).exp();
                let env2 = atk * (-t_sec * 5.8).exp();
                phase = (phase + freq_hz / sr) % 1.0;
                phase_2 = (phase_2 + (freq_hz * 2.002) / sr) % 1.0;
                let l = (phase * TAU).sin() * env + (phase_2 * TAU).sin() * env2 * 0.4 * shimmer;
                let r = (phase * TAU).sin() * env
                    + ((phase_2 + 0.12) * TAU).sin() * env2 * 0.4 * shimmer;
                (l, r)
            }
            FxKind::Shutter { weight } => {
                // Two quick mechanical clicks ~35ms apart (mirror/curtain open + close).
                let e1 = (-t_sec * 240.0).exp();
                let t2 = (t_sec - 0.032).max(0.0);
                let e2 = if t_sec >= 0.032 {
                    (-t2 * 180.0).exp() * 0.8
                } else {
                    0.0
                };
                svf_l.set_params(sr, 2800.0 - 1100.0 * weight, 1.5);
                let (_, bp, _) = svf_l.process(rng.next_bipolar());
                let s = bp * (e1 + e2) * 1.8;
                (s, s * 0.94)
            }
            FxKind::Glitch { intensity } => {
                let hold_len = ((18.0 + 90.0 * (1.0 - intensity)) as usize).max(4);
                if glitch_counter == 0 {
                    glitch_hold_l = rng.next_bipolar();
                    glitch_hold_r = rng.next_bipolar();
                    glitch_counter = hold_len;
                } else {
                    glitch_counter -= 1;
                }
                let gate = if ((u * (6.0 + 18.0 * intensity)) as usize).is_multiple_of(2) {
                    1.0
                } else {
                    0.18
                };
                let env = (1.0 - u).max(0.0).powf(0.8) * gate;
                (glitch_hold_l * env, glitch_hold_r * env)
            }
            FxKind::TapeStop { start_hz, grit } => {
                let env = (1.0 - u).max(0.0).powf(0.7);
                let hz = exp_interp(start_hz, 32.0, u.powf(1.8));
                phase = (phase + hz / sr) % 1.0;
                let s = (phase * TAU).sin() + (phase * TAU * 2.0).sin() * 0.3 * grit;
                let out_s = (s * (1.0 + grit)).tanh() * env;
                (out_s, out_s)
            }
        };

        let (sl, sr_out) = tail.process(raw_l, raw_r, preset.space);
        out.push((sl, sr_out));
    }

    // Normalize cleanly to requested peak_db (guaranteed zero clipping).
    let mut max_abs = 0.0_f32;
    for &(l, r) in &out {
        max_abs = max_abs.max(l.abs()).max(r.abs());
    }
    let target_gain = db_to_gain(preset.peak_db);
    let scale = if max_abs > 1.0e-6 {
        target_gain / max_abs
    } else {
        0.0
    };
    let mut final_peak = 0.0_f32;
    for (l, r) in &mut out {
        *l *= scale;
        *r *= scale;
        final_peak = final_peak.max(l.abs()).max(r.abs());
    }

    let stats = RenderStats {
        frames,
        sample_rate,
        duration_ms: frames as f64 / sr as f64 * 1000.0,
        peak_db: gain_to_db(final_peak),
        seed,
        peak_offset_ms: peak_fraction(&preset.fx) * duration_ms,
    };
    Ok((out, stats))
}

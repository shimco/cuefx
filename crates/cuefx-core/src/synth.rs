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
        FxKind::Riser { .. }
        | FxKind::Swell { .. }
        | FxKind::ReverseCymbal { .. }
        | FxKind::Shepard { rising: true, .. } => 0.98,
        FxKind::Fall { .. }
        | FxKind::SubDrop { .. }
        | FxKind::Impact { .. }
        | FxKind::Pop { .. }
        | FxKind::Click { .. }
        | FxKind::Chime { .. }
        | FxKind::Shutter { .. }
        | FxKind::Glitch { .. }
        | FxKind::TapeStop { .. }
        | FxKind::ClockTick { .. }
        | FxKind::TypeBurst { .. }
        | FxKind::Buzzer { .. }
        | FxKind::MouseClick { .. }
        | FxKind::Coin { .. }
        | FxKind::Heartbeat { .. }
        | FxKind::CameraBeep { .. }
        | FxKind::Shepard { rising: false, .. } => 0.0,
        FxKind::ZoomSwipe { .. }
        | FxKind::PaperSwish { .. }
        | FxKind::MarkerStroke { .. }
        | FxKind::Scratch { .. } => 0.35,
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
    let mut next_key_frame = (sr * 0.02) as usize;
    let mut key_env = 0.0_f32;
    let mut key_freq = 2200.0_f32;
    let mut key_pan = 0.0_f32;
    let mut last_tick_idx = usize::MAX;
    let mut tick_env = 0.0_f32;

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
            FxKind::ClockTick { bpm, warmth } => {
                let beat_sec = 60.0 / bpm.clamp(30.0, 300.0);
                let tick_idx = (t_sec / beat_sec) as usize;
                if tick_idx != last_tick_idx {
                    last_tick_idx = tick_idx;
                    tick_env = if tick_idx.is_multiple_of(2) {
                        1.0
                    } else {
                        0.72
                    };
                }
                let tick_hz = if tick_idx.is_multiple_of(2) {
                    1850.0 - 500.0 * warmth
                } else {
                    1480.0 - 400.0 * warmth
                };
                svf_l.set_params(sr, tick_hz, 5.5);
                let (_, bp, _) = svf_l.process(rng.next_bipolar());
                let s = bp * tick_env * 2.0;
                tick_env *= (-1.0 / (0.008 * sr)).exp();
                let end_fade = ((1.0 - u) / 0.015).clamp(0.0, 1.0);
                (s * end_fade, s * 0.96 * end_fade)
            }
            FxKind::TypeBurst {
                keys_per_sec,
                clickiness,
            } => {
                if i >= next_key_frame {
                    key_env = 0.65 + 0.35 * rng.next_f32();
                    key_freq = 1600.0 + 1800.0 * rng.next_f32();
                    key_pan = rng.next_bipolar() * 0.35;
                    let base_gap = sr / keys_per_sec.clamp(2.0, 22.0);
                    let jitter = 0.6 + 0.85 * rng.next_f32();
                    next_key_frame = i + (base_gap * jitter) as usize;
                }
                let q = 1.8 + 4.0 * clickiness;
                svf_l.set_params(sr, key_freq, q);
                let (_, bp, _) = svf_l.process(rng.next_bipolar());
                let (gl, gr) = pan_gains(key_pan);
                let s = bp * key_env * 2.0;
                key_env *= (-1.0 / (0.006 * sr)).exp();
                let end_fade = ((1.0 - u) / 0.015).clamp(0.0, 1.0);
                (s * gl * end_fade, s * gr * end_fade)
            }
            FxKind::ZoomSwipe {
                start_hz,
                end_hz,
                focus,
            } => {
                let shape = (u * std::f32::consts::PI)
                    .sin()
                    .max(0.0)
                    .powf(1.5 + 1.8 * focus);
                let fc = exp_interp(start_hz, end_hz, u);
                let q = 1.8 + 3.2 * focus;
                svf_l.set_params(sr, fc, q);
                svf_r.set_params(sr, fc * 1.03, q);
                let (_, bl, _) = svf_l.process(nl);
                let (_, br, _) = svf_r.process(nr);
                (bl * shape * 2.2, br * shape * 2.2)
            }
            FxKind::Buzzer { positive, root_hz } => {
                let atk = (t_sec / 0.004).min(1.0);
                if positive {
                    // Clean two-note upward fifth chime (root -> 1.5x root).
                    let hz = if u < 0.32 { root_hz } else { root_hz * 1.5 };
                    let note_env = if u < 0.32 {
                        (1.0 - u / 0.32).powf(0.5)
                    } else {
                        ((1.0 - u) / 0.68).max(0.0).powf(1.4)
                    };
                    phase = (phase + hz / sr) % 1.0;
                    let s =
                        ((phase * TAU).sin() + (phase * TAU * 2.0).sin() * 0.2) * atk * note_env;
                    (s, s)
                } else {
                    // Low flat two-pulse buzz.
                    let pulse = if (0.42..0.52).contains(&u) { 0.1 } else { 1.0 };
                    let env = atk * (1.0 - u).max(0.0).powf(0.9) * pulse;
                    let hz = root_hz * 0.28;
                    phase = (phase + hz / sr) % 1.0;
                    let saw = phase * 2.0 - 1.0;
                    let s = (saw * 1.4).tanh() * env;
                    (s, s)
                }
            }
            FxKind::PaperSwish { crispness } => {
                let atk = (u / 0.22).min(1.0);
                let env = atk * (1.0 - u).max(0.0).powf(1.3);
                let fc = exp_interp(1200.0, 4200.0 + 3600.0 * crispness, u);
                svf_l.set_params(sr, fc, 1.1 + 1.2 * crispness);
                svf_r.set_params(sr, fc * 1.08, 1.1 + 1.2 * crispness);
                let (_, _, hp_l) = svf_l.process(nl);
                let (_, _, hp_r) = svf_r.process(nr);
                (hp_l * env * 1.4, hp_r * env * 1.4)
            }
            FxKind::MouseClick { double, crispness } => {
                let click_env = |dt: f32| {
                    if dt < 0.0 {
                        0.0
                    } else {
                        let atk = (dt / 0.0005).min(1.0);
                        atk * (-dt * 320.0).exp()
                    }
                };
                let e1 = click_env(t_sec);
                let e2 = if double {
                    click_env(t_sec - 0.115) * 0.9
                } else {
                    0.0
                };
                // Subtle mechanical release click ~18ms after press.
                let r1 = click_env(t_sec - 0.018) * 0.45;
                let fc = 2600.0 + 2200.0 * crispness;
                svf_l.set_params(sr, fc, 3.2);
                let (_, bp, _) = svf_l.process(rng.next_bipolar());
                let s = bp * (e1 + r1 + e2) * 2.2;
                (s, s)
            }
            FxKind::MarkerStroke {
                brightness,
                pressure,
            } => {
                let atk = (u / 0.08).min(1.0);
                let rel = ((1.0 - u) / 0.18).clamp(0.0, 1.0);
                let env = atk * rel * (0.85 + 0.15 * (u * 28.0).sin());
                let fc = exp_interp(1400.0, 2800.0 + 3400.0 * brightness, u);
                svf_l.set_params(sr, fc, 1.8 + 1.8 * pressure);
                svf_r.set_params(sr, fc * 1.06, 1.8 + 1.8 * pressure);
                let (_, bl, _) = svf_l.process(nl);
                let (_, br, _) = svf_r.process(nr);
                let end_fade = ((1.0 - u) / 0.02).clamp(0.0, 1.0);
                (bl * env * 2.0 * end_fade, br * env * 2.0 * end_fade)
            }
            FxKind::Coin { root_hz, shimmer } => {
                let atk = (t_sec / 0.002).min(1.0);
                // Classic bright two-note upward fourth/fifth sparkle (e.g. B5 -> E6).
                let is_second = u >= 0.22;
                let hz = if is_second { root_hz * 1.3348 } else { root_hz };
                let note_t = if is_second {
                    (u - 0.22) / 0.78
                } else {
                    u / 0.22
                };
                let env = atk
                    * if is_second {
                        (1.0 - note_t).max(0.0).powf(2.0)
                    } else {
                        1.0 - note_t * 0.25
                    };
                phase = (phase + hz / sr) % 1.0;
                phase_2 = (phase_2 + (hz * 2.0) / sr) % 1.0;
                let s = ((phase * TAU).sin() + (phase_2 * TAU).sin() * 0.35 * shimmer) * env;
                (s, s)
            }
            FxKind::Heartbeat { bpm, depth } => {
                let beat_sec = 60.0 / bpm.clamp(40.0, 180.0);
                let local = t_sec % beat_sec;
                let thump = |dt: f32, hz: f32, decay: f32| {
                    if dt < 0.0 {
                        0.0
                    } else {
                        let atk = (dt / 0.012).min(1.0);
                        atk * (-dt * decay).exp() * (dt * hz * TAU).sin()
                    }
                };
                // Lub-dub double pulse (~23% of beat interval apart).
                let lub = thump(local, 54.0 - 12.0 * depth, 14.0);
                let dub = thump(local - beat_sec * 0.24, 46.0 - 10.0 * depth, 18.0) * 0.72;
                let end_fade = ((1.0 - u) / 0.03).clamp(0.0, 1.0);
                let s = ((lub + dub) * 1.4).tanh() * end_fade;
                (s, s)
            }
            FxKind::Shepard {
                rising,
                speed,
                root_hz,
            } => {
                // 4 octave-spaced voices with raised-cosine spectral window (endless illusion).
                let dir = if rising { 1.0 } else { -1.0 };
                let rate = 0.2 + 1.4 * speed.clamp(0.0, 1.0);
                let base_shift = t_sec * rate * dir;
                let mut sum = 0.0_f32;
                for v in 0..4 {
                    let frac = (base_shift + v as f32 * 0.25).rem_euclid(1.0);
                    let win = 0.5 - 0.5 * (frac * TAU).cos();
                    let hz = root_hz.clamp(40.0, 440.0) * 2.0_f32.powf(frac * 4.0);
                    sum += win * (t_sec * hz * TAU).sin() * 0.35;
                }
                let env = (u / 0.05).min(1.0) * ((1.0 - u) / 0.015).clamp(0.0, 1.0);
                (sum * env, sum * env)
            }
            FxKind::ReverseCymbal { brightness } => {
                let env = u.powf(3.2);
                let end_cut = if u > 0.985 { (1.0 - u) / 0.015 } else { 1.0 };
                // Stacked inharmonic high metallic bands shaped by reverse envelope.
                let fc = 3600.0 + 4800.0 * brightness;
                svf_l.set_params(sr, fc, 1.8);
                svf_r.set_params(sr, fc * 1.13, 1.8);
                let (_, _, hp_l) = svf_l.process(nl);
                let (_, _, hp_r) = svf_r.process(nr);
                let s_l = (hp_l * 1.6 + (t_sec * 5230.0 * TAU).sin() * 0.05) * env * end_cut;
                let s_r = (hp_r * 1.6 + (t_sec * 6410.0 * TAU).sin() * 0.05) * env * end_cut;
                (s_l, s_r)
            }
            FxKind::CameraBeep { freq_hz, double } => {
                let beep_env = |dt: f32, dur: f32| {
                    if dt < 0.0 || dt > dur {
                        0.0
                    } else {
                        let a = (dt / 0.003).min(1.0);
                        let r = ((dur - dt) / 0.004).min(1.0);
                        a * r
                    }
                };
                let e = if double {
                    beep_env(t_sec, 0.065) + beep_env(t_sec - 0.105, 0.075)
                } else {
                    beep_env(t_sec, 0.095)
                };
                phase = (phase + freq_hz / sr) % 1.0;
                let s = (phase * TAU).sin() * e;
                (s, s)
            }
            FxKind::Scratch {
                intensity,
                direction,
            } => {
                // Quick forward-back record-scratch chirp envelope.
                let shape = (u * std::f32::consts::PI).sin().max(0.0).powf(0.8);
                let dir = if direction >= 0.0 { 1.0 } else { -1.0 };
                let chirp = (u * 3.0 * std::f32::consts::PI).sin() * dir;
                let hz = (420.0 + chirp * (320.0 + 480.0 * intensity)).max(60.0);
                phase = (phase + hz / sr) % 1.0;
                let grit_noise = rng.next_bipolar() * 0.18 * intensity;
                let s = (((phase * TAU).sin() + (phase * TAU * 2.0).sin() * 0.4 + grit_noise)
                    * (1.0 + intensity))
                    .tanh()
                    * shape;
                (s, s * 0.92)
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

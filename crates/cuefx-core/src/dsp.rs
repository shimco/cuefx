//! Denormal-safe, allocation-free DSP primitives for one-shot transitions & micro-SFX.

use std::f32::consts::{FRAC_PI_2, PI};

#[inline]
pub fn flush_denormal(x: f32) -> f32 {
    if x.abs() < 1.0e-20 {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn db_to_gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[inline]
pub fn gain_to_db(gain: f32) -> f32 {
    if gain <= 1.0e-6 {
        -120.0
    } else {
        20.0 * gain.log10()
    }
}

#[inline]
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) * 0.5 + 0.5) * FRAC_PI_2;
    (angle.cos(), angle.sin())
}

#[inline]
pub fn exp_interp(start: f32, end: f32, t: f32) -> f32 {
    let s = start.max(1.0);
    let e = end.max(1.0);
    s * (e / s).powf(t.clamp(0.0, 1.0))
}

#[derive(Clone, Debug, Default)]
pub struct PinkNoise {
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
    b4: f32,
    b5: f32,
    b6: f32,
}

impl PinkNoise {
    #[inline]
    pub fn process(&mut self, white: f32) -> f32 {
        self.b0 = flush_denormal(0.99886 * self.b0 + white * 0.0555179);
        self.b1 = flush_denormal(0.99332 * self.b1 + white * 0.0750759);
        self.b2 = flush_denormal(0.96900 * self.b2 + white * 0.153_852);
        self.b3 = flush_denormal(0.86650 * self.b3 + white * 0.3104856);
        self.b4 = flush_denormal(0.55000 * self.b4 + white * 0.5329522);
        self.b5 = flush_denormal(-0.7616 * self.b5 - white * 0.0168980);
        let out =
            self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + white * 0.5362;
        self.b6 = white * 0.115926;
        out * 0.11
    }
}

/// Zero-delay-feedback (TPT) state variable filter returning `(lowpass, bandpass, highpass)`.
#[derive(Clone, Debug)]
pub struct Svf {
    ic1eq: f32,
    ic2eq: f32,
    g: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Svf {
    pub fn new(sample_rate: f32, cutoff_hz: f32, q: f32) -> Self {
        let mut s = Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
            g: 0.0,
            k: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
        };
        s.set_params(sample_rate, cutoff_hz, q);
        s
    }

    #[inline]
    pub fn set_params(&mut self, sample_rate: f32, cutoff_hz: f32, q: f32) {
        let fc = cutoff_hz.clamp(20.0, sample_rate * 0.45);
        let q = q.clamp(0.4, 18.0);
        self.g = (PI * fc / sample_rate).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> (f32, f32, f32) {
        let v3 = x - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        let hp = x - self.k * v1 - v2;
        (v2, v1, hp)
    }
}

/// Compact damped stereo room tail for impacts, chimes, and heavy hits.
#[derive(Clone, Debug)]
struct DampedComb {
    buf: Vec<f32>,
    pos: usize,
    store: f32,
    fb: f32,
    damp: f32,
}

impl DampedComb {
    fn new(len: usize, fb: f32, damp: f32) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            pos: 0,
            store: 0.0,
            fb,
            damp,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let out = self.buf[self.pos];
        self.store = flush_denormal(out * (1.0 - self.damp) + self.store * self.damp);
        self.buf[self.pos] = flush_denormal(x + self.store * self.fb);
        self.pos = (self.pos + 1) % self.buf.len();
        out
    }
}

#[derive(Clone, Debug)]
pub struct TailSpace {
    l1: DampedComb,
    l2: DampedComb,
    r1: DampedComb,
    r2: DampedComb,
}

impl TailSpace {
    pub fn new(sr: f32) -> Self {
        let ms = |m: f32| ((m * 0.001 * sr).round() as usize).max(8);
        Self {
            l1: DampedComb::new(ms(29.7), 0.78, 0.42),
            l2: DampedComb::new(ms(37.1), 0.76, 0.46),
            r1: DampedComb::new(ms(31.3), 0.78, 0.42),
            r2: DampedComb::new(ms(40.9), 0.76, 0.46),
        }
    }

    #[inline]
    pub fn process(&mut self, l: f32, r: f32, amount: f32) -> (f32, f32) {
        if amount <= 0.001 {
            return (l, r);
        }
        let in_l = l * 0.7 + r * 0.3;
        let in_r = r * 0.7 + l * 0.3;
        let wl = 0.5 * (self.l1.process(in_l) + self.l2.process(in_l));
        let wr = 0.5 * (self.r1.process(in_r) + self.r2.process(in_r));
        let a = amount.clamp(0.0, 1.0) * 0.55;
        (l + wl * a, r + wr * a)
    }
}

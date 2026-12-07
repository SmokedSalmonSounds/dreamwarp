//! Small DSP building blocks. Nothing here allocates after construction,
//! so everything is safe to call from the audio thread.

use std::f32::consts::{PI, TAU};

#[inline]
pub fn wrap01(x: f32) -> f32 {
    x - x.floor()
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Coefficient for a one-pole lowpass with cutoff `fc`.
pub fn one_pole_coef(fc: f32, sr: f32) -> f32 {
    1.0 - (-TAU * fc / sr).exp()
}

#[inline]
fn hermite(t: f32, p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    let c1 = 0.5 * (p2 - p0);
    let c2 = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
    let c3 = 0.5 * (p3 - p0) + 1.5 * (p1 - p2);
    ((c3 * t + c2) * t + c1) * t + p1
}

/// Circular delay line with fractional (cubic Hermite) reads.
pub struct DelayLine {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
}

impl DelayLine {
    pub fn new(max_delay_samples: usize) -> Self {
        let len = (max_delay_samples + 4).next_power_of_two().max(8);
        Self {
            buf: vec![0.0; len],
            mask: len - 1,
            pos: 0,
        }
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    pub fn push(&mut self, x: f32) {
        self.pos = (self.pos + 1) & self.mask;
        self.buf[self.pos] = x;
    }

    #[inline]
    fn at(&self, k: usize) -> f32 {
        self.buf[self.pos.wrapping_sub(k) & self.mask]
    }

    /// Read `delay` samples back from the most recent push (fractional).
    #[inline]
    pub fn read(&self, delay: f32) -> f32 {
        let d = delay.clamp(1.0, (self.mask - 3) as f32);
        let n = d as usize;
        let t = d - n as f32;
        hermite(t, self.at(n - 1), self.at(n), self.at(n + 1), self.at(n + 2))
    }
}

#[derive(Default, Clone, Copy)]
pub struct OnePole {
    z: f32,
}

impl OnePole {
    #[inline]
    pub fn lowpass(&mut self, x: f32, coef: f32) -> f32 {
        self.z += coef * (x - self.z);
        self.z
    }

    #[inline]
    pub fn highpass(&mut self, x: f32, coef: f32) -> f32 {
        x - self.lowpass(x, coef)
    }

    pub fn reset(&mut self) {
        self.z = 0.0;
    }
}

#[derive(Default, Clone, Copy)]
struct Allpass1 {
    x1: f32,
    y1: f32,
}

impl Allpass1 {
    #[inline]
    fn process(&mut self, x: f32, a: f32) -> f32 {
        let y = a * x + self.x1 - a * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// Six-stage swept allpass phaser with feedback. Returns the allpass branch only;
/// the caller mixes it with the dry signal to create the notches.
#[derive(Default)]
pub struct Phaser {
    stages: [Allpass1; 6],
    fb: f32,
}

impl Phaser {
    #[inline]
    pub fn process(&mut self, x: f32, fc: f32, sr: f32, feedback: f32) -> f32 {
        let w = (PI * fc / sr).tan();
        let a = (w - 1.0) / (w + 1.0);
        let mut y = x + feedback * self.fb;
        for s in &mut self.stages {
            y = s.process(y, a);
        }
        self.fb = y.tanh();
        // Feedback raises the average power by 1 / (1 - fb^2); undo that so
        // Resonance changes the character, not the loudness.
        y * (1.0 - feedback * feedback).sqrt()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Schroeder allpass diffuser, used to smear transients before the reverb.
pub struct Diffuser {
    line: DelayLine,
    delay: f32,
}

impl Diffuser {
    pub fn new(ms: f32, sr: f32) -> Self {
        let delay = ms * 0.001 * sr;
        Self {
            line: DelayLine::new(delay as usize + 4),
            delay,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32, g: f32) -> f32 {
        let d = self.line.read(self.delay);
        let w = x + g * d;
        self.line.push(w);
        d - g * w
    }

    pub fn clear(&mut self) {
        self.line.clear();
    }
}

const FDN_MS: [f32; 8] = [29.7, 37.1, 41.1, 43.7, 53.3, 59.9, 67.7, 73.1];
pub const FDN_MAX_SIZE: f32 = 2.0;

/// 8-line feedback delay network reverb with modulated delay taps
/// (which gives it a slow, chorused "swirl").
pub struct Fdn {
    lines: [DelayLine; 8],
    damp: [OnePole; 8],
    base: [f32; 8],
    mod_phase: f32,
    sr: f32,
}

impl Fdn {
    pub fn new(sr: f32) -> Self {
        let base = FDN_MS.map(|ms| ms * 0.001 * sr);
        Self {
            lines: std::array::from_fn(|i| {
                DelayLine::new((base[i] * FDN_MAX_SIZE + 0.01 * sr) as usize)
            }),
            damp: [OnePole::default(); 8],
            base,
            mod_phase: 0.0,
            sr,
        }
    }

    pub fn clear(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.damp.iter_mut().for_each(OnePole::reset);
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn process(
        &mut self,
        in_l: f32,
        in_r: f32,
        size: f32,
        decay_s: f32,
        damp_coef: f32,
        mod_hz: f32,
        mod_depth: f32,
    ) -> (f32, f32) {
        self.mod_phase = wrap01(self.mod_phase + mod_hz / self.sr);
        let size = size.clamp(0.1, FDN_MAX_SIZE);
        let mut y = [0.0f32; 8];
        for (i, yi) in y.iter_mut().enumerate() {
            let m = (TAU * (self.mod_phase + i as f32 * 0.125)).sin();
            let d = self.base[i] * size + mod_depth * m;
            // Gain that gives -60 dB after `decay_s` seconds.
            let g = (-6.907_755 * d / (self.sr * decay_s)).exp();
            *yi = self.damp[i].lowpass(self.lines[i].read(d), damp_coef) * g;
        }

        let out_l = (y[0] + y[2] + y[4] + y[6]) * 0.5;
        let out_r = (y[1] + y[3] + y[5] + y[7]) * 0.5;

        hadamard8(&mut y);
        for (i, yi) in y.iter().enumerate() {
            let input = if i % 2 == 0 { in_l } else { in_r };
            self.lines[i].push(yi + input * 0.5);
        }
        (out_l, out_r)
    }
}

/// Normalised 8-point fast Walsh-Hadamard transform (an orthogonal mixing matrix).
#[inline]
fn hadamard8(v: &mut [f32; 8]) {
    let mut h = 1;
    while h < 8 {
        let mut i = 0;
        while i < 8 {
            for j in i..i + h {
                let (a, b) = (v[j], v[j + h]);
                v[j] = a + b;
                v[j + h] = a - b;
            }
            i += h * 2;
        }
        h *= 2;
    }
    const NORM: f32 = 0.353_553_4; // 1 / sqrt(8)
    v.iter_mut().for_each(|x| *x *= NORM);
}

/// Two-head crossfading delay pitch shifter (used for the shimmer octave).
pub struct PitchShifter {
    line: DelayLine,
    phase: f32,
    window: f32,
}

impl PitchShifter {
    pub fn new(sr: f32) -> Self {
        let window = 0.06 * sr;
        Self {
            line: DelayLine::new(window as usize + 8),
            phase: 0.0,
            window,
        }
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.phase = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32, ratio: f32) -> f32 {
        self.line.push(x);
        self.phase = wrap01(self.phase + (ratio - 1.0) / self.window);
        let p1 = self.phase;
        let p2 = wrap01(p1 + 0.5);
        let h1 = self.line.read(1.0 + (1.0 - p1) * self.window);
        let h2 = self.line.read(1.0 + (1.0 - p2) * self.window);
        // Half-sine windows offset by half a period sum to constant power.
        h1 * (PI * p1).sin() + h2 * (PI * p2).sin()
    }
}

/// Smooth random walk in [-1, 1], used to make the modulation feel less mechanical.
pub struct Drift {
    rng: u32,
    value: f32,
    target: f32,
    counter: u32,
}

impl Default for Drift {
    fn default() -> Self {
        Self {
            rng: 0x9E37_79B9,
            value: 0.0,
            target: 0.0,
            counter: 0,
        }
    }
}

impl Drift {
    #[inline]
    pub fn next(&mut self, sr: f32) -> f32 {
        if self.counter == 0 {
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            self.target = self.rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
            self.counter = (0.5 * sr) as u32;
        }
        self.counter -= 1;
        self.value += (self.target - self.value) * (6.0 / sr);
        self.value
    }
}

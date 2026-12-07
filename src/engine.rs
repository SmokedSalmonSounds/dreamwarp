//! The Dreamwarp signal chain, independent of any plugin framework so it can be
//! unit tested directly.
//!
//! Chain: Warp (vibrato/chorus) -> Phaser -> Ping-pong tape echo
//!        -> Space (diffused FDN reverb with octave-up shimmer) -> Width -> Mix

use crate::dsp::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Master intensity. 0.5 = knobs as set, 0 = everything off, 1 = everything doubled.
    pub trip: f32,
    pub rate_hz: f32,
    pub warp: f32,
    pub phaser: f32,
    pub resonance: f32,
    pub echo: f32,
    pub echo_time_ms: f32,
    pub feedback: f32,
    pub space: f32,
    pub decay_s: f32,
    pub shimmer: f32,
    pub width: f32,
    pub mix: f32,
    /// Linear output gain.
    pub out_gain: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl Settings {
    pub const DEFAULT: Self = Self {
            trip: 0.5,
            rate_hz: 0.25,
            warp: 0.3,
            phaser: 0.6,
            resonance: 0.5,
            echo: 0.25,
            echo_time_ms: 375.0,
            feedback: 0.45,
            space: 0.35,
            decay_s: 4.0,
            shimmer: 0.2,
            width: 1.3,
            mix: 1.0,
            out_gain: 1.0,
    };
}

pub const MAX_ECHO_MS: f32 = 2000.0;

pub struct Engine {
    sr: f32,
    lfo_phase: f32,
    warp_phase: f32,
    drift: Drift,
    warp_lines: [DelayLine; 2],
    phasers: [Phaser; 2],
    echo_lines: [DelayLine; 2],
    echo_hp: [OnePole; 2],
    echo_lp: [OnePole; 2],
    diffusers: [[Diffuser; 4]; 2],
    reverb: Fdn,
    shifters: [PitchShifter; 2],
    shimmer_hp: [OnePole; 2],
    send_hp: [OnePole; 2],
    rev_last: [f32; 2],
    /// Echo time in samples, smoothed so jumps (tempo changes, division
    /// switches) glide like tape instead of clicking. 0 = not yet set.
    echo_t: f32,
    echo_t_c: f32,
    echo_hp_c: f32,
    echo_lp_c: f32,
    damp_c: f32,
    shimmer_hp_c: f32,
    send_hp_c: f32,
}

impl Engine {
    pub fn new(sr: f32) -> Self {
        let echo_max = (MAX_ECHO_MS * 0.001 * sr * 1.05) as usize + 16;
        const DIFF_MS: [[f32; 4]; 2] = [[4.77, 3.59, 12.73, 9.31], [5.13, 3.89, 11.97, 8.71]];
        Self {
            sr,
            lfo_phase: 0.0,
            warp_phase: 0.0,
            drift: Drift::default(),
            warp_lines: std::array::from_fn(|_| DelayLine::new((0.02 * sr) as usize)),
            phasers: Default::default(),
            echo_lines: std::array::from_fn(|_| DelayLine::new(echo_max)),
            echo_hp: Default::default(),
            echo_lp: Default::default(),
            diffusers: std::array::from_fn(|c| {
                std::array::from_fn(|i| Diffuser::new(DIFF_MS[c][i], sr))
            }),
            reverb: Fdn::new(sr),
            shifters: std::array::from_fn(|_| PitchShifter::new(sr)),
            shimmer_hp: Default::default(),
            send_hp: Default::default(),
            rev_last: [0.0; 2],
            echo_t: 0.0,
            echo_t_c: one_pole_coef(3.0, sr),
            echo_hp_c: one_pole_coef(160.0, sr),
            echo_lp_c: one_pole_coef(3800.0, sr),
            damp_c: one_pole_coef(6500.0, sr),
            shimmer_hp_c: one_pole_coef(400.0, sr),
            send_hp_c: one_pole_coef(220.0, sr),
        }
    }

    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
        self.warp_phase = 0.0;
        self.warp_lines.iter_mut().for_each(DelayLine::clear);
        self.phasers.iter_mut().for_each(Phaser::reset);
        self.echo_lines.iter_mut().for_each(DelayLine::clear);
        self.echo_hp.iter_mut().for_each(OnePole::reset);
        self.echo_lp.iter_mut().for_each(OnePole::reset);
        self.diffusers.iter_mut().flatten().for_each(Diffuser::clear);
        self.reverb.clear();
        self.shifters.iter_mut().for_each(PitchShifter::clear);
        self.shimmer_hp.iter_mut().for_each(OnePole::reset);
        self.send_hp.iter_mut().for_each(OnePole::reset);
        self.rev_last = [0.0; 2];
        self.echo_t = 0.0;
    }

    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, s: &Settings) -> (f32, f32) {
        let sr = self.sr;

        // The Trip macro scales every effect amount together.
        let intensity = (s.trip * 2.0).clamp(0.0, 2.0);
        let warp = (s.warp * intensity).min(1.0);
        let phaser = (s.phaser * intensity).min(1.0);
        let echo = (s.echo * intensity).min(1.0);
        let space = (s.space * intensity).min(1.0);
        let shimmer = (s.shimmer * intensity).min(1.0);

        // Modulation sources: a main LFO, a faster "warp" LFO, plus random drift.
        let drift = self.drift.next(sr);
        let rate = s.rate_hz * (1.0 + 0.35 * s.trip * drift);
        self.lfo_phase = wrap01(self.lfo_phase + rate / sr);
        self.warp_phase = wrap01(self.warp_phase + rate * 1.618 / sr);
        let lfo = [
            (TAU * self.lfo_phase).sin(),
            (TAU * (self.lfo_phase + 0.25)).sin(), // 90 degrees apart: stereo swirl
        ];
        let wob = [
            (TAU * self.warp_phase).sin(),
            (TAU * (self.warp_phase + 0.37)).sin(),
        ];

        let input = [in_l, in_r];
        let mut x = input;

        // 1. Warp: modulated short delay, crossfaded in (vibrato -> chorus/flange).
        let base = 0.008 * sr;
        let depth = 0.0045 * sr * warp;
        for c in 0..2 {
            self.warp_lines[c].push(x[c]);
            let w = self.warp_lines[c].read(base + depth * (0.8 * wob[c] + 0.2 * drift));
            x[c] = lerp(x[c], w, warp);
        }

        // 2. Phaser: exponential sweep 150 Hz .. 6 kHz. The notches remove energy
        // (about -3 dB at full depth), so add make-up gain to keep the level steady.
        let ph_makeup = 1.0 / ((1.0 - 0.5 * phaser).powi(2) + (0.5 * phaser).powi(2)).sqrt();
        for c in 0..2 {
            let fc = (150.0 * 40.0f32.powf(0.5 + 0.5 * lfo[c])).min(0.45 * sr);
            let ap = self.phasers[c].process(x[c], fc, sr, s.resonance);
            x[c] = (x[c] * (1.0 - 0.5 * phaser) + ap * 0.5 * phaser) * ph_makeup;
        }

        // 3. Ping-pong tape echo with wow, filtered + saturated feedback.
        let target_t = (s.echo_time_ms.min(MAX_ECHO_MS) * 0.001 * sr).max(1.0);
        if self.echo_t == 0.0 {
            self.echo_t = target_t;
        }
        self.echo_t += (target_t - self.echo_t) * self.echo_t_c;
        let t = self.echo_t;
        let mut taps = [0.0f32; 2];
        let mut fb = [0.0f32; 2];
        for c in 0..2 {
            taps[c] = self.echo_lines[c].read(t * (1.0 + 0.006 * (0.3 + warp) * wob[c]));
            let hp = self.echo_hp[c].highpass(taps[c], self.echo_hp_c);
            fb[c] = self.echo_lp[c].lowpass(hp, self.echo_lp_c).tanh();
        }
        for c in 0..2 {
            // Cross-feedback makes repeats bounce between the speakers.
            self.echo_lines[c].push(x[c] + s.feedback * fb[1 - c]);
            x[c] += echo * taps[c];
        }

        // 4. Space: diffused FDN reverb, with an octave-up shimmer fed back into it.
        let mut send = [0.0f32; 2];
        for c in 0..2 {
            let sh = self.shifters[c].process(self.rev_last[c], 2.0);
            let sh = self.shimmer_hp[c].highpass(sh, self.shimmer_hp_c);
            // Low cut on the send keeps the tail from turning into low-mid mud.
            let dry_send = self.send_hp[c].highpass(x[c], self.send_hp_c);
            let mut v = (dry_send * 0.6 + shimmer * 0.6 * sh).tanh();
            for d in &mut self.diffusers[c] {
                v = d.process(v, 0.6);
            }
            send[c] = v;
        }
        let size = (0.7 + s.decay_s * 0.05).min(1.8);
        let (rl, rr) = self.reverb.process(
            send[0],
            send[1],
            size,
            s.decay_s.max(0.1),
            self.damp_c,
            0.3 + 0.4 * s.trip,
            (0.0008 + 0.0015 * s.trip) * sr,
        );
        self.rev_last = [rl, rr];
        let rev = [rl, rr];
        for c in 0..2 {
            x[c] = x[c] * (1.0 - 0.5 * space) + rev[c] * space;
        }

        // 5. Mid/side width.
        let mid = 0.5 * (x[0] + x[1]);
        let side = 0.5 * (x[0] - x[1]) * s.width;
        x = [mid + side, mid - side];

        // 6. Dry/wet and output gain.
        let out_l = lerp(input[0], x[0], s.mix) * s.out_gain;
        let out_r = lerp(input[1], x[1], s.mix) * s.out_gain;

        if !(out_l.is_finite() && out_r.is_finite()) {
            self.reset();
            return (0.0, 0.0);
        }
        (out_l, out_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(state: &mut u32) -> f32 {
        *state ^= *state << 13;
        *state ^= *state >> 17;
        *state ^= *state << 5;
        *state as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    #[test]
    fn trip_zero_is_transparent() {
        let mut e = Engine::new(48_000.0);
        let s = Settings {
            trip: 0.0,
            width: 1.0,
            ..Default::default()
        };
        let mut rng = 1;
        for _ in 0..48_000 {
            let (l, r) = (noise(&mut rng), noise(&mut rng));
            let (ol, or) = e.process(l, r, &s);
            assert!((ol - l).abs() < 1e-6 && (or - r).abs() < 1e-6);
        }
    }

    #[test]
    fn extreme_settings_stay_bounded() {
        for sr in [44_100.0, 96_000.0] {
            let mut e = Engine::new(sr);
            let s = Settings {
                trip: 1.0,
                rate_hz: 8.0,
                warp: 1.0,
                phaser: 1.0,
                resonance: 0.9,
                echo: 1.0,
                echo_time_ms: 20.0,
                feedback: 0.95,
                space: 1.0,
                decay_s: 20.0,
                shimmer: 1.0,
                width: 2.0,
                mix: 1.0,
                out_gain: 1.0,
            };
            let mut rng = 7;
            let mut peak = 0.0f32;
            for i in 0..(sr as usize * 6) {
                // 3 s of full-scale noise, then 3 s of silence (tail).
                let a = if i < sr as usize * 3 { 1.0 } else { 0.0 };
                let (l, r) = e.process(noise(&mut rng) * a, noise(&mut rng) * a, &s);
                assert!(l.is_finite() && r.is_finite());
                peak = peak.max(l.abs()).max(r.abs());
            }
            assert!(peak < 12.0, "peak {peak} at {sr} Hz");
        }
    }

    #[test]
    fn default_settings_produce_a_tail() {
        let mut e = Engine::new(44_100.0);
        let s = Settings::default();
        e.process(1.0, 1.0, &s);
        let mut energy = 0.0;
        for _ in 0..44_100 {
            let (l, r) = e.process(0.0, 0.0, &s);
            energy += l * l + r * r;
        }
        assert!(energy > 1e-3, "no echo/reverb tail (energy {energy})");
    }
}

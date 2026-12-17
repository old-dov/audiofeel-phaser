//! Phaser DSP: a cascade of first-order all-pass filters whose break frequency is swept by an
//! LFO, with optional feedback around the cascade. Summing the all-pass output with the dry
//! signal carves the moving notches.

use std::f32::consts::{PI, TAU};

pub const MAX_STAGES: usize = 12;

/// First-order all-pass section: y = a*x + s ; s = x - a*y.
#[derive(Clone, Copy, Default)]
struct AllPass {
    s: f32,
}

impl AllPass {
    #[inline]
    fn process(&mut self, x: f32, a: f32) -> f32 {
        let y = a * x + self.s;
        self.s = x - a * y;
        y
    }
}

/// One channel: the all-pass cascade plus the feedback memory.
#[derive(Clone, Copy)]
pub struct PhaserChannel {
    stages: [AllPass; MAX_STAGES],
    feedback_mem: f32,
}

impl Default for PhaserChannel {
    fn default() -> Self {
        Self { stages: [AllPass::default(); MAX_STAGES], feedback_mem: 0.0 }
    }
}

impl PhaserChannel {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// `coeff` is the all-pass coefficient for the current break frequency. Returns the wet
    /// (all-passed) signal.
    #[inline]
    pub fn process_wet(&mut self, x: f32, coeff: f32, n_stages: usize, feedback: f32) -> f32 {
        // Soft-clip the feedback path so high feedback settings stay bounded.
        let mut v = x + feedback * self.feedback_mem;
        v = v.clamp(-8.0, 8.0);
        for st in self.stages.iter_mut().take(n_stages) {
            v = st.process(v, coeff);
        }
        self.feedback_mem = v.tanh();
        v
    }
}

/// Coefficient of a first-order all-pass whose 90 degree point sits at `freq` Hz.
#[inline]
pub fn allpass_coeff(freq: f32, sample_rate: f32) -> f32 {
    let f = freq.clamp(10.0, sample_rate * 0.45);
    let t = (PI * f / sample_rate).tan();
    (t - 1.0) / (t + 1.0)
}

/// Sine LFO in [-1, 1] from a phase in [0, 1).
#[inline]
pub fn lfo(phase: f32) -> f32 {
    (phase * TAU).sin()
}

/// Break frequency swept `depth` octaves either side of `center` by an LFO value in [-1, 1].
#[inline]
pub fn swept_frequency(center: f32, depth_octaves: f32, lfo_value: f32) -> f32 {
    center * (depth_octaves * lfo_value).exp2()
}


/// Magnitude (dB) of the whole effect at `freq` Hz for a given all-pass coefficient: dry/wet sum
/// with the feedback loop treated as linear (the `tanh` in the audio path only acts on big peaks).
/// Used by the editor to draw the notches.
pub fn response_db(
    freq: f32,
    sample_rate: f32,
    coeff: f32,
    n_stages: usize,
    feedback: f32,
    mix: f32,
    invert: bool,
) -> f32 {
    type C = (f32, f32);
    fn mul(a: C, b: C) -> C {
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    }
    fn div(a: C, b: C) -> C {
        let d = b.0 * b.0 + b.1 * b.1;
        ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
    }
    let w = TAU * freq / sample_rate;
    let zi: C = (w.cos(), -w.sin());
    // One all-pass stage: (a + z^-1) / (1 + a z^-1).
    let stage = div((coeff + zi.0, zi.1), (1.0 + coeff * zi.0, coeff * zi.1));
    let mut cascade: C = (1.0, 0.0);
    for _ in 0..n_stages {
        cascade = mul(cascade, stage);
    }
    // With feedback through one sample of delay: W = A / (1 - fb * z^-1 * A).
    let fb_term = mul(zi, cascade);
    let wet = div(cascade, (1.0 - feedback * fb_term.0, -feedback * fb_term.1));
    let sign = if invert { -1.0 } else { 1.0 };
    let wmix = mix * 0.5;
    let out: C = ((1.0 - wmix) + wmix * sign * wet.0, wmix * sign * wet.1);
    let mag = (out.0 * out.0 + out.1 * out.1).sqrt().max(1e-6);
    (20.0 * mag.log10()).clamp(-40.0, 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allpass_has_unit_gain() {
        // An all-pass must not change the level of a steady sine.
        let sr = 48_000.0;
        let a = allpass_coeff(1_000.0, sr);
        let mut st = AllPass::default();
        let mut peak = 0.0_f32;
        for n in 0..48_000 {
            let x = (TAU * 440.0 * n as f32 / sr).sin();
            let y = st.process(x, a);
            if n > 4_800 {
                peak = peak.max(y.abs());
            }
        }
        assert!((peak - 1.0).abs() < 0.01, "peak {peak}");
    }

    #[test]
    fn high_feedback_stays_bounded() {
        let sr = 48_000.0;
        let mut ch = PhaserChannel::default();
        let mut peak = 0.0_f32;
        for n in 0..96_000 {
            let x = (TAU * 220.0 * n as f32 / sr).sin() * 0.5;
            let f = swept_frequency(800.0, 2.0, lfo(n as f32 * 0.4 / sr));
            let y = ch.process_wet(x, allpass_coeff(f, sr), MAX_STAGES, 0.95);
            assert!(y.is_finite());
            peak = peak.max(y.abs());
        }
        assert!(peak < 10.0, "peak {peak}");
    }

    #[test]
    fn sweep_stays_in_range() {
        let f = swept_frequency(1_000.0, 2.0, 1.0);
        assert!((f - 4_000.0).abs() < 1.0);
        let f = swept_frequency(1_000.0, 2.0, -1.0);
        assert!((f - 250.0).abs() < 1.0);
    }

    #[test]
    fn response_has_deep_notches_at_full_mix_and_is_flat_at_zero_mix() {
        let sr = 48_000.0;
        let a = allpass_coeff(1_000.0, sr);
        let mut min_db = 12.0_f32;
        for i in 0..2000 {
            let f = 20.0 * (1000.0_f32).powf(i as f32 / 2000.0);
            min_db = min_db.min(response_db(f, sr, a, 4, 0.0, 1.0, false));
            assert!(response_db(f, sr, a, 4, 0.3, 0.0, false).abs() < 0.01);
        }
        assert!(min_db < -25.0, "min {min_db}");
    }
}

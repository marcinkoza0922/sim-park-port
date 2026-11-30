//! Sample-rate conversion from a source rate to the output rate, one output frame at a time.
//!
//! The source position is 32.32 fixed point, so the conversion is exact integer arithmetic:
//! the same input always gives the same output on every platform.

const ONE: u64 = 1 << 32;
const FRACTION: u64 = ONE - 1;

/// How output samples between source samples are computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Interpolation {
    /// Straight line between neighbouring source samples. Cheap, and much less harsh than
    /// holding when 22,050 Hz sounds are played at 44.1 or 48 kHz.
    #[default]
    Linear,
    /// Zero-order hold: each source sample repeats until the next one (the stair-step sound of
    /// a sound card playing at the source rate with no filtering).
    Hold,
}

/// Converts a pulled stream of source samples to the output rate.
#[derive(Debug, Clone)]
pub(crate) struct Resampler {
    mode: Interpolation,
    /// Source frames per output frame, 32.32.
    step: u64,
    /// Position between `a` and `b`, 0.32.
    frac: u64,
    a: Option<i64>,
    b: Option<i64>,
    primed: bool,
}

impl Resampler {
    pub(crate) fn new(source_rate: u32, output_rate: u32, mode: Interpolation) -> Self {
        // Rounded up, so a sound of n source frames lasts at most n × output / source frames
        // (exactly that when it divides), never one frame more.
        let output_rate = u64::from(output_rate.max(1));
        let step = (u64::from(source_rate) << 32).div_ceil(output_rate);
        Self { mode, step: step.max(1), frac: 0, a: None, b: None, primed: false }
    }

    /// The next output sample, pulling source samples from `pull` as the position passes them.
    /// `None` once the source has ended (`pull` returned `None`) and its last sample is behind.
    /// After the last source sample, linear interpolation runs towards silence.
    pub(crate) fn next(&mut self, mut pull: impl FnMut() -> Option<i16>) -> Option<i64> {
        if !self.primed {
            self.primed = true;
            self.a = pull().map(i64::from);
            self.b = self.a.and_then(|_| pull().map(i64::from));
        }
        let a = self.a?;
        let out = match self.mode {
            Interpolation::Hold => a,
            Interpolation::Linear => {
                let b = self.b.unwrap_or(0);
                // frac < 2^32 and |b - a| < 2^17, so this can't overflow.
                a + (((b - a) * i64::from(self.frac_u32())) >> 32)
            }
        };
        self.frac += self.step;
        while self.frac >= ONE {
            self.frac -= ONE;
            self.a = self.b;
            self.b = self.a.and_then(|_| pull().map(i64::from));
        }
        Some(out)
    }

    fn frac_u32(&self) -> u32 {
        u32::try_from(self.frac & FRACTION).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(input: &[i16], from: u32, to: u32, mode: Interpolation) -> Vec<i64> {
        let mut r = Resampler::new(from, to, mode);
        let mut it = input.iter().copied();
        std::iter::from_fn(|| r.next(|| it.next())).take(100_000).collect()
    }

    #[test]
    fn same_rate_passes_through() {
        let input = [5, -7, 32767, -32768, 0, 1];
        let out = run(&input, 22_050, 22_050, Interpolation::Linear);
        assert_eq!(out, input.map(i64::from));
    }

    #[test]
    fn doubling_linear_gives_midpoints() {
        let out = run(&[0, 100, 200, -200], 11_025, 22_050, Interpolation::Linear);
        // The last sample interpolates towards silence.
        assert_eq!(out, [0, 50, 100, 150, 200, 0, -200, -100]);
    }

    #[test]
    fn doubling_hold_repeats() {
        let out = run(&[1, 2, 3], 11_025, 22_050, Interpolation::Hold);
        assert_eq!(out, [1, 1, 2, 2, 3, 3]);
    }

    #[test]
    fn halving_skips() {
        let out = run(&[1, 2, 3, 4, 5], 44_100, 22_050, Interpolation::Linear);
        assert_eq!(out, [1, 3, 5]);
    }

    #[test]
    fn empty_source_ends_at_once() {
        assert_eq!(run(&[], 22_050, 48_000, Interpolation::Linear), []);
    }

    #[test]
    fn dc_is_preserved() {
        let input = [1000; 2205];
        let out = run(&input, 22_050, 48_000, Interpolation::Linear);
        // Every sample but the last interval (which runs to silence) stays at the DC level.
        let interior = &out[..out.len() - 3];
        assert!(interior.iter().all(|&s| s == 1000));
        assert_eq!(out.len(), 4800);
    }

    /// A 1 kHz sine at 22,050 Hz keeps its frequency at 48 kHz: one second has 2,000 sign
    /// changes, and the waveform stays close to the ideal sine.
    #[test]
    #[expect(clippy::cast_possible_truncation, reason = "test signal within i16")]
    fn sine_keeps_its_frequency() {
        let tone = |rate: f64, n: usize| -> Vec<i16> {
            (0..n)
                .map(|i| {
                    let phase = 2.0 * std::f64::consts::PI * 1000.0 * (i as f64 + 0.25) / rate;
                    (phase.sin() * 20_000.0).round() as i16
                })
                .collect()
        };
        let out = run(&tone(22_050.0, 22_050), 22_050, 48_000, Interpolation::Linear);
        assert_eq!(out.len(), 48_000);
        let crossings = out.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
        assert!((1998..=2001).contains(&crossings), "{crossings} sign changes");
        let ideal: Vec<f64> = (0..out.len())
            .map(|i| {
                let t = i as f64 / 48_000.0 + 0.25 / 22_050.0;
                (2.0 * std::f64::consts::PI * 1000.0 * t).sin() * 20_000.0
            })
            .collect();
        let worst = out[..47_990]
            .iter()
            .zip(&ideal)
            .map(|(&o, &i)| (o as f64 - i).abs())
            .fold(0.0, f64::max);
        // Linear interpolation of a 1 kHz tone sampled at 22 kHz is off by at most ~1.1 %.
        assert!(worst < 300.0, "worst error {worst}");
    }
}

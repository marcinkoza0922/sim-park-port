//! Gain ramps for fades: a 16.16 gain that moves linearly to a target over a number of frames.

/// Frames in `ms` milliseconds at `rate` Hz (rounded down, saturating).
pub(crate) fn ms_to_frames(ms: u32, rate: u32) -> u32 {
    u32::try_from(u64::from(ms) * u64::from(rate) / 1000).unwrap_or(u32::MAX)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ramp {
    current: u32,
    target: u32,
    remaining: u32,
}

impl Ramp {
    pub(crate) const fn at(gain: u32) -> Self {
        Self { current: gain, target: gain, remaining: 0 }
    }

    /// Starts moving to `target` over `frames` frames (at once if `frames` is 0).
    pub(crate) fn set(&mut self, target: u32, frames: u32) {
        self.target = target;
        self.remaining = frames;
        if frames == 0 {
            self.current = target;
        }
    }

    /// Advances one frame and returns the gain for it. Each step divides the remaining distance
    /// by the remaining frames, so the ramp lands exactly on its target.
    pub(crate) fn next(&mut self) -> u32 {
        if self.remaining > 0 {
            let distance = i64::from(self.target) - i64::from(self.current);
            let stepped = i64::from(self.current) + distance / i64::from(self.remaining);
            self.current = u32::try_from(stepped).unwrap_or(self.target);
            self.remaining -= 1;
        }
        self.current
    }

    #[cfg(test)]
    pub(crate) fn current(self) -> u32 {
        self.current
    }

    #[cfg(test)]
    pub(crate) fn target(self) -> u32 {
        self.target
    }

    /// Whether the ramp has reached its target.
    pub(crate) fn is_settled(self) -> bool {
        self.remaining == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lands_exactly_on_target() {
        let mut r = Ramp::at(65536);
        r.set(0, 4);
        let steps: Vec<u32> = (0..6).map(|_| r.next()).collect();
        assert_eq!(steps, [49152, 32768, 16384, 0, 0, 0]);
        assert!(r.is_settled());

        r.set(65536, 3); // 65536 / 3 doesn't divide evenly
        let steps: Vec<u32> = (0..3).map(|_| r.next()).collect();
        assert_eq!(steps, [21845, 43690, 65536]);
    }

    #[test]
    fn zero_frames_jumps() {
        let mut r = Ramp::at(0);
        r.set(1000, 0);
        assert_eq!((r.current(), r.next(), r.target()), (1000, 1000, 1000));
    }

    #[test]
    fn frames_from_ms() {
        assert_eq!(ms_to_frames(1000, 48_000), 48_000);
        assert_eq!(ms_to_frames(10, 22_050), 220);
        assert_eq!(ms_to_frames(u32::MAX, u32::MAX), u32::MAX);
    }
}

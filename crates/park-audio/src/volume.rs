//! Volumes (fixed point) and the buses voices are mixed on.

/// A gain between silence and unity, stored as 16.16 fixed point so mixing stays integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Volume(u32);

impl Volume {
    /// The fixed-point value of unity gain.
    pub const UNITY_Q16: u32 = 1 << 16;
    pub const FULL: Self = Self(Self::UNITY_Q16);
    pub const SILENT: Self = Self(0);

    /// From a 16.16 fixed-point gain; values above unity are clamped to it.
    pub const fn from_q16(q16: u32) -> Self {
        Self(if q16 > Self::UNITY_Q16 { Self::UNITY_Q16 } else { q16 })
    }

    /// From a linear gain in 0.0..=1.0 (clamped; NaN is silence).
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=65536 before the cast"
    )]
    pub fn from_linear(gain: f32) -> Self {
        let gain = if gain.is_nan() { 0.0 } else { gain.clamp(0.0, 1.0) };
        Self((gain * 65536.0).round() as u32)
    }

    /// From a percentage, 0 to 100 (clamped).
    pub fn from_percent(percent: u8) -> Self {
        Self(u32::from(percent.min(100)) * Self::UNITY_Q16 / 100)
    }

    pub const fn q16(self) -> u32 {
        self.0
    }

    pub fn linear(self) -> f32 {
        self.0 as f32 / 65536.0
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self::FULL
    }
}

/// A mix bus with its own volume, matching the original's separate "Sound Off" and
/// "Background Sounds Off" switches. The master volume applies on top of both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Bus {
    /// Sound effects and voice lines.
    #[default]
    Effects,
    /// Background music (the music stream always plays here; voices may too).
    Music,
}

impl Bus {
    pub const ALL: [Self; 2] = [Self::Effects, Self::Music];

    pub(crate) fn index(self) -> usize {
        match self {
            Self::Effects => 0,
            Self::Music => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions() {
        assert_eq!(Volume::from_linear(0.5).q16(), 32768);
        assert_eq!(Volume::from_linear(2.0), Volume::FULL);
        assert_eq!(Volume::from_linear(-1.0), Volume::SILENT);
        assert_eq!(Volume::from_linear(f32::NAN), Volume::SILENT);
        assert_eq!(Volume::from_percent(50).q16(), 32768);
        assert_eq!(Volume::from_percent(200), Volume::FULL);
        assert_eq!(Volume::from_q16(1 << 20), Volume::FULL);
        assert!((Volume::from_q16(16384).linear() - 0.25).abs() < 1e-6);
    }
}

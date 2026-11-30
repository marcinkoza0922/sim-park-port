//! Decoded sounds, shared cheaply between the game thread and the mixer.

use std::fmt;
use std::sync::Arc;

use park_formats::dwd::Dwd;

#[derive(Debug, thiserror::Error)]
pub enum SoundError {
    #[error(transparent)]
    Format(#[from] park_formats::Error),
    #[error("{0}-bit samples are not supported")]
    Bits(u8),
    #[error("sample rate 0")]
    ZeroRate,
}

/// Mono 16-bit PCM at its own sample rate. Cloning shares the samples.
///
/// The game's sounds are signed 8-bit; they are widened (×256) when loaded, so the mixer has
/// one sample type. Multi-channel sources (none in the retail data) are averaged to mono.
#[derive(Clone, PartialEq, Eq)]
pub struct Sound {
    samples: Arc<[i16]>,
    rate: u32,
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("frames", &self.samples.len())
            .field("rate", &self.rate)
            .finish_non_exhaustive()
    }
}

impl Sound {
    /// From 16-bit mono samples. A rate of 0 is treated as 1 Hz.
    pub fn from_i16(rate: u32, samples: impl Into<Arc<[i16]>>) -> Self {
        Self { samples: samples.into(), rate: rate.max(1) }
    }

    /// From signed 8-bit mono samples (the game's native format).
    pub fn from_i8(rate: u32, samples: &[i8]) -> Self {
        Self::from_i16(rate, samples.iter().map(|&s| widen(s)).collect::<Vec<_>>())
    }

    /// Decodes a DiamondWare file (`docs/formats/dwd.md`).
    pub fn parse_dwd(file: &[u8]) -> Result<Self, SoundError> {
        Self::from_dwd(&Dwd::parse(file)?)
    }

    pub fn from_dwd(dwd: &Dwd<'_>) -> Result<Self, SoundError> {
        if dwd.sample_rate == 0 {
            return Err(SoundError::ZeroRate);
        }
        let mut samples = Vec::with_capacity(usize::try_from(dwd.frames).unwrap_or(0));
        decode_pcm(dwd.data, dwd.channels, dwd.bits_per_sample, &mut samples)?;
        Ok(Self::from_i16(u32::from(dwd.sample_rate), samples))
    }

    pub fn samples(&self) -> &[i16] {
        &self.samples
    }

    pub fn frames(&self) -> usize {
        self.samples.len()
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Length in seconds.
    pub fn duration(&self) -> f64 {
        self.samples.len() as f64 / f64::from(self.rate)
    }

    /// Whether both handles share the same samples.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.samples, &other.samples)
    }

    /// How many handles share these samples (for tests that check sounds come back).
    pub fn handles(&self) -> usize {
        Arc::strong_count(&self.samples)
    }
}

/// Signed 8-bit to 16-bit.
pub(crate) fn widen(sample: i8) -> i16 {
    i16::from(sample) << 8
}

/// Decodes interleaved signed PCM (8-bit, or 16-bit little-endian) to mono, appending to `out`.
/// A trailing partial frame is ignored.
pub(crate) fn decode_pcm(
    data: &[u8],
    channels: u8,
    bits: u8,
    out: &mut Vec<i16>,
) -> Result<(), SoundError> {
    let channels = usize::from(channels.max(1));
    match bits {
        8 => {
            if channels == 1 {
                out.extend(data.iter().map(|&b| widen(i8::from_le_bytes([b]))));
            } else {
                out.extend(data.chunks_exact(channels).map(|frame| {
                    mix_down(frame.iter().map(|&b| i32::from(widen(i8::from_le_bytes([b])))))
                }));
            }
        }
        16 => out.extend(data.chunks_exact(2 * channels).map(|frame| {
            mix_down(frame.as_chunks::<2>().0.iter().map(|&s| i32::from(i16::from_le_bytes(s))))
        })),
        other => return Err(SoundError::Bits(other)),
    }
    Ok(())
}

/// Averages one frame's channels.
fn mix_down(channels: impl ExactSizeIterator<Item = i32>) -> i16 {
    let n = i32::try_from(channels.len().max(1)).unwrap_or(i32::MAX);
    i16::try_from(channels.sum::<i32>() / n).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widens_signed_bytes() {
        let s = Sound::from_i8(22_050, &[0, 1, -1, 127, -128]);
        assert_eq!(s.samples(), [0, 256, -256, 32512, -32768]);
        assert_eq!((s.frames(), s.rate()), (5, 22_050));
    }

    #[test]
    fn decodes_variants() {
        let mut out = Vec::new();
        decode_pcm(&[0x10, 0x30, 0xF0], 2, 8, &mut out).unwrap(); // partial frame dropped
        decode_pcm(&[0x00, 0x01, 0x00, 0xFF], 1, 16, &mut out).unwrap();
        decode_pcm(&[0x00, 0x10, 0x00, 0x30], 2, 16, &mut out).unwrap();
        assert_eq!(out, [0x2000, 0x0100, -256, 0x2000]);
        assert!(matches!(decode_pcm(&[0], 1, 4, &mut out), Err(SoundError::Bits(4))));
    }

    #[test]
    fn handles_count_shares() {
        let a = Sound::from_i16(1, vec![1, 2]);
        let b = a.clone();
        assert!(a.ptr_eq(&b));
        assert_eq!(a.handles(), 2);
        assert_eq!(format!("{a:?}"), "Sound { frames: 2, rate: 1, .. }");
    }
}

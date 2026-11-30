//! DiamondWare digitized audio. Spec: `docs/formats/dwd.md`.

use crate::reader::{Reader, to_usize};
use crate::{Error, Result};

const WHAT: &str = "DWD";

pub const SIGNATURE: &[u8; 24] = b"DiamondWare Digitized\n\0\x1a";

/// A parsed sound, borrowing its sample data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dwd<'a> {
    pub version: (u8, u8),
    pub sample_rate: u16,
    pub channels: u8,
    pub bits_per_sample: u8,
    /// Peak absolute sample value, as stored.
    pub peak: u16,
    pub frames: u32,
    /// Raw interleaved PCM, signed.
    pub data: &'a [u8],
}

impl<'a> Dwd<'a> {
    pub fn parse(file: &'a [u8]) -> Result<Self> {
        let mut r = Reader::new(file, WHAT);
        if r.bytes(SIGNATURE.len())? != SIGNATURE {
            return Err(r.error("missing signature"));
        }
        let version = (r.u8()?, r.u8()?);
        let _id = r.u32()?;
        let _reserved = r.u8()?;
        let compression = r.u8()?;
        if compression != 0 {
            return Err(r.error(format!("compression {compression} is not supported")));
        }
        let sample_rate = r.u16()?;
        let channels = r.u8()?;
        let bits_per_sample = r.u8()?;
        if channels == 0 || !matches!(bits_per_sample, 8 | 16) {
            return Err(r.error(format!("{channels} channels of {bits_per_sample}-bit samples")));
        }
        let peak = r.u16()?;
        let len = to_usize(r.u32()?);
        let frames = r.u32()?;
        let offset = to_usize(r.u32()?);
        let frame_size = usize::from(channels) * usize::from(bits_per_sample / 8);
        if to_usize(frames).checked_mul(frame_size) != Some(len) {
            return Err(r.error(format!("{len} data bytes for {frames} frames of {frame_size}")));
        }
        let data = offset
            .checked_add(len)
            .and_then(|end| file.get(offset..end))
            .filter(|_| offset >= r.pos())
            .ok_or_else(|| {
                Error::invalid(WHAT, format!("data at {offset} (+{len}) lies outside the file"))
            })?;
        Ok(Self { version, sample_rate, channels, bits_per_sample, peak, frames, data })
    }

    /// Length in seconds.
    pub fn duration(&self) -> f64 {
        f64::from(self.frames) / f64::from(self.sample_rate.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn dwd(rate: u16, samples: &[i8]) -> Vec<u8> {
        let mut out = SIGNATURE.to_vec();
        out.extend_from_slice(&[1, 0]);
        out.extend_from_slice(&0x1234u32.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&[1, 8]);
        out.extend_from_slice(&0x80u16.to_le_bytes());
        let n = u32::try_from(samples.len()).unwrap();
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&56u32.to_le_bytes());
        out.resize(56, 0);
        out.extend(samples.iter().map(|&s| s.to_le_bytes()[0]));
        out
    }

    #[test]
    fn parses_header_and_data() {
        let file = dwd(22050, &[0, -1, 1, -128]);
        let d = Dwd::parse(&file).unwrap();
        assert_eq!(
            (d.version, d.sample_rate, d.channels, d.bits_per_sample),
            ((1, 0), 22050, 1, 8)
        );
        assert_eq!((d.peak, d.frames), (0x80, 4));
        assert_eq!(d.data, [0, 0xFF, 1, 0x80]);
    }

    #[test]
    fn rejects_bad_files() {
        let good = dwd(22050, &[0; 8]);
        let mut bad_sig = good.clone();
        bad_sig[0] = b'X';
        let mut compressed = good.clone();
        compressed[31] = 1;
        let mut long = good.clone();
        long[38] = 9; // length disagrees with frames
        let mut outside = good.clone();
        outside[44..48].copy_from_slice(&u32::MAX.to_le_bytes());
        for file in [bad_sig, compressed, long, outside, good[..60].to_vec()] {
            Dwd::parse(&file).unwrap_err();
        }
    }
}

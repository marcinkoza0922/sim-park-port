//! Writing 16-bit PCM WAV files, for checking output without speakers.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

/// Writes interleaved 16-bit samples as a canonical 44-byte-header WAV file.
pub fn write(mut out: impl Write, rate: u32, channels: u16, samples: &[i16]) -> io::Result<()> {
    let too_long = || io::Error::new(io::ErrorKind::InvalidInput, "too long for a WAV file");
    let data_len = u32::try_from(samples.len()).ok().and_then(|n| n.checked_mul(2));
    let data_len = data_len.filter(|&n| n <= u32::MAX - 36).ok_or_else(too_long)?;
    let block_align = channels.max(1) * 2;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + data_len).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?; // PCM
    out.write_all(&channels.max(1).to_le_bytes())?;
    out.write_all(&rate.to_le_bytes())?;
    out.write_all(&(rate * u32::from(block_align)).to_le_bytes())?;
    out.write_all(&block_align.to_le_bytes())?;
    out.write_all(&16u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&data_len.to_le_bytes())?;
    for sample in samples {
        out.write_all(&sample.to_le_bytes())?;
    }
    out.flush()
}

/// [`write`] to a new file at `path`.
pub fn save(path: &Path, rate: u32, channels: u16, samples: &[i16]) -> io::Result<()> {
    write(BufWriter::new(File::create(path)?), rate, channels, samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_data() {
        let mut out = Vec::new();
        write(&mut out, 22_050, 2, &[1, -2, 3, -4]).unwrap();
        assert_eq!(out.len(), 44 + 8);
        assert_eq!(&out[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(out[4..8].try_into().unwrap()), 44);
        assert_eq!(u16::from_le_bytes(out[22..24].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(out[24..28].try_into().unwrap()), 22_050);
        assert_eq!(u32::from_le_bytes(out[28..32].try_into().unwrap()), 88_200);
        assert_eq!(&out[36..40], b"data");
        assert_eq!(&out[44..], [1, 0, 0xFE, 0xFF, 3, 0, 0xFC, 0xFF]);
    }
}

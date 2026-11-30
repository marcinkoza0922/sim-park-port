//! Music sources: tracks read a piece at a time, so a long file is never decoded whole.

use std::fmt;
use std::io::{self, Read, Seek, SeekFrom};

use park_formats::dwd::SIGNATURE;

use crate::sound::decode_pcm;

/// A track the game thread streams to the mixer (see [`crate::Audio::play_music`]).
pub trait MusicSource: Send {
    /// Sample rate in Hz.
    fn rate(&self) -> u32;

    /// Writes the next mono samples into `out` and returns how many; 0 means the track has
    /// ended. A looping source never returns 0.
    fn read(&mut self, out: &mut [i16]) -> io::Result<usize>;
}

/// Size of the fixed part of a DWD header. Observed layout (the parser in `park_formats::dwd`
/// agrees; the offset table in `docs/formats/dwd.md` lists frames and data offset 2 bytes
/// early): peak at 36, data length at 38, frames at 42, data offset at 46.
const HEADER_LEN: usize = 50;
const HEADER_LEN_U64: u64 = 50;

/// A DiamondWare file (`BACKGND.DWD`) read from any seekable source, looping by default.
///
/// Reads only the header up front, then the sample data in pieces as the mixer needs it.
/// The header checks match `park_formats::dwd::Dwd::parse`, which needs the whole file.
pub struct DwdStream<R> {
    reader: R,
    rate: u32,
    channels: u8,
    bits: u8,
    data_start: u64,
    data_len: u64,
    /// Bytes of sample data read in the current pass.
    pos: u64,
    looping: bool,
    bytes: Vec<u8>,
    decoded: Vec<i16>,
}

impl<R> fmt::Debug for DwdStream<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DwdStream")
            .field("rate", &self.rate)
            .field("channels", &self.channels)
            .field("bits", &self.bits)
            .field("data_len", &self.data_len)
            .field("pos", &self.pos)
            .field("looping", &self.looping)
            .finish_non_exhaustive()
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("DWD: {}", message.into()))
}

impl<R: Read + Seek> DwdStream<R> {
    /// Reads and checks the header and positions the reader at the sample data.
    pub fn new(mut reader: R) -> io::Result<Self> {
        let mut header = [0; HEADER_LEN];
        reader.read_exact(&mut header)?;
        let (signature, fields) = header.split_at(SIGNATURE.len());
        if signature != SIGNATURE {
            return Err(invalid("missing signature"));
        }
        let le16 = |at: usize| {
            fields.get(at..at + 2).and_then(|b| b.try_into().ok()).map_or(0, u16::from_le_bytes)
        };
        let le32 = |at: usize| {
            fields.get(at..at + 4).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes)
        };
        let byte = |at: usize| fields.get(at).copied().unwrap_or(0);
        // Offsets below are relative to the end of the signature (file offset 24).
        let compression = byte(7);
        if compression != 0 {
            return Err(invalid(format!("compression {compression} is not supported")));
        }
        let (rate, channels, bits) = (le16(8), byte(10), byte(11));
        if rate == 0 || channels == 0 || !matches!(bits, 8 | 16) {
            return Err(invalid(format!("{rate} Hz, {channels} channels of {bits}-bit samples")));
        }
        let (len, frames, offset) = (u64::from(le32(14)), u64::from(le32(18)), u64::from(le32(22)));
        let frame_size = u64::from(channels) * u64::from(bits / 8);
        if frames * frame_size != len {
            return Err(invalid(format!("{len} data bytes for {frames} frames of {frame_size}")));
        }
        let file_len = reader.seek(SeekFrom::End(0))?;
        if offset < HEADER_LEN_U64 || offset + len > file_len {
            return Err(invalid(format!("data at {offset} (+{len}) lies outside the file")));
        }
        reader.seek(SeekFrom::Start(offset))?;
        Ok(Self {
            reader,
            rate: u32::from(rate),
            channels,
            bits,
            data_start: offset,
            data_len: len,
            pos: 0,
            looping: true,
            bytes: Vec::new(),
            decoded: Vec::new(),
        })
    }

    /// Whether to start over at the end (the default) or end the track.
    #[must_use]
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Length of one pass in frames.
    pub fn frames(&self) -> u64 {
        self.data_len / (u64::from(self.channels) * u64::from(self.bits / 8))
    }

    fn frame_size(&self) -> usize {
        usize::from(self.channels) * usize::from(self.bits / 8)
    }
}

impl<R: Read + Seek + Send> MusicSource for DwdStream<R> {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn read(&mut self, out: &mut [i16]) -> io::Result<usize> {
        if self.pos >= self.data_len {
            if !self.looping || self.data_len == 0 {
                return Ok(0);
            }
            self.reader.seek(SeekFrom::Start(self.data_start))?;
            self.pos = 0;
        }
        let remaining = usize::try_from(self.data_len - self.pos).unwrap_or(usize::MAX);
        let want = out.len().saturating_mul(self.frame_size()).min(remaining);
        self.bytes.resize(want, 0);
        self.reader.read_exact(&mut self.bytes)?;
        self.pos += u64::try_from(want).unwrap_or(u64::MAX);
        self.decoded.clear();
        decode_pcm(&self.bytes, self.channels, self.bits, &mut self.decoded)
            .map_err(|e| invalid(e.to_string()))?;
        let n = self.decoded.len().min(out.len());
        for (o, &s) in out.iter_mut().zip(&self.decoded) {
            *o = s;
        }
        Ok(n)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use super::*;

    /// A synthetic mono 8-bit DWD file, as observed in the retail data.
    pub(crate) fn dwd_file(rate: u16, samples: &[i8]) -> Vec<u8> {
        let mut out = SIGNATURE.to_vec();
        out.extend_from_slice(&[1, 0]);
        out.extend_from_slice(&7u32.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&[1, 8, 0x80, 0]);
        let n = u32::try_from(samples.len()).unwrap();
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&56u32.to_le_bytes());
        out.resize(56, 0);
        out.extend(samples.iter().map(|&s| s.to_le_bytes()[0]));
        out
    }

    fn read_all(stream: &mut impl MusicSource, chunk: usize, limit: usize) -> Vec<i16> {
        let mut all = Vec::new();
        let mut buf = vec![0; chunk];
        while all.len() < limit {
            let n = stream.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            all.extend_from_slice(&buf[..n]);
        }
        all
    }

    #[test]
    fn streams_and_loops() {
        let file = dwd_file(22_050, &[1, 2, 3, -1, -2]);
        let mut stream = DwdStream::new(Cursor::new(file.clone())).unwrap();
        assert_eq!((stream.rate(), stream.frames()), (22_050, 5));
        let all = read_all(&mut stream, 3, 12);
        let pass = [256, 512, 768, -256, -512];
        assert_eq!(all[..5], pass);
        assert_eq!(all[5..10], pass);

        let mut once = DwdStream::new(Cursor::new(file)).unwrap().looping(false);
        assert_eq!(read_all(&mut once, 2, 100), pass);
        assert_eq!(once.read(&mut [0; 4]).unwrap(), 0);
    }

    #[test]
    fn matches_the_whole_file_parser() {
        let samples: Vec<i8> =
            (0..1000).map(|i| i8::try_from((i * 37) % 256 - 128).unwrap()).collect();
        let file = dwd_file(22_050, &samples);
        let whole = crate::Sound::parse_dwd(&file).unwrap();
        let mut stream = DwdStream::new(Cursor::new(file)).unwrap().looping(false);
        assert_eq!(read_all(&mut stream, 77, 10_000), whole.samples());
    }

    #[test]
    fn rejects_bad_headers() {
        let good = dwd_file(22_050, &[0; 8]);
        let mut bad_sig = good.clone();
        bad_sig[0] = b'X';
        let mut compressed = good.clone();
        compressed[31] = 1;
        let mut long = good.clone();
        long[38] = 9;
        let mut outside = good.clone();
        outside[46..50].copy_from_slice(&1000u32.to_le_bytes());
        let mut zero_rate = good.clone();
        zero_rate[32..34].fill(0);
        for file in [bad_sig, compressed, long, outside, zero_rate, good[..40].to_vec()] {
            DwdStream::new(Cursor::new(file)).unwrap_err();
        }
    }
}

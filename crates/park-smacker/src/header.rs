// SPDX-License-Identifier: LGPL-2.1-or-later
// Port of smacker_read_header in FFmpeg's libavformat/smacker.c. See PROVENANCE.md.

//! The 104-byte file header and the frame table that follows it.

use std::time::Duration;

use crate::Error;

pub(crate) const HEADER_LEN: usize = 104;
/// Largest picture accepted, in pixels: far above any Smacker file, low enough that hostile
/// headers can't make us allocate gigabytes.
const MAX_PIXELS: u64 = 1 << 24;
const MAX_FRAMES: u32 = 0xFF_FFFF;

/// Format revision, from the signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// `SMK2`.
    Smk2,
    /// `SMK4`: adds two pixel-doubling modes to full blocks.
    Smk4,
}

/// An audio track declared in the header. Its data is carried per frame, undecoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioTrack {
    /// Sample rate in Hz.
    pub rate: u32,
    /// Raw flag byte: `0x80` Huffman-packed, `0x20` 16-bit, `0x10` stereo, `0x08` Bink RDFT,
    /// `0x04` Bink DCT.
    pub flags: u8,
}

impl AudioTrack {
    pub const PACKED: u8 = 0x80;
    pub const BITS16: u8 = 0x20;
    pub const STEREO: u8 = 0x10;
    pub const BINK_RDFT: u8 = 0x08;
    pub const BINK_DCT: u8 = 0x04;

    /// Bytes at the start of each chunk that give its decoded size. `FFmpeg` requires them for
    /// every codec except uncompressed 16-bit PCM.
    pub(crate) fn duration_size(self) -> u32 {
        let pcm = self.flags & (Self::PACKED | Self::BINK_RDFT | Self::BINK_DCT) == 0;
        if pcm && self.flags & Self::BITS16 != 0 { 0 } else { 4 }
    }
}

/// What the file header says about the video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub version: Version,
    pub width: u32,
    pub height: u32,
    /// Frames to decode, including the ring frame when there is one.
    pub frame_count: u32,
    /// The raw frame-rate field: positive is milliseconds per frame, negative is units of
    /// 10 µs, 0 means 10 frames per second.
    pub frame_rate_field: i32,
    /// Raw flags: bit 0 ring frame, bit 1 Y-interlaced, bit 2 Y-doubled.
    pub flags: u32,
    /// Audio tracks 0–6; `None` where the header declares no track.
    pub audio: [Option<AudioTrack>; 7],
}

impl Header {
    pub const RING_FRAME: u32 = 1;
    pub const Y_INTERLACED: u32 = 2;
    pub const Y_DOUBLED: u32 = 4;

    /// The last frame repeats the first, so the video can loop seamlessly (see
    /// [`Smacker::loop_back`](crate::Smacker::loop_back)).
    pub fn has_ring_frame(&self) -> bool {
        self.flags & Self::RING_FRAME != 0
    }

    /// The picture is meant to be shown at twice its stored height.
    pub fn is_y_scaled(&self) -> bool {
        self.flags & (Self::Y_INTERLACED | Self::Y_DOUBLED) != 0
    }

    /// Time each frame is shown, in units of 10 µs.
    pub fn frame_duration_10us(&self) -> u64 {
        match self.frame_rate_field {
            0 => 10_000,
            ms if ms > 0 => u64::from(ms.unsigned_abs()) * 100,
            units => u64::from(units.unsigned_abs()),
        }
    }

    pub fn frame_duration(&self) -> Duration {
        Duration::from_micros(self.frame_duration_10us() * 10)
    }

    /// Frames per second.
    pub fn fps(&self) -> f64 {
        100_000.0 / self.frame_duration_10us() as f64
    }
}

/// One frame-table entry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameEntry {
    /// Raw size field: the low two bits are flags (bit 0 = keyframe).
    pub(crate) size: u32,
    /// Bit 0: palette chunk present; bits 1–7: audio chunk for tracks 0–6 present.
    pub(crate) flags: u8,
}

/// The parsed header, frame table, tree sizes and tree bytes, plus where frame data starts.
#[derive(Debug)]
pub(crate) struct Layout<'a> {
    pub(crate) header: Header,
    pub(crate) frames: Vec<FrameEntry>,
    pub(crate) tree_sizes: [u32; 4],
    pub(crate) trees: &'a [u8],
    pub(crate) data_start: usize,
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    data.get(offset..).and_then(<[u8]>::first_chunk).map_or(0, |bytes| u32::from_le_bytes(*bytes))
}

fn invalid(reason: impl Into<String>) -> Error {
    Error::Header(reason.into())
}

impl<'a> Layout<'a> {
    pub(crate) fn parse(data: &'a [u8]) -> Result<Self, Error> {
        let version = match data.first_chunk::<4>() {
            Some(b"SMK2") => Version::Smk2,
            Some(b"SMK4") => Version::Smk4,
            _ => return Err(Error::NotSmacker),
        };
        if data.len() < HEADER_LEN {
            return Err(invalid(format!("{} bytes, shorter than the header", data.len())));
        }
        let field = |index: usize| u32_at(data, index * 4);
        let (width, height) = (field(1), field(2));
        let frame_rate_field = i32::from_le_bytes(field(4).to_le_bytes());
        if frame_rate_field > i32::MAX / 100 || frame_rate_field == i32::MIN {
            return Err(invalid(format!("frame rate field {frame_rate_field}")));
        }
        let flags = field(5);
        let mut frame_count = field(3);
        if flags & Header::RING_FRAME != 0 {
            frame_count = frame_count.saturating_add(1);
        }
        if frame_count > MAX_FRAMES {
            return Err(invalid(format!("{frame_count} frames")));
        }
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
            return Err(invalid(format!("picture size {width} x {height}")));
        }
        let tree_bytes = field(13);
        if tree_bytes >= u32::MAX / 4 {
            return Err(invalid(format!("tree size {tree_bytes}")));
        }
        let tree_sizes = [field(14), field(15), field(16), field(17)];
        let audio = std::array::from_fn(|track| {
            let word = field(18 + track);
            let rate = word & 0xFF_FFFF;
            let [.., flags] = word.to_le_bytes();
            (rate != 0).then_some(AudioTrack { rate, flags })
        });

        let count = usize::try_from(frame_count).unwrap_or(usize::MAX);
        let tree_len = usize::try_from(tree_bytes).unwrap_or(usize::MAX);
        let flags_start = HEADER_LEN + count * 4;
        let trees_start = flags_start + count;
        let data_start = trees_start.saturating_add(tree_len);
        if data_start > data.len() {
            return Err(invalid(format!(
                "frame table and trees end at {data_start}, past the end of the file ({} bytes)",
                data.len()
            )));
        }
        let frames = (0..count)
            .map(|i| FrameEntry {
                size: u32_at(data, HEADER_LEN + i * 4),
                flags: data.get(flags_start + i).copied().unwrap_or(0),
            })
            .collect();
        let trees = data.get(trees_start..data_start).unwrap_or_default();
        let header = Header { version, width, height, frame_count, frame_rate_field, flags, audio };
        Ok(Self { header, frames, tree_sizes, trees, data_start })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(rate: i32, flags: u32) -> Header {
        Header {
            version: Version::Smk2,
            width: 4,
            height: 4,
            frame_count: 1,
            frame_rate_field: rate,
            flags,
            audio: [None; 7],
        }
    }

    #[test]
    fn frame_rate_conventions() {
        assert_eq!(header(-10_000, 0).fps(), 10.0);
        assert_eq!(header(-12_500, 0).frame_duration(), Duration::from_millis(125));
        assert_eq!(header(50, 0).frame_duration(), Duration::from_millis(50));
        assert_eq!(header(0, 0).fps(), 10.0);
    }

    #[test]
    fn audio_duration_prefix() {
        let track = |flags| AudioTrack { rate: 22_050, flags };
        assert_eq!(track(AudioTrack::PACKED | AudioTrack::BITS16).duration_size(), 4);
        assert_eq!(track(0).duration_size(), 4);
        assert_eq!(track(AudioTrack::BITS16).duration_size(), 0);
    }

    #[test]
    fn rejects_bad_headers() {
        assert!(matches!(Layout::parse(b"RIFF"), Err(Error::NotSmacker)));
        Layout::parse(b"SMK2").unwrap_err();
        let mut file = vec![0; HEADER_LEN];
        file[..4].copy_from_slice(b"SMK2");
        file[4] = 4;
        file[8] = 4;
        file[12] = 0xFF; // 255 frames: table doesn't fit
        Layout::parse(&file).unwrap_err();
    }
}

// SPDX-License-Identifier: LGPL-2.1-or-later
// Port of FFmpeg's Smacker demuxer (libavformat/smacker.c) and video decoder
// (libavcodec/smacker.c), FFmpeg 8.1.3. See PROVENANCE.md.

//! Smacker video (`SMK2`, `SMK4`): a Rust port of `FFmpeg`'s demuxer and video decoder.
//!
//! Decoding is frame-exact with `FFmpeg` 8.1.3, including on corrupt streams where `FFmpeg`'s
//! behaviour is defined. Audio chunks are parsed and handed out undecoded.
//!
//! ```no_run
//! # fn main() -> Result<(), park_smacker::Error> {
//! let bytes = std::fs::read("RIZHEAD.SMK").unwrap();
//! let mut video = park_smacker::Smacker::new(bytes)?;
//! while let Some(frame) = video.next_frame()? {
//!     let _rgb = frame.palette[usize::from(frame.pixels[0])];
//! }
//! # Ok(())
//! # }
//! ```

mod bits;
mod header;
mod palette;
mod trees;
mod video;

use std::ops::Range;

pub use header::{AudioTrack, Header, Version};

use header::{FrameEntry, Layout};
use palette::{ByteCursor, Colors};
use trees::Trees;
use video::Picture;

/// A file that can't be opened, or a frame that can't be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("not a Smacker file")]
    NotSmacker,
    #[error("Smacker header: {0}")]
    Header(String),
    #[error("Smacker Huffman trees: {0}")]
    Trees(&'static str),
    /// One frame is unreadable; the next call to [`Smacker::next_frame`] continues with the
    /// following frame, on top of whatever this one left in the picture (as `FFmpeg` does).
    #[error("Smacker frame {index}: {reason}")]
    Frame { index: u32, reason: &'static str },
}

/// One decoded frame, borrowed from the decoder.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    /// Position in the file, from 0.
    pub index: u32,
    pub width: u32,
    pub height: u32,
    /// `width × height` palette indices, row-major, top row first.
    pub pixels: &'a [u8],
    pub palette: &'a [[u8; 3]; 256],
    /// This frame carried a palette update (always true for frame 0 of a normal file).
    pub palette_changed: bool,
    /// The frame doesn't depend on earlier ones (frame 0, or flagged in the frame table).
    pub keyframe: bool,
    /// Undecoded audio chunk per track (after its 4-byte length); empty when absent.
    pub audio: [&'a [u8]; 7],
}

/// A Smacker video over its file bytes (`Vec<u8>`, `&[u8]`, …).
#[derive(Debug, Clone)]
pub struct Smacker<D> {
    data: D,
    header: Header,
    frames: Vec<FrameEntry>,
    data_start: usize,
    trees: Trees,
    // Playback state.
    next: usize,
    pos: usize,
    palette: Colors,
    new_palette: bool,
    picture: Picture,
    audio: [Range<usize>; 7],
    finished: bool,
}

const NO_AUDIO: [Range<usize>; 7] = [0..0, 0..0, 0..0, 0..0, 0..0, 0..0, 0..0];

impl<D: AsRef<[u8]>> Smacker<D> {
    /// Parses the header, frame table and Huffman trees. Frames are decoded on demand.
    pub fn new(data: D) -> Result<Self, Error> {
        let layout = Layout::parse(data.as_ref())?;
        let trees = Trees::read(layout.trees, layout.tree_sizes).map_err(Error::Trees)?;
        let header = layout.header;
        let picture = Picture::new(to_usize(header.width), to_usize(header.height));
        let (frames, data_start) = (layout.frames, layout.data_start);
        Ok(Self {
            data,
            header,
            frames,
            data_start,
            trees,
            next: 0,
            pos: data_start,
            palette: [[0; 3]; 256],
            new_palette: false,
            picture,
            audio: NO_AUDIO,
            finished: false,
        })
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Index of the frame the next call to [`next_frame`](Self::next_frame) decodes.
    pub fn next_index(&self) -> u32 {
        u32::try_from(self.next).unwrap_or(u32::MAX)
    }

    /// The current picture: the last decoded frame, or all zeros before the first.
    pub fn pixels(&self) -> &[u8] {
        &self.picture.pixels
    }

    /// The current palette.
    pub fn palette(&self) -> &[[u8; 3]; 256] {
        &self.palette
    }

    /// Decodes the next frame; `Ok(None)` after the last one.
    pub fn next_frame(&mut self) -> Result<Option<Frame<'_>>, Error> {
        let Some(&entry) = self.frames.get(self.next).filter(|_| !self.finished) else {
            return Ok(None);
        };
        let index = self.next_index();
        self.next += 1;
        let keyframe = entry.size & 1 != 0 || index == 0;
        let palette_changed =
            self.read_frame(entry).map_err(|reason| Error::Frame { index, reason })?;
        let data = self.data.as_ref();
        let audio = self.audio.clone().map(|range| data.get(range).unwrap_or_default());
        Ok(Some(Frame {
            index,
            width: self.header.width,
            height: self.header.height,
            pixels: &self.picture.pixels,
            palette: &self.palette,
            palette_changed,
            keyframe,
            audio,
        }))
    }

    /// Demuxes and decodes one frame; returns whether it updated the palette.
    fn read_frame(&mut self, entry: FrameEntry) -> Result<bool, &'static str> {
        let start = self.pos;
        let frame_size = to_usize(entry.size & !3);
        let after = start.saturating_add(frame_size);
        let video = match self.demux(entry, start, frame_size) {
            Ok(video) => video,
            Err(reason) => {
                self.pos = after;
                return Err(reason);
            }
        };
        let palette_changed = self.new_palette;
        self.new_palette = false;
        let smk4 = self.header.version == Version::Smk4;
        let data = self.data.as_ref().get(video).unwrap_or_default();
        video::decode(&mut self.trees, smk4, data, &mut self.picture)?;
        Ok(palette_changed)
    }

    /// Reads the palette and audio chunks and locates the video data, advancing `pos` past it.
    fn demux(
        &mut self,
        entry: FrameEntry,
        start: usize,
        mut frame_size: usize,
    ) -> Result<Range<usize>, &'static str> {
        let data = self.data.as_ref();
        let mut src = ByteCursor { data, pos: start };
        self.audio = NO_AUDIO;
        if entry.flags & 1 != 0 {
            let size = usize::from(src.u8()) * 4;
            if size > frame_size {
                return Err("palette chunk larger than the frame");
            }
            frame_size -= size;
            palette::update(&mut self.palette, &mut src)?;
            src.pos = start + size;
            self.new_palette = true;
        }
        let tracks = self.header.audio.iter().zip(&mut self.audio).enumerate();
        for (track, (info, range)) in tracks {
            if entry.flags >> 1 & 1 << track == 0 {
                continue;
            }
            let size = src.u32();
            let prefix = info.map_or(0, AudioTrack::duration_size);
            if size.cast_signed() < 4 + prefix.cast_signed() || to_usize(size) > frame_size {
                return Err("invalid audio chunk size");
            }
            frame_size -= to_usize(size);
            let end = src.pos.saturating_add(to_usize(size) - 4);
            *range = src.pos..end;
            src.pos = end;
        }
        if frame_size >= to_usize(i32::MAX.unsigned_abs() / 2) {
            return Err("frame too large");
        }
        let video = src.pos..src.pos + frame_size;
        if video.end > data.len() {
            self.finished = true;
            return Err("frame data runs past the end of the file");
        }
        self.pos = video.end;
        Ok(video)
    }

    /// Goes back to the start: frame 0, black palette, blank picture.
    pub fn rewind(&mut self) {
        self.next = 0;
        self.pos = self.data_start;
        self.palette = [[0; 3]; 256];
        self.new_palette = false;
        self.picture.pixels.fill(0);
        self.audio = NO_AUDIO;
        self.finished = false;
    }

    /// Continues a loop after the last frame. With a ring frame (a final copy of frame 0) the
    /// picture and palette already match frame 0, so decoding resumes at frame 1 without a
    /// visible restart; otherwise this is [`rewind`](Self::rewind).
    pub fn loop_back(&mut self) {
        match self.frames.first() {
            Some(first) if self.header.has_ring_frame() && self.next >= self.frames.len() => {
                self.next = 1;
                self.pos = self.data_start.saturating_add(to_usize(first.size & !3));
                self.finished = false;
            }
            _ => self.rewind(),
        }
    }
}

/// Converts a file-format `u32` to `usize` (lossless on the 64-bit targets we support).
fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

//! Small hand-built Smacker streams. Each tree has a single leaf, so every code of a table is a
//! constant that reads no bits; that keeps the streams writable by hand while exercising the
//! block types, palette chunks, audio chunks and playback controls.

#![expect(clippy::unwrap_used, reason = "test code: failing loudly is the point")]

use park_smacker::{Error, Smacker};

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    len: usize,
}

impl BitWriter {
    fn bit(&mut self, bit: bool) {
        if self.len.is_multiple_of(8) {
            self.bytes.push(0);
        }
        if bit {
            *self.bytes.last_mut().unwrap() |= 1 << (self.len % 8);
        }
        self.len += 1;
    }

    fn bits(&mut self, value: u32, n: u32) {
        for i in 0..n {
            self.bit(value >> i & 1 != 0);
        }
    }

    /// A code table whose every code is `value`.
    fn constant_table(&mut self, value: Option<u16>) {
        let Some(value) = value else {
            self.bit(false);
            return;
        };
        self.bit(true);
        for byte in value.to_le_bytes() {
            // Byte tree present, one leaf, terminator.
            self.bit(true);
            self.bit(false);
            self.bits(u32::from(byte), 8);
            self.bit(false);
        }
        for escape in [1, 2, 4] {
            self.bits(u32::from(value ^ escape), 16);
        }
        self.bit(false); // the code tree: one leaf
        self.bit(false); // terminator
    }
}

/// Tables: `[mmap, mclr, full, type]`.
struct Video {
    signature: &'static [u8; 4],
    width: u32,
    height: u32,
    flags: u32,
    audio_rate: u32,
    tables: [Option<u16>; 4],
    /// (frame-table flags, keyframe, frame bytes)
    frames: Vec<(u8, bool, Vec<u8>)>,
}

impl Video {
    fn new(tables: [Option<u16>; 4]) -> Self {
        Self {
            signature: b"SMK2",
            width: 8,
            height: 4,
            flags: 0,
            audio_rate: 0,
            tables,
            frames: Vec::new(),
        }
    }

    fn frame(mut self, flags: u8, keyframe: bool, mut bytes: Vec<u8>) -> Self {
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        self.frames.push((flags, keyframe, bytes));
        self
    }

    fn build(&self) -> Vec<u8> {
        let mut trees = BitWriter::default();
        for table in self.tables {
            trees.constant_table(table);
        }
        let stored_frames = self.frames.len() - usize::from(self.flags & 1 != 0);
        let mut out = Vec::new();
        out.extend_from_slice(self.signature);
        for value in [self.width, self.height, u32::try_from(stored_frames).unwrap()] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&(-10_000i32).to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&[0; 28]);
        out.extend_from_slice(&u32::try_from(trees.bytes.len()).unwrap().to_le_bytes());
        for _ in 0..4 {
            out.extend_from_slice(&64u32.to_le_bytes());
        }
        out.extend_from_slice(&self.audio_rate.to_le_bytes());
        out.extend_from_slice(&[0; 24 + 4]);
        for (_, keyframe, bytes) in &self.frames {
            let size = u32::try_from(bytes.len()).unwrap() | u32::from(*keyframe);
            out.extend_from_slice(&size.to_le_bytes());
        }
        out.extend(self.frames.iter().map(|f| f.0));
        out.extend_from_slice(&trees.bytes);
        for (_, _, bytes) in &self.frames {
            out.extend_from_slice(bytes);
        }
        out
    }
}

const FILL: u16 = 3;
const MONO: u16 = 0;
const FULL: u16 = 1;
const SKIP: u16 = 2;

/// A block-type code: kind, run-length index (0 = 1 block) and, for fills, the colour.
fn block(kind: u16, run_index: u16, color: u8) -> u16 {
    kind | run_index << 2 | u16::from(color) << 8
}

/// A palette chunk setting entry 0 to (63, 0, 32) in 6-bit units and keeping the rest.
fn palette_chunk() -> Vec<u8> {
    vec![2, 0x3F, 0x00, 0x20, 0xFF, 0xFE, 0, 0]
}

#[test]
fn fill_blocks_and_palette() {
    let mut frame = palette_chunk();
    frame.push(0); // video data must not be empty
    let file =
        Video::new([None, None, None, Some(block(FILL, 1, 7))]).frame(1, true, frame).build();
    let mut video = Smacker::new(file).unwrap();
    assert_eq!(video.header().frame_count, 1);
    assert_eq!(video.header().fps(), 10.0);
    let frame = video.next_frame().unwrap().unwrap();
    assert!(frame.palette_changed && frame.keyframe);
    assert_eq!(frame.pixels, [7; 32]);
    assert_eq!(frame.palette[0], [0xFF, 0x00, 0x82]);
    assert_eq!(frame.palette[1], [0, 0, 0]);
    assert!(video.next_frame().unwrap().is_none());
}

#[test]
fn mono_blocks_use_the_bitmap() {
    // Two blocks; colours hi 9 / lo 5; bitmap 0x8421 = a diagonal.
    let tables = [Some(0x8421), Some(0x0905), None, Some(block(MONO, 1, 0))];
    let file = Video::new(tables).frame(0, true, vec![0]).build();
    let mut video = Smacker::new(file).unwrap();
    let frame = video.next_frame().unwrap().unwrap();
    assert!(!frame.palette_changed);
    for (y, row) in frame.pixels.chunks(8).enumerate() {
        for (x, &px) in row.iter().enumerate() {
            assert_eq!(px, if x % 4 == y { 9 } else { 5 }, "({x}, {y})");
        }
    }
}

#[test]
fn full_blocks_in_smk2_and_smk4_modes() {
    let tables = [None, None, Some(0x0302), Some(block(FULL, 1, 0))];
    let plain = Video::new(tables).frame(0, true, vec![0]).build();
    let mut video = Smacker::new(plain).unwrap();
    assert_eq!(video.next_frame().unwrap().unwrap().pixels[..8], [2, 3, 2, 3, 2, 3, 2, 3]);

    // SMK4: the first bit picks the doubled mode for the run.
    let mut doubled = Video::new(tables).frame(0, true, vec![0b01]);
    doubled.signature = b"SMK4";
    let mut video = Smacker::new(doubled.build()).unwrap();
    assert_eq!(video.next_frame().unwrap().unwrap().pixels[..8], [2, 2, 3, 3, 2, 2, 3, 3]);
}

#[test]
fn skip_blocks_keep_the_previous_picture_and_rewind_clears_it() {
    let tables = [None, None, None, Some(block(FILL, 1, 4))];
    let file = Video::new(tables).frame(0, true, vec![0]).frame(0, false, vec![0]).build();
    let mut video = Smacker::new(file).unwrap();
    video.next_frame().unwrap().unwrap();
    let second = video.next_frame().unwrap().unwrap();
    assert!(!second.keyframe);
    assert_eq!(second.pixels, [4; 32]);
    video.rewind();
    assert_eq!(video.next_index(), 0);
    assert_eq!(video.pixels(), [0; 32]);

    let skip = [None, None, None, Some(block(SKIP, 1, 0))];
    let mut video = Smacker::new(Video::new(skip).frame(0, true, vec![0]).build()).unwrap();
    assert_eq!(video.next_frame().unwrap().unwrap().pixels, [0; 32]);
}

#[test]
fn audio_chunks_are_handed_out_undecoded() {
    let mut chunk = 12u32.to_le_bytes().to_vec(); // length, duration word, 4 data bytes
    chunk.extend_from_slice(&[4, 0, 0, 0, 0xA, 0xB, 0xC, 0xD]);
    chunk.push(0); // video
    let mut file = Video::new([None, None, None, Some(block(FILL, 1, 1))]).frame(0b10, true, chunk);
    file.audio_rate = 22_050;
    let mut video = Smacker::new(file.build()).unwrap();
    assert_eq!(video.header().audio[0].unwrap().rate, 22_050);
    let frame = video.next_frame().unwrap().unwrap();
    assert_eq!(frame.audio[0], [4, 0, 0, 0, 0xA, 0xB, 0xC, 0xD]);
    assert_eq!(frame.audio[1].len(), 0);
    assert_eq!(frame.pixels, [1; 32]);
}

#[test]
fn bad_audio_chunk_fails_the_frame_only() {
    let bad = [0xFF, 0xFF, 0, 0, 0].to_vec(); // audio length far beyond the frame
    let file = Video::new([None, None, None, Some(block(FILL, 1, 1))])
        .frame(0b10, true, bad)
        .frame(0, false, vec![0])
        .build();
    let mut video = Smacker::new(file).unwrap();
    assert!(matches!(video.next_frame(), Err(Error::Frame { index: 0, .. })));
    assert_eq!(video.next_frame().unwrap().unwrap().index, 1);
}

#[test]
fn ring_frame_loops_back_to_frame_one() {
    let tables = [None, None, None, Some(block(FILL, 1, 2))];
    let mut file = Video::new(tables)
        .frame(1, true, [palette_chunk(), vec![0]].concat())
        .frame(0, false, vec![0])
        .frame(0, false, vec![0]);
    file.flags = 1;
    let mut video = Smacker::new(file.build()).unwrap();
    assert!(video.header().has_ring_frame());
    assert_eq!(video.header().frame_count, 3);
    while video.next_frame().unwrap().is_some() {}
    video.loop_back();
    assert_eq!(video.next_index(), 1);
    assert_eq!(video.palette()[0], [0xFF, 0x00, 0x82], "palette kept");
    assert_eq!(video.next_frame().unwrap().unwrap().index, 1);
}

#[test]
fn truncated_frame_data_ends_the_stream() {
    let file =
        Video::new([None, None, None, Some(block(FILL, 1, 1))]).frame(0, true, vec![0; 8]).build();
    let mut video = Smacker::new(&file[..file.len() - 1]).unwrap();
    video.next_frame().unwrap_err();
    assert!(video.next_frame().unwrap().is_none());
}

#[test]
fn every_truncation_and_corruption_is_handled() {
    let tables = [Some(0x8421), Some(0x0905), Some(0x0302), Some(block(MONO, 1, 0))];
    let file = Video::new(tables)
        .frame(1, true, [palette_chunk(), vec![0]].concat())
        .frame(0, false, vec![0])
        .build();
    let decode = |bytes: &[u8]| {
        if let Ok(mut video) = Smacker::new(bytes) {
            for _ in 0..4 {
                if let Ok(None) = video.next_frame() {
                    break;
                }
            }
        }
    };
    for len in 0..file.len() {
        decode(&file[..len]);
    }
    for at in 0..file.len() {
        for value in [0x00, 0x01, 0x7F, 0x80, 0xFF] {
            let mut corrupt = file.clone();
            corrupt[at] = value;
            decode(&corrupt);
        }
    }
}

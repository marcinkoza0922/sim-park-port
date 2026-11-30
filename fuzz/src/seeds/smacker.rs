//! Smacker seeds (`docs/formats/smk.md` and the public format documentation it links):
//! small videos written by a minimal encoder, so every Huffman tree shape, block type, palette
//! chunk form, audio chunk and the ring frame appear, plus rejections of the header, the
//! trees and the frames.
//!
//! The encoder builds each code table as a balanced tree over the values it must hold (a
//! single leaf reads no bits), the low and high byte trees over those values' bytes, and
//! writes block data as the codes of those tables.

use std::collections::BTreeMap;

use park_smacker::Smacker;

use super::{Bytes, Seed, len32};

/// Accepted: the header and trees parse and every frame decodes.
pub fn accepts(data: &[u8]) -> bool {
    let Ok(mut video) = Smacker::new(data) else { return false };
    for _ in 0..=video.header().frame_count {
        match video.next_frame() {
            Ok(Some(_)) => {}
            Ok(None) => return true,
            Err(_) => return false,
        }
    }
    true
}

/// LSB-first bit writer (the order the decoder reads).
#[derive(Debug, Default)]
struct BitWriter {
    bytes: Vec<u8>,
    len: usize,
}

impl BitWriter {
    fn bit(&mut self, bit: bool) {
        if self.len.is_multiple_of(8) {
            self.bytes.push(0);
        }
        if bit && let Some(last) = self.bytes.last_mut() {
            *last |= 1 << (self.len % 8);
        }
        self.len += 1;
    }

    fn bits(&mut self, value: u32, n: u32) {
        for i in 0..n {
            self.bit(value >> i & 1 != 0);
        }
    }

    fn code(&mut self, code: &[bool]) {
        for &b in code {
            self.bit(b);
        }
    }
}

/// Codes of a balanced tree over `leaves` (left = 0, right = 1).
fn codes<T: Copy + Ord>(leaves: &[T]) -> BTreeMap<T, Vec<bool>> {
    fn walk<T: Copy + Ord>(leaves: &[T], path: &mut Vec<bool>, out: &mut BTreeMap<T, Vec<bool>>) {
        if let [leaf] = leaves {
            out.insert(*leaf, path.clone());
            return;
        }
        let (left, right) = leaves.split_at(leaves.len() / 2);
        for (bit, half) in [(false, left), (true, right)] {
            path.push(bit);
            walk(half, path, out);
            path.pop();
        }
    }
    let mut out = BTreeMap::new();
    walk(leaves, &mut Vec::new(), &mut out);
    out
}

/// One of the four code tables, holding `values` (distinct; none equal to an escape).
#[derive(Debug, Clone)]
struct Table {
    values: Vec<u16>,
    codes: BTreeMap<u16, Vec<bool>>,
    low: BTreeMap<u8, Vec<bool>>,
    high: BTreeMap<u8, Vec<bool>>,
}

impl Table {
    fn new(values: &[u16]) -> Self {
        let mut values = values.to_vec();
        values.sort_unstable();
        values.dedup();
        let bytes = |pick: fn(u16) -> u8| {
            let mut b: Vec<u8> = values.iter().map(|&v| pick(v)).collect();
            b.sort_unstable();
            b.dedup();
            b
        };
        let (low, high) = (bytes(|v| v.to_le_bytes()[0]), bytes(|v| v.to_le_bytes()[1]));
        Self { codes: codes(&values), low: codes(&low), high: codes(&high), values }
    }

    /// Slots the decoder needs: every node plus the three recent-value slots.
    fn size_field(&self) -> u32 {
        len32(4 * (2 * self.values.len() + 3))
    }

    fn write(&self, w: &mut BitWriter) {
        w.bit(true); // present
        for tree in [&self.low, &self.high] {
            w.bit(true);
            let leaves: Vec<u8> = tree.keys().copied().collect();
            write_byte_tree(w, &leaves);
            w.bit(false); // terminator
        }
        // Escapes: three values the table doesn't hold, so no leaf is special.
        let mut escapes = (0..=u16::MAX).rev().filter(|v| !self.codes.contains_key(v));
        for _ in 0..3 {
            w.bits(u32::from(escapes.next().unwrap_or(0)), 16);
        }
        self.write_code_tree(w, &self.values);
        w.bit(false); // terminator
    }

    fn write_code_tree(&self, w: &mut BitWriter, leaves: &[u16]) {
        if let [leaf] = leaves {
            w.bit(false);
            let [lo, hi] = leaf.to_le_bytes();
            w.code(self.low.get(&lo).map_or(&[][..], Vec::as_slice));
            w.code(self.high.get(&hi).map_or(&[][..], Vec::as_slice));
            return;
        }
        w.bit(true);
        let (left, right) = leaves.split_at(leaves.len() / 2);
        self.write_code_tree(w, left);
        self.write_code_tree(w, right);
    }

    fn encode(&self, w: &mut BitWriter, value: u16) {
        w.code(self.codes.get(&value).map_or(&[][..], Vec::as_slice));
    }
}

fn write_byte_tree(w: &mut BitWriter, leaves: &[u8]) {
    if let [leaf] = leaves {
        w.bit(false);
        w.bits(u32::from(*leaf), 8);
        return;
    }
    w.bit(true);
    let (left, right) = leaves.split_at(leaves.len() / 2);
    write_byte_tree(w, left);
    write_byte_tree(w, right);
}

/// What a frame's video data says, in decoding order.
#[derive(Debug, Clone, Copy)]
enum Op {
    /// A block-type code: kind (0 mono, 1 full, 2 skip, 3 fill), run index, fill colour.
    Block(u16, u16, u8),
    /// A two-colour block: colours (high, low) and the 16-bit map.
    Mono(u8, u8, u16),
    /// A full-block code (two pixels).
    Full(u16),
    /// A raw bit (SMK4 full-block modes).
    Bit(bool),
}

const MONO: u16 = 0;
const FULL: u16 = 1;
const SKIP: u16 = 2;
const FILL: u16 = 3;

fn block_code(kind: u16, run: u16, color: u8) -> u16 {
    kind | run << 2 | u16::from(color) << 8
}

/// A video under construction.
#[derive(Debug, Clone)]
struct Video {
    smk4: bool,
    width: u32,
    height: u32,
    rate: i32,
    flags: u32,
    audio_rate: u32,
    /// `[mmap, mclr, full, type]`; `None` = tree absent.
    tables: [Option<Table>; 4],
    /// (frame-table flags, keyframe bit, frame bytes)
    frames: Vec<(u8, bool, Vec<u8>)>,
}

impl Video {
    /// A video whose tables hold exactly the values `ops` use.
    fn new(width: u32, height: u32, frames_ops: &[&[Op]]) -> Self {
        let mut sets: [Vec<u16>; 4] = Default::default();
        for op in frames_ops.iter().flat_map(|ops| ops.iter()) {
            match *op {
                Op::Block(kind, run, color) => sets[3].push(block_code(kind, run, color)),
                Op::Mono(hi, lo, map) => {
                    sets[1].push(u16::from_le_bytes([lo, hi]));
                    sets[0].push(map);
                }
                Op::Full(pair) => sets[2].push(pair),
                Op::Bit(_) => {}
            }
        }
        let tables = sets.map(|s| (!s.is_empty()).then(|| Table::new(&s)));
        let mut video = Self {
            smk4: false,
            width,
            height,
            rate: -10_000,
            flags: 0,
            audio_rate: 0,
            tables,
            frames: Vec::new(),
        };
        for ops in frames_ops {
            let data = video.encode(ops);
            video.frames.push((0, false, data));
        }
        video
    }

    fn encode(&self, ops: &[Op]) -> Vec<u8> {
        let mut w = BitWriter::default();
        let table = |i: usize| self.tables.get(i).and_then(Option::as_ref);
        for op in ops {
            match *op {
                Op::Block(kind, run, color) => {
                    if let Some(t) = table(3) {
                        t.encode(&mut w, block_code(kind, run, color));
                    }
                }
                Op::Mono(hi, lo, map) => {
                    if let Some(t) = table(1) {
                        t.encode(&mut w, u16::from_le_bytes([lo, hi]));
                    }
                    if let Some(t) = table(0) {
                        t.encode(&mut w, map);
                    }
                }
                Op::Full(pair) => {
                    if let Some(t) = table(2) {
                        t.encode(&mut w, pair);
                    }
                }
                Op::Bit(b) => w.bit(b),
            }
        }
        let mut bytes = w.bytes;
        if bytes.is_empty() {
            bytes.push(0); // video data must not be empty
        }
        bytes
    }

    /// Prefixes frame `i` with a chunk (palette or audio) and sets its flag bits.
    fn chunk(mut self, i: usize, flag: u8, chunk: &[u8]) -> Self {
        if let Some((flags, _, data)) = self.frames.get_mut(i) {
            *flags |= flag;
            *data = [chunk, data].concat();
        }
        self
    }

    fn build(&self) -> Vec<u8> {
        let mut trees = BitWriter::default();
        for table in &self.tables {
            match table {
                Some(t) => t.write(&mut trees),
                None => trees.bit(false),
            }
        }
        let stored = self.frames.len() - usize::from(self.flags & 1 != 0);
        let mut b = Bytes::new();
        b.raw(if self.smk4 { b"SMK4" } else { b"SMK2" })
            .u32(self.width)
            .u32(self.height)
            .u32(len32(stored))
            .u32(self.rate.cast_unsigned())
            .u32(self.flags)
            .raw(&[0; 28])
            .u32(len32(trees.bytes.len()));
        for table in &self.tables {
            b.u32(table.as_ref().map_or(0, Table::size_field));
        }
        b.u32(self.audio_rate).raw(&[0; 24 + 4]);
        let padded: Vec<Vec<u8>> = self
            .frames
            .iter()
            .map(|(_, _, d)| {
                [d.as_slice(), &vec![0; d.len().next_multiple_of(4) - d.len()]].concat()
            })
            .collect();
        for ((_, key, _), data) in self.frames.iter().zip(&padded) {
            b.u32(len32(data.len()) | u32::from(*key));
        }
        for (flags, _, _) in &self.frames {
            b.u8(*flags);
        }
        b.raw(&trees.bytes);
        for data in &padded {
            b.raw(data);
        }
        b.into_vec()
    }
}

/// A palette chunk (length byte included): new colours, a keep run, a copy run.
fn palette_chunk() -> Vec<u8> {
    let mut body = vec![0x3F, 0x00, 0x20, 0x01, 0x02, 0x03]; // entries 0, 1: new colours
    body.extend_from_slice(&[0x80 | 9]); // keep 2..=11
    body.extend_from_slice(&[0x40 | 3, 0]); // copy 4 entries from 0
    body.extend_from_slice(&[0xFF, 0xFF, 0x80 | 15]); // keep the rest (256 in all)
    let len = (body.len() + 1).next_multiple_of(4);
    let mut chunk = vec![u8::try_from(len / 4).unwrap_or(0)];
    chunk.extend(body);
    chunk.resize(len, 0);
    chunk
}

/// An audio chunk: length, then `data`.
fn audio_chunk(data: &[u8]) -> Vec<u8> {
    let mut b = Bytes::new();
    b.u32(len32(data.len() + 4)).raw(data);
    b.into_vec()
}

// 8 × 8 = four blocks in every seed unless noted.
const FILL_ALL: &[Op] = &[Op::Block(FILL, 3, 7)];
const SKIP_ALL: &[Op] = &[Op::Block(SKIP, 3, 0)];
const MIXED: &[Op] = &[
    Op::Block(FILL, 0, 1),
    Op::Block(MONO, 0, 0),
    Op::Mono(9, 5, 0x8421),
    Op::Block(SKIP, 0, 0),
    Op::Block(FULL, 0, 0),
    Op::Full(0x0302),
    Op::Full(0x0504),
    Op::Full(0x0302),
    Op::Full(0x0706),
    Op::Full(0x0302),
    Op::Full(0x0504),
    Op::Full(0x0302),
    Op::Full(0x0706),
];
const MONOS: &[Op] = &[
    Op::Block(MONO, 1, 0),
    Op::Mono(1, 2, 0xFFFF),
    Op::Mono(3, 4, 0x0000),
    Op::Block(MONO, 1, 0),
    Op::Mono(5, 6, 0xF0F0),
    Op::Mono(7, 8, 0x1234),
];

pub fn seeds() -> Vec<Seed> {
    let mut out = valid();
    out.extend(invalid());
    out
}

fn valid() -> Vec<Seed> {
    use Op::{Bit, Block, Full};
    let long_run: &[Op] = &[Block(FILL, 59, 2)]; // run index 59 = 128 blocks, clipped
    let mut smk4_ops = vec![
        Block(FULL, 0, 0),
        Bit(true), // doubled both ways: 2 codes
        Full(0x1111),
        Full(0x2222),
        Block(FULL, 0, 0),
        Bit(false),
        Bit(true), // doubled rows: 4 codes
        Full(0x1111),
        Full(0x3333),
        Full(0x2222),
        Full(0x1111),
        Block(FULL, 1, 0),
        Bit(false),
        Bit(false), // plain: 8 codes per block
    ];
    smk4_ops.extend(std::iter::repeat_n(Full(0x2222), 16));

    let pal = palette_chunk();
    let mut out = vec![
        Seed::valid("fill", Video::new(8, 8, &[FILL_ALL]).chunk(0, 1, &pal).build()),
        Seed::valid("mixed-blocks", Video::new(8, 8, &[MIXED]).chunk(0, 1, &pal).build()),
        Seed::valid("mono-blocks", Video::new(8, 8, &[MONOS]).build()),
        Seed::valid("three-frames", Video::new(8, 8, &[MIXED, SKIP_ALL, MONOS]).build()),
        Seed::valid("long-run", Video::new(16, 12, &[long_run]).build()),
        Seed::valid("odd-size", Video::new(10, 6, &[FILL_ALL]).build()),
    ];
    let mut smk4 = Video::new(8, 8, &[&smk4_ops]);
    smk4.smk4 = true;
    out.push(Seed::valid("smk4-full-modes", smk4.build()));
    let mut ring = Video::new(8, 8, &[FILL_ALL, SKIP_ALL, MIXED]).chunk(0, 1, &pal);
    ring.flags = 1;
    out.push(Seed::valid("ring-frame", ring.build()));
    let mut keyed = Video::new(8, 8, &[FILL_ALL, MIXED]);
    for frame in &mut keyed.frames {
        frame.1 = true;
    }
    out.push(Seed::valid("keyframes", keyed.build()));
    let mut audio = Video::new(8, 8, &[FILL_ALL]).chunk(0, 0b10, &audio_chunk(&[4, 0, 0, 0, 1, 2]));
    audio.audio_rate = 22_050;
    out.push(Seed::valid("audio-chunk", audio.build()));
    for (name, rate) in [("rate-ms", 100), ("rate-default", 0)] {
        let mut v = Video::new(8, 8, &[FILL_ALL]);
        v.rate = rate;
        out.push(Seed::valid(name, v.build()));
    }
    out
}

fn invalid() -> Vec<Seed> {
    let good = Video::new(8, 8, &[MIXED]).build();
    let fill = || Video::new(8, 8, &[FILL_ALL]);
    let mut bad_rate = fill();
    bad_rate.rate = i32::MIN;
    let mut no_trees = fill();
    no_trees.tables = Default::default();
    let mut zero_width = fill();
    zero_width.width = 0;
    let mut huge = fill();
    (huge.width, huge.height) = (8192, 8192);
    let truncated_frame = {
        // 16 fill blocks of different colours: 4-bit type codes need 8 bytes; the frame
        // keeps 4, so the ninth type code runs out (only type codes are checked).
        let ops: Vec<Op> = (0..16u8).map(|c| Op::Block(FILL, 0, c)).collect();
        let mut v = Video::new(16, 16, &[&ops]);
        if let Some(frame) = v.frames.first_mut() {
            frame.2.truncate(4);
        }
        v.build()
    };
    // Length 8; copy 64 entries starting at 240.
    let bad_palette = fill().chunk(0, 1, &[2, 0x7F, 0xF0, 0, 0, 0, 0, 0]);
    let bad_audio = fill().chunk(0, 0b10, &[0xFF, 0xFF, 0, 0]);
    let invalid = [
        ("empty", Vec::new()),
        ("signature", [b"SMK3".as_slice(), &good[4..]].concat()),
        ("short-header", good[..60].to_vec()),
        ("frame-rate", bad_rate.build()),
        ("zero-width", zero_width.build()),
        ("huge", huge.build()),
        ("all-trees-absent", no_trees.build()),
        ("trees-past-end", good[..110].to_vec()),
        ("frame-past-end", good[..good.len() - 4].to_vec()),
        ("block-data-truncated", truncated_frame),
        ("palette-copy-past-255", bad_palette.build()),
        ("audio-chunk-too-big", bad_audio.build()),
    ];
    invalid.into_iter().map(|(name, data)| Seed::invalid(name, data)).collect()
}

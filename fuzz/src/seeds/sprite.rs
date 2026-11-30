//! Sprite seeds (`docs/formats/sprite.md`): every opcode at both count extremes, every padding
//! length, empty and maximum-size images, and each way a sprite can be malformed.

use park_formats::sprite::{MAX_DIMENSION, Sprite};

use super::{Bytes, Seed, len32};

const LITERAL: u8 = 1;
const RUN: u8 = 2;
const SKIP: u8 = 3;
const KEYED: u8 = 4;

pub fn accepts(data: &[u8]) -> bool {
    Sprite::parse(data).is_ok()
}

/// Header fields; `height` is written as given, whatever the number of rows.
#[derive(Debug, Clone, Copy)]
pub struct Header {
    pub width: u16,
    pub height: u16,
    pub hotspot: (i16, i16),
    pub key: u8,
}

impl Header {
    pub fn new(width: u16, height: u16, key: u8) -> Self {
        Self { width, height, hotspot: (-3, 7), key }
    }

    /// Header and rows (each row's operations, without its length) followed by `pad` zero
    /// bytes, with a correct size field.
    pub fn entry_padded(self, rows: &[Vec<u8>], pad: usize) -> Vec<u8> {
        let mut body = Bytes::new();
        body.u16(self.width).u16(self.height).i16(self.hotspot.0).i16(self.hotspot.1).u8(self.key);
        for row in rows {
            body.u16(u16::try_from(row.len() + 2).unwrap_or(u16::MAX)).raw(row);
        }
        body.raw(&vec![0; pad]);
        let mut out = Bytes::new();
        out.u32(len32(body.0.len())).raw(&body.0);
        out.into_vec()
    }

    /// Like [`Self::entry_padded`], padded to a multiple of 4 bytes as the retail data is.
    pub fn entry(self, rows: &[Vec<u8>]) -> Vec<u8> {
        let unpadded = 4 + 9 + rows.iter().map(|r| r.len() + 2).sum::<usize>();
        self.entry_padded(rows, (4 - unpadded % 4) % 4)
    }
}

/// Encodes a row of pixels (`None` = transparent) with skips, runs of three or more, and
/// opaque literals, each split at 256 pixels. Trailing transparency is left implicit.
pub fn encode_row(pixels: &[Option<u8>]) -> Vec<u8> {
    let end = pixels.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
    let pixels = pixels.get(..end).unwrap_or_default();
    let mut ops = Vec::new();
    let mut literal: Vec<u8> = Vec::new();
    let flush = |ops: &mut Vec<u8>, literal: &mut Vec<u8>| {
        for chunk in literal.chunks(256) {
            ops.extend([LITERAL, count(chunk.len())]);
            ops.extend_from_slice(chunk);
        }
        literal.clear();
    };
    let mut i = 0;
    while let Some(&first) = pixels.get(i) {
        let same = pixels.iter().skip(i).take_while(|&&p| p == first).count();
        match first {
            None => {
                flush(&mut ops, &mut literal);
                push_chunks(&mut ops, SKIP, same, None);
            }
            Some(c) if same >= 3 => {
                flush(&mut ops, &mut literal);
                push_chunks(&mut ops, RUN, same, Some(c));
            }
            Some(c) => literal.extend(std::iter::repeat_n(c, same)),
        }
        i += same;
    }
    flush(&mut ops, &mut literal);
    ops
}

fn push_chunks(ops: &mut Vec<u8>, op: u8, mut n: usize, colour: Option<u8>) {
    while n > 0 {
        let take = n.min(256);
        ops.extend([op, count(take)]);
        ops.extend(colour);
        n -= take;
    }
}

/// The count byte for `n` pixels (1..=256).
fn count(n: usize) -> u8 {
    u8::try_from(n.saturating_sub(1)).unwrap_or(u8::MAX)
}

/// Encodes a whole image given as a function of (x, y).
pub fn encode(header: Header, pixel: impl Fn(u16, u16) -> Option<u8>) -> Vec<u8> {
    let rows: Vec<Vec<u8>> = (0..header.height)
        .map(|y| encode_row(&(0..header.width).map(|x| pixel(x, y)).collect::<Vec<_>>()))
        .collect();
    header.entry(&rows)
}

/// A small valid sprite using every opcode, for embedding in other seeds.
pub fn small() -> Vec<u8> {
    Header::new(6, 3, 9).entry(&[
        vec![SKIP, 1, LITERAL, 1, 10, 11, RUN, 1, 12],
        vec![KEYED, 2, 9, 13, 9],
        vec![],
    ])
}

/// Deterministic pseudo-random bytes (an LCG), so seeds are reproducible.
fn noise(seed: u32) -> impl Iterator<Item = u8> {
    let mut state = seed;
    std::iter::from_fn(move || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        Some(state.to_le_bytes()[2])
    })
}

pub fn seeds() -> Vec<Seed> {
    let mut out = valid();
    out.extend(invalid());
    out
}

fn valid() -> Vec<Seed> {
    let mut out = vec![Seed::valid("every-opcode", small())];

    // Count byte extremes: 0 (one pixel) and 255 (256 pixels) for every opcode.
    let wide: Vec<u8> = (0..=255).collect();
    let keyed: Vec<u8> = (0..=255).map(|i| if i % 3 == 0 { 7 } else { i }).collect();
    let mut singles = Vec::new();
    for i in 0..64u8 {
        singles.extend([LITERAL, 0, i, SKIP, 0, RUN, 0, i, KEYED, 0, 7]);
    }
    out.push(Seed::valid(
        "count-extremes",
        Header::new(256, 5, 7).entry(&[
            [&[LITERAL, 255][..], &wide].concat(),
            vec![RUN, 255, 42],
            vec![SKIP, 255],
            [&[KEYED, 255][..], &keyed].concat(),
            singles,
        ]),
    ));

    // Keyed literals: no key colour (all opaque), only key colour (all transparent), key 0
    // and key 255; an opaque literal holding the key colour stays opaque.
    for (name, key, row) in [
        ("keyed-all-opaque", 5, vec![KEYED, 3, 1, 2, 3, 4]),
        ("keyed-all-key", 5, vec![KEYED, 3, 5, 5, 5, 5]),
        ("keyed-key-0", 0, vec![KEYED, 3, 0, 1, 0, 2]),
        ("keyed-key-255", 255, vec![KEYED, 3, 255, 1, 255, 2]),
        ("literal-of-key", 5, vec![LITERAL, 3, 5, 5, 5, 5]),
    ] {
        out.push(Seed::valid(name, Header::new(4, 1, key).entry(&[row])));
    }

    // Row shapes: ending exactly at the width, ending short, explicitly skipped to the end,
    // and fully transparent (length 2).
    out.push(Seed::valid(
        "row-shapes",
        Header::new(8, 4, 0).entry(&[
            vec![RUN, 7, 1],
            vec![LITERAL, 1, 2, 3],
            vec![LITERAL, 1, 2, 3, SKIP, 5],
            vec![],
        ]),
    ));

    // Every padding length the spec allows.
    for pad in 0..=3 {
        out.push(Seed::valid(
            format!("pad-{pad}"),
            Header::new(3, 2, 0)
                .entry_padded(&[vec![RUN, 2, 1], vec![SKIP, 0, LITERAL, 0, 4]], pad),
        ));
    }

    // Empty images: 0 × 0 (with and without padding), zero width with rows, zero height.
    out.push(Seed::valid("empty-0x0", Header::new(0, 0, 0).entry(&[])));
    out.push(Seed::valid("empty-0x0-unpadded", Header::new(0, 0, 0).entry_padded(&[], 0)));
    out.push(Seed::valid("zero-width", Header::new(0, 3, 0).entry(&[vec![], vec![], vec![]])));
    out.push(Seed::valid("zero-height", Header::new(5, 0, 0).entry(&[])));
    out.push(Seed::valid("one-pixel", Header::new(1, 1, 0).entry(&[vec![LITERAL, 0, 200]])));

    // Hotspot extremes.
    for (name, hotspot) in [
        ("hotspot-min", (i16::MIN, i16::MIN)),
        ("hotspot-max", (i16::MAX, i16::MAX)),
        ("hotspot-zero", (0, 0)),
    ] {
        let header = Header { hotspot, ..Header::new(2, 1, 0) };
        out.push(Seed::valid(name, header.entry(&[vec![RUN, 1, 3]])));
    }

    // Full-screen image with runs, literals and transparent holes.
    out.push(Seed::valid(
        "fullscreen-640x480",
        encode(Header::new(640, 480, 0), |x, y| {
            let band = u8::try_from((y / 16) % 256).unwrap_or(0);
            match x {
                _ if (x / 40 + y / 40) % 7 == 0 => None,
                0..16 => Some(u8::try_from(x).unwrap_or(0) ^ band),
                _ => Some(band.wrapping_add(u8::try_from(x / 64).unwrap_or(0))),
            }
        }),
    ));

    // Noisy image: mostly literals with scattered transparency.
    let pixels: Vec<u8> = noise(1996).take(64 * 48).collect();
    out.push(Seed::valid(
        "noise-64x48",
        encode(Header::new(64, 48, 0), |x, y| {
            let p = pixels.get(usize::from(y) * 64 + usize::from(x)).copied().unwrap_or(0);
            (p % 5 != 0).then_some(p)
        }),
    ));

    // Largest accepted dimensions: a wide row, a tall column, and a fully transparent square.
    let max = MAX_DIMENSION;
    out.push(Seed::valid(
        "max-width",
        encode(Header::new(max, 1, 0), |x, _| (x % 512 < 300).then_some(1)),
    ));
    out.push(Seed::valid(
        "max-height",
        encode(Header::new(1, max, 0), |_, y| Some(u8::try_from(y % 256).unwrap_or(0))),
    ));
    out.push(Seed::valid(
        "max-square-transparent",
        Header::new(max, max, 0).entry(&vec![vec![]; usize::from(max)]),
    ));
    out
}

fn invalid() -> Vec<Seed> {
    let good = small();
    let mut out = vec![
        Seed::invalid("empty-file", Vec::new()),
        Seed::invalid("truncated-header", good.get(..10).unwrap_or_default().to_vec()),
        Seed::invalid("truncated-rows", good.get(..good.len() - 6).unwrap_or_default().to_vec()),
    ];

    let actual = len32(good.len() - 4);
    for (name, declared) in [
        ("size-plus-one", actual + 1),
        ("size-minus-one", actual - 1),
        ("size-zero", 0),
        ("size-max", u32::MAX),
    ] {
        let mut data = good.clone();
        super::put_u32(&mut data, 0, declared);
        out.push(Seed::invalid(name, data));
    }

    out.push(Seed::invalid("too-wide", Header::new(max_plus_one(), 1, 0).entry(&[vec![]])));
    out.push(Seed::invalid("too-tall", Header::new(1, max_plus_one(), 0).entry(&[vec![]])));
    out.push(Seed::invalid("dimensions-max-u16", Header::new(u16::MAX, u16::MAX, 0).entry(&[])));
    out.push(Seed::invalid("missing-rows", Header::new(2, 3, 0).entry(&[vec![]])));

    // Row lengths 0 and 1 (shorter than the length field itself) and past the entry's end.
    for (name, len) in [("row-length-0", 0u16), ("row-length-1", 1), ("row-length-past-end", 200)] {
        let mut body = Bytes::new();
        body.u16(2).u16(1).i16(0).i16(0).u8(0).u16(len).raw(&[RUN, 0, 1]);
        let mut data = Bytes::new();
        data.u32(len32(body.0.len())).raw(&body.0);
        out.push(Seed::invalid(name, data.into_vec()));
    }

    for (name, row) in [
        ("past-width-run", vec![RUN, 4, 1]),
        ("past-width-skip", vec![SKIP, 1, SKIP, 2]),
        ("past-width-literal", vec![LITERAL, 4, 1, 2, 3, 4, 5]),
        ("opcode-0", vec![0, 0]),
        ("opcode-5", vec![5, 0]),
        ("opcode-255", vec![255, 0]),
        ("literal-cut-short", vec![LITERAL, 3, 1, 2]),
        ("keyed-cut-short", vec![KEYED, 3, 1]),
        ("missing-count", vec![RUN]),
        ("missing-colour", vec![RUN, 0]),
    ] {
        out.push(Seed::invalid(name, Header::new(4, 1, 0).entry_padded(&[row], 0)));
    }

    out.push(Seed::invalid("trailing-4-bytes", Header::new(1, 1, 0).entry_padded(&[vec![]], 4)));
    out.push(Seed::invalid("empty-0x0-trailing-4", Header::new(0, 0, 0).entry_padded(&[], 4)));
    out
}

fn max_plus_one() -> u16 {
    MAX_DIMENSION.saturating_add(1)
}

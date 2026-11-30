//! BMP seeds (`docs/formats/bmp.md`): 8-bit bitmaps uncompressed and RLE8, bottom-up and
//! top-down, row padding, short palettes, larger info headers, gaps and trailing bytes, and
//! every rejection the reader makes.

use park_formats::bmp::Bmp;

use super::{Bytes, Seed, len32};

const FILE_HEADER: usize = 14;
const INFO_HEADER: u32 = 40;

pub fn accepts(data: &[u8]) -> bool {
    Bmp::parse(data).is_ok()
}

/// Every header field, so seeds can vary each independently.
#[derive(Debug, Clone)]
struct Header {
    info_len: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    /// Stored colours-used field (0 = 256).
    colors_used: u32,
    /// Palette entries actually written.
    palette_entries: usize,
    /// Bytes between the palette and the pixel data.
    gap: usize,
    /// `None`: right after the palette and the gap.
    offset: Option<u32>,
}

impl Default for Header {
    fn default() -> Self {
        Self {
            info_len: INFO_HEADER,
            width: 4,
            height: 2,
            planes: 1,
            bits: 8,
            compression: 0,
            colors_used: 0,
            palette_entries: 256,
            gap: 0,
            offset: None,
        }
    }
}

impl Header {
    /// The headers, palette (a colour ramp) and `body`.
    fn file(&self, body: &[u8]) -> Vec<u8> {
        let palette_at = FILE_HEADER + self.info_len as usize;
        let data_at = palette_at + self.palette_entries * 4 + self.gap;
        let offset = self.offset.unwrap_or_else(|| len32(data_at));
        let mut b = Bytes::new();
        b.raw(b"BM")
            .u32(len32(data_at + body.len()))
            .u32(0)
            .u32(offset)
            .u32(self.info_len)
            .u32(self.width.cast_unsigned())
            .u32(self.height.cast_unsigned())
            .u16(self.planes)
            .u16(self.bits)
            .u32(self.compression)
            .u32(len32(body.len()))
            .u32(2835)
            .u32(2835)
            .u32(self.colors_used)
            .u32(0);
        b.0.resize(palette_at, 0); // V4/V5 extra fields
        for i in 0..self.palette_entries {
            let v = u8::try_from(i % 256).unwrap_or(0);
            b.raw(&[v, v.wrapping_mul(3), 255 - v, 0]);
        }
        b.0.resize(data_at, 0xAA);
        b.raw(body);
        b.into_vec()
    }
}

/// Uncompressed rows of a `w` × `h` image (row `y` holds `x + 16·y`), each padded to 4 bytes.
fn rows(w: usize, h: usize) -> Vec<u8> {
    let stride = w.next_multiple_of(4);
    let mut out = vec![0; stride * h];
    for (y, row) in out.chunks_mut(stride).enumerate() {
        for (x, px) in row.iter_mut().take(w).enumerate() {
            *px = u8::try_from((x + 16 * y) % 256).unwrap_or(0);
        }
    }
    out
}

/// A valid uncompressed bitmap of the given size.
fn plain(width: i32, height: i32) -> Vec<u8> {
    let (w, h) = (width.unsigned_abs() as usize, height.unsigned_abs() as usize);
    Header { width, height, ..Header::default() }.file(&rows(w, h))
}

fn rle(width: i32, height: i32, body: &[u8]) -> Vec<u8> {
    Header { width, height, compression: 1, ..Header::default() }.file(body)
}

pub fn seeds() -> Vec<Seed> {
    let mut out = vec![
        Seed::valid("plain-4x2", plain(4, 2)),
        Seed::valid("plain-padded-5x3", plain(5, 3)),
        Seed::valid("plain-top-down", plain(7, -3)),
        Seed::valid("plain-1x1", plain(1, 1)),
        Seed::valid("plain-wide", plain(300, 1)),
        Seed::valid("plain-tall", plain(1, 300)),
        Seed::valid("certificate-shape", plain(476, 282)),
        Seed::valid(
            "short-palette",
            Header { colors_used: 16, palette_entries: 16, ..Header::default() }.file(&rows(4, 2)),
        ),
        Seed::valid(
            "one-colour",
            Header { colors_used: 1, palette_entries: 1, ..Header::default() }.file(&[0; 8]),
        ),
        Seed::valid("v5-header", Header { info_len: 124, ..Header::default() }.file(&rows(4, 2))),
        Seed::valid("gap-before-pixels", Header { gap: 6, ..Header::default() }.file(&rows(4, 2))),
        Seed::valid("trailing-bytes", Header::default().file(&[rows(4, 2), vec![0, 0]].concat())),
        Seed::valid(
            "last-row-unpadded",
            Header { width: 5, ..Header::default() }.file(&rows(5, 2)[..13]),
        ),
        // RLE8: runs, literals (odd and even, padded), end of line, delta, end of bitmap.
        Seed::valid("rle-runs", rle(4, 2, &[4, 7, 0, 0, 2, 1, 2, 9, 0, 1])),
        Seed::valid(
            "rle-literal-odd",
            rle(4, 2, &[0, 3, 1, 2, 3, 0, 0, 0, 0, 4, 4, 5, 6, 7, 0, 1]),
        ),
        Seed::valid("rle-delta", rle(8, 4, &[2, 3, 0, 2, 3, 2, 2, 4, 0, 1])),
        Seed::valid("rle-clipped-run", rle(4, 2, &[200, 1, 0, 0, 0, 1])),
        Seed::valid("rle-eol-only", rle(4, 3, &[0, 0, 0, 0, 0, 0])),
        Seed::valid("rle-no-end-marker", rle(2, 1, &[2, 5, 0, 0])),
    ];
    let invalid = [
        ("empty", Vec::new()),
        ("signature", [b"MB".as_slice(), &plain(4, 2)[2..]].concat()),
        ("truncated-header", plain(4, 2)[..30].to_vec()),
        ("os2-header", Header { info_len: 12, ..Header::default() }.file(&rows(4, 2))),
        ("planes", Header { planes: 2, ..Header::default() }.file(&rows(4, 2))),
        ("bits-24", Header { bits: 24, ..Header::default() }.file(&rows(4, 2))),
        ("bits-4", Header { bits: 4, ..Header::default() }.file(&rows(4, 2))),
        ("zero-width", Header { width: 0, ..Header::default() }.file(&[])),
        ("zero-height", Header { height: 0, ..Header::default() }.file(&[])),
        ("min-width", Header { width: i32::MIN, ..Header::default() }.file(&[])),
        ("huge", Header { width: 8192, height: 8192, ..Header::default() }.file(&[])),
        ("too-many-colours", Header { colors_used: 257, ..Header::default() }.file(&rows(4, 2))),
        (
            "palette-past-end",
            Header { colors_used: 256, palette_entries: 10, ..Header::default() }.file(&[]),
        ),
        ("offset-in-palette", Header { offset: Some(100), ..Header::default() }.file(&rows(4, 2))),
        ("offset-past-end", Header { offset: Some(1 << 20), ..Header::default() }.file(&[])),
        ("pixels-truncated", Header::default().file(&rows(4, 2)[..5])),
        ("compression-rle4", Header { compression: 2, ..Header::default() }.file(&rows(4, 2))),
        ("compression-bitfields", Header { compression: 3, ..Header::default() }.file(&rows(4, 2))),
        ("rle-top-down", rle(4, -2, &[4, 7, 0, 1])),
        ("rle-truncated-run", rle(4, 2, &[4])),
        ("rle-truncated-literal", rle(4, 2, &[0, 4, 1, 2])),
        ("rle-truncated-delta", rle(4, 2, &[0, 2, 1])),
        ("rle-unterminated", rle(4, 2, &[4, 7])),
    ];
    out.extend(invalid.into_iter().map(|(name, data)| Seed::invalid(name, data)));
    out
}

//! Windows bitmaps, 8-bit paletted only (uncompressed or RLE8). Used for `DATA/SIMPARK.SMK`,
//! which despite its name is a BMP. Spec: `docs/formats/bmp.md`.

use crate::palette::Palette;
use crate::reader::{Reader, to_usize};
use crate::{Error, Result};

const WHAT: &str = "BMP";

/// Largest picture accepted, in pixels. Bounds the allocation a corrupt header can cause (an
/// RLE8 stream can describe a large picture in a few bytes).
pub const MAX_PIXELS: usize = 1 << 24;

const FILE_HEADER_LEN: usize = 14;
const INFO_HEADER_MIN_LEN: u32 = 40;
const COMPRESSION_NONE: u32 = 0;
const COMPRESSION_RLE8: u32 = 1;

/// A decoded 8-bit bitmap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bmp {
    pub width: u32,
    pub height: u32,
    /// Palette entries the file defines (1–256); the rest of `palette` is black.
    pub colors_used: u16,
    pub palette: Palette,
    /// Palette indices, row-major, top row first (whatever the file's row order).
    pub pixels: Vec<u8>,
}

impl Bmp {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut hdr = Reader::new(data, WHAT);
        if hdr.bytes(2)? != b"BM" {
            return Err(hdr.error("missing BM signature"));
        }
        let _file_size = hdr.u32()?;
        let _reserved = hdr.u32()?;
        let pixel_offset = to_usize(hdr.u32()?);
        let info_len = hdr.u32()?;
        if info_len < INFO_HEADER_MIN_LEN {
            return Err(
                hdr.error(format!("info header of {info_len} bytes (OS/2 bitmaps unsupported)"))
            );
        }
        let width = hdr.u32()?.cast_signed();
        let height = hdr.u32()?.cast_signed();
        let planes = hdr.u16()?;
        let bits = hdr.u16()?;
        let compression = hdr.u32()?;
        let _image_size = hdr.u32()?;
        let _resolution = (hdr.u32()?, hdr.u32()?);
        let colors_used = hdr.u32()?;
        let _colors_important = hdr.u32()?;

        if planes != 1 || bits != 8 {
            return Err(
                hdr.error(format!("{planes} planes of {bits} bits; only 8-bit is supported"))
            );
        }
        let top_down = height < 0;
        let (width, height) = (width.unsigned_abs(), height.unsigned_abs());
        if width == 0 || height == 0 || width > i32::MAX.unsigned_abs() {
            return Err(hdr.error(format!("size {width} × {height}")));
        }
        let (w, h) = (to_usize(width), to_usize(height));
        if w.checked_mul(h).is_none_or(|n| n > MAX_PIXELS) {
            return Err(hdr.error(format!("implausible size {width} × {height}")));
        }
        let colors_used = match colors_used {
            0 => 256,
            n @ 1..=256 => u16::try_from(n).unwrap_or(256),
            n => return Err(hdr.error(format!("{n} palette entries"))),
        };

        let palette_offset = FILE_HEADER_LEN.saturating_add(to_usize(info_len));
        let palette_len = usize::from(colors_used) * 4;
        let palette_bytes = data
            .get(palette_offset..)
            .and_then(|rest| rest.get(..palette_len))
            .ok_or_else(|| Error::invalid(WHAT, "palette runs past the end of the file"))?;
        let mut colors = [[0; 3]; 256];
        for (color, bgrx) in colors.iter_mut().zip(palette_bytes.as_chunks::<4>().0) {
            let [blue, green, red, _] = *bgrx;
            *color = [red, green, blue];
        }
        let palette = Palette::new(colors);

        let body = data
            .get(pixel_offset..)
            .filter(|_| pixel_offset >= palette_offset.saturating_add(palette_len))
            .ok_or_else(|| Error::invalid(WHAT, format!("pixel data offset {pixel_offset}")))?;
        let mut pixels = match compression {
            COMPRESSION_NONE => uncompressed(body, w, h)?,
            COMPRESSION_RLE8 if !top_down => rle8(body, w, h)?,
            COMPRESSION_RLE8 => return Err(Error::invalid(WHAT, "top-down RLE8 bitmap")),
            other => return Err(Error::invalid(WHAT, format!("compression {other}"))),
        };
        if !top_down {
            flip_rows(&mut pixels, w);
        }
        Ok(Self { width, height, colors_used, palette, pixels })
    }

    /// The colour index at (`x`, `y`), counting from the top left.
    pub fn pixel(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.width {
            return None;
        }
        let i = to_usize(y).checked_mul(to_usize(self.width))?.checked_add(to_usize(x))?;
        self.pixels.get(i).copied()
    }

    /// Row-major RGBA8, fully opaque.
    pub fn to_rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|&i| {
                let [r, g, b] = self.palette.color(i);
                [r, g, b, 255]
            })
            .collect()
    }
}

/// Rows in file order (bottom-up unless the height was negative), each padded to 4 bytes.
fn uncompressed(body: &[u8], w: usize, h: usize) -> Result<Vec<u8>> {
    let stride = w.next_multiple_of(4);
    let needed = stride.saturating_mul(h - 1).saturating_add(w);
    if body.len() < needed {
        return Err(Error::Truncated {
            what: WHAT,
            offset: body.len(),
            needed: needed - body.len(),
        });
    }
    let mut pixels = Vec::with_capacity(w * h);
    for row in body.chunks(stride).take(h) {
        pixels.extend_from_slice(row.get(..w).unwrap_or(row));
    }
    Ok(pixels)
}

/// Decodes RLE8 into rows in file order (bottom-up). Skipped pixels are index 0; runs past the
/// end of a row are clipped.
fn rle8(body: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
    let mut pixels = vec![0; width * height];
    let mut src = Reader::new(body, "BMP RLE8 data");
    let (mut col, mut row) = (0usize, 0usize);
    let mut put = |col: &mut usize, row: usize, value: u8| {
        if *col < width
            && let Some(px) = pixels.get_mut(row * width + *col)
        {
            *px = value;
        }
        *col += 1;
    };
    while row < height {
        let count = src.u8()?;
        let value = src.u8()?;
        match (count, value) {
            (0, 0) => (col, row) = (0, row + 1),
            (0, 1) => break,
            (0, 2) => {
                col += usize::from(src.u8()?);
                row += usize::from(src.u8()?);
            }
            (0, len) => {
                for &value in src.bytes(usize::from(len))? {
                    put(&mut col, row, value);
                }
                if len % 2 == 1 {
                    src.u8()?;
                }
            }
            (len, value) => {
                for _ in 0..len {
                    put(&mut col, row, value);
                }
            }
        }
    }
    Ok(pixels)
}

fn flip_rows(pixels: &mut [u8], w: usize) {
    let rows = pixels.len() / w;
    for top in 0..rows / 2 {
        let bottom = rows - 1 - top;
        let (upper, lower) = pixels.split_at_mut(bottom * w);
        if let (Some(a), Some(b)) = (upper.get_mut(top * w..(top + 1) * w), lower.get_mut(..w)) {
            a.swap_with_slice(b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bitmap with a 2-colour palette; `height` negative for top-down.
    fn build(width: i32, height: i32, compression: u32, body: &[u8]) -> Vec<u8> {
        let offset: u32 = 14 + 40 + 8;
        let mut out = b"BM".to_vec();
        out.extend_from_slice(&(offset + u32::try_from(body.len()).unwrap()).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&8u16.to_le_bytes());
        out.extend_from_slice(&compression.to_le_bytes());
        out.extend_from_slice(&[0; 12]);
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&[0x30, 0x20, 0x10, 0, 0xFF, 0xFE, 0xFD, 0]);
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn uncompressed_rows_are_flipped_and_unpadded() {
        // 3 × 2, bottom-up: file row 0 is the bottom row.
        let file = build(3, 2, 0, &[1, 1, 1, 0, 0, 1, 0, 0]);
        let bmp = Bmp::parse(&file).unwrap();
        assert_eq!((bmp.width, bmp.height, bmp.colors_used), (3, 2, 2));
        assert_eq!(bmp.pixels, [0, 1, 0, 1, 1, 1]);
        assert_eq!(bmp.palette.color(0), [0x10, 0x20, 0x30]);
        assert_eq!(bmp.palette.color(2), [0, 0, 0]);
        assert_eq!(bmp.pixel(1, 0), Some(1));
        assert_eq!(bmp.to_rgba()[..4], [0x10, 0x20, 0x30, 255]);
    }

    #[test]
    fn top_down_rows_keep_their_order() {
        let file = build(3, -2, 0, &[1, 1, 1, 0, 0, 1, 0]);
        assert_eq!(Bmp::parse(&file).unwrap().pixels, [1, 1, 1, 0, 1, 0]);
    }

    #[test]
    fn rle8_runs_literals_and_deltas() {
        // Bottom row: run of 2 × 1, literal [0, 1, 1] (+ pad), end of line.
        // Top row: delta (+1, 0), run of 9 × 1 (clipped), end of bitmap.
        let body = [2, 1, 0, 3, 0, 1, 1, 0, 0, 0, 0, 2, 1, 0, 9, 1, 0, 1];
        let file = build(4, 2, 1, &body);
        let bmp = Bmp::parse(&file).unwrap();
        assert_eq!(bmp.pixels, [0, 1, 1, 1, 1, 1, 0, 1]);
    }

    #[test]
    fn rejects_malformed_files() {
        Bmp::parse(b"BM").unwrap_err();
        let mut wrong_depth = build(1, 1, 0, &[0, 0, 0, 0]);
        wrong_depth[28] = 24;
        Bmp::parse(&wrong_depth).unwrap_err();
        Bmp::parse(&build(4, 4, 0, &[0; 15])).unwrap_err();
        Bmp::parse(&build(4, -2, 1, &[0, 1])).unwrap_err();
        Bmp::parse(&build(4, 2, 1, &[2, 1])).unwrap_err(); // no end of bitmap
        Bmp::parse(&build(100_000, 100_000, 1, &[0, 1])).unwrap_err();
    }

    #[test]
    fn survives_every_truncation() {
        let file = build(4, 2, 1, &[2, 1, 0, 3, 0, 1, 1, 0, 0, 0, 0, 2, 1, 0, 9, 1, 0, 1]);
        for len in 0..file.len() {
            Bmp::parse(&file[..len]).unwrap_err();
        }
    }
}

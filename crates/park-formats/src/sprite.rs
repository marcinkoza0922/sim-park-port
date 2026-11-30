//! Run-length-encoded 8-bit sprites. Spec: `docs/formats/sprite.md`.

use crate::palette::Palette;
use crate::reader::Reader;
use crate::{Error, Result};

const WHAT: &str = "sprite";

/// Largest width or height accepted. Retail sprites are at most 640 × 480; this bounds the
/// allocation a corrupt header can cause.
pub const MAX_DIMENSION: u16 = 4096;

const OP_LITERAL: u8 = 1;
const OP_RUN: u8 = 2;
const OP_SKIP: u8 = 3;
const OP_KEYED_LITERAL: u8 = 4;

/// A decoded sprite: palette indices plus a per-pixel opacity mask, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    pub width: u16,
    pub height: u16,
    /// Anchor point relative to the top-left corner.
    pub hotspot: (i16, i16),
    /// Colour index treated as transparent inside keyed literal runs.
    pub key: u8,
    pixels: Vec<u8>,
    opaque: Vec<bool>,
}

impl Sprite {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data, WHAT);
        let declared = r.u32()?;
        if usize::try_from(declared).ok().and_then(|d| d.checked_add(4)) != Some(data.len()) {
            return Err(
                r.error(format!("size field {declared} does not match entry size {}", data.len()))
            );
        }
        let width = r.u16()?;
        let height = r.u16()?;
        if width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(r.error(format!("implausible size {width}×{height}")));
        }
        let hotspot = (r.i16()?, r.i16()?);
        let key = r.u8()?;
        let (w, h) = (usize::from(width), usize::from(height));
        let mut pixels = vec![0; w * h];
        let mut opaque = vec![false; w * h];
        for y in 0..h {
            let row_start = r.pos();
            let row_len = usize::from(r.u16()?);
            if row_len < 2 {
                return Err(r.error(format!("row {y} has length {row_len}")));
            }
            let body = r.bytes(row_len - 2)?;
            let start = y * w;
            let (Some(row_px), Some(row_op)) =
                (pixels.get_mut(start..start + w), opaque.get_mut(start..start + w))
            else {
                return Err(Error::invalid(WHAT, "row out of range"));
            };
            decode_row(body, key, row_px, row_op)
                .map_err(|reason| r.error(format!("row {y} at offset {row_start}: {reason}")))?;
        }
        let trailing = r.remaining();
        if trailing > 3 {
            return Err(r.error(format!("{trailing} bytes after the last row")));
        }
        Ok(Self { width, height, hotspot, key, pixels, opaque })
    }

    /// The colour index at (`x`, `y`), or `None` where transparent or out of bounds.
    pub fn pixel(&self, x: u16, y: u16) -> Option<u8> {
        if x >= self.width {
            return None;
        }
        let i = usize::from(y) * usize::from(self.width) + usize::from(x);
        self.opaque.get(i).copied().unwrap_or(false).then(|| self.pixels.get(i).copied())?
    }

    /// Palette indices, row-major (transparent pixels hold 0).
    pub fn indices(&self) -> &[u8] {
        &self.pixels
    }

    /// Opacity per pixel, row-major.
    pub fn opacity(&self) -> &[bool] {
        &self.opaque
    }

    /// Row-major RGBA8, transparent pixels as (0, 0, 0, 0).
    pub fn to_rgba(&self, palette: &Palette) -> Vec<u8> {
        self.pixels
            .iter()
            .zip(&self.opaque)
            .flat_map(|(&index, &opaque)| {
                let [r, g, b] = palette.color(index);
                if opaque { [r, g, b, 255] } else { [0; 4] }
            })
            .collect()
    }
}

/// Decodes one row's operations into `pixels`/`opaque` (both exactly one row wide).
fn decode_row(body: &[u8], key: u8, pixels: &mut [u8], opaque: &mut [bool]) -> Result<(), String> {
    let mut ops = body.iter().copied();
    let mut x = 0usize;
    while let Some(op) = ops.next() {
        let count = usize::from(ops.next().ok_or("operation without a count")?) + 1;
        let end = x + count;
        let (Some(px), Some(op_mask)) = (pixels.get_mut(x..end), opaque.get_mut(x..end)) else {
            return Err(format!("operation reaches x = {end}, past the width {}", pixels.len()));
        };
        match op {
            OP_LITERAL | OP_KEYED_LITERAL => {
                for (p, o) in px.iter_mut().zip(op_mask) {
                    let c = ops.next().ok_or("literal run cut short")?;
                    *p = c;
                    *o = op == OP_LITERAL || c != key;
                }
            }
            OP_RUN => {
                let c = ops.next().ok_or("run without a colour")?;
                px.fill(c);
                op_mask.fill(true);
            }
            OP_SKIP => {}
            other => return Err(format!("unknown opcode {other}")),
        }
        x = end;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wraps a header and rows into an entry, padded to 4 bytes like the retail data.
    fn sprite(width: u16, rows: &[&[u8]], key: u8) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&width.to_le_bytes());
        body.extend_from_slice(&u16::try_from(rows.len()).unwrap().to_le_bytes());
        body.extend_from_slice(&(-3i16).to_le_bytes());
        body.extend_from_slice(&7i16.to_le_bytes());
        body.push(key);
        for row in rows {
            body.extend_from_slice(&u16::try_from(row.len() + 2).unwrap().to_le_bytes());
            body.extend_from_slice(row);
        }
        while (body.len() + 4) % 4 != 0 {
            body.push(0);
        }
        let mut out = u32::try_from(body.len()).unwrap().to_le_bytes().to_vec();
        out.extend(body);
        out
    }

    #[test]
    fn decodes_every_opcode() {
        let data = sprite(
            6,
            &[
                &[OP_SKIP, 1, OP_LITERAL, 1, 10, 11, OP_RUN, 1, 12], // ..[10][11][12][12]
                &[OP_KEYED_LITERAL, 2, 9, 13, 9],                    // .[13]. then transparent
                &[],                                                 // fully transparent
            ],
            9,
        );
        let s = Sprite::parse(&data).unwrap();
        assert_eq!((s.width, s.height, s.hotspot, s.key), (6, 3, (-3, 7), 9));
        let row = |y| (0..6).map(|x| s.pixel(x, y)).collect::<Vec<_>>();
        assert_eq!(row(0), [None, None, Some(10), Some(11), Some(12), Some(12)]);
        assert_eq!(row(1), [None, Some(13), None, None, None, None]);
        assert_eq!(row(2), [None; 6]);
        assert_eq!(s.pixel(6, 0), None);
        assert_eq!(s.pixel(0, 3), None);
    }

    #[test]
    fn opaque_literals_keep_the_key_colour() {
        let s = Sprite::parse(&sprite(2, &[&[OP_LITERAL, 1, 9, 9]], 9)).unwrap();
        assert_eq!(s.pixel(0, 0), Some(9));
    }

    #[test]
    fn rgba_uses_palette_and_alpha() {
        let s = Sprite::parse(&sprite(2, &[&[OP_SKIP, 0, OP_LITERAL, 0, 1]], 0)).unwrap();
        let mut colors = [[0u8; 3]; 256];
        colors[1] = [10, 20, 30];
        assert_eq!(s.to_rgba(&Palette::new(colors)), [0, 0, 0, 0, 10, 20, 30, 255]);
    }

    #[test]
    fn rejects_malformed_rows() {
        let bad: [&[u8]; 5] = [
            &[OP_RUN, 6, 1],        // past the width
            &[5, 0],                // unknown opcode
            &[OP_LITERAL, 3, 1, 2], // literal cut short
            &[OP_RUN],              // missing count
            &[OP_RUN, 0],           // missing colour
        ];
        for row in bad {
            Sprite::parse(&sprite(4, &[row], 0)).expect_err(&format!("{row:?}"));
        }
    }

    #[test]
    fn rejects_bad_headers() {
        let good = sprite(2, &[&[]], 0);
        let mut wrong_size = good.clone();
        wrong_size[0] = 99;
        Sprite::parse(&wrong_size).unwrap_err();
        let mut huge = good.clone();
        huge[4..6].copy_from_slice(&u16::MAX.to_le_bytes());
        Sprite::parse(&huge).unwrap_err();
        Sprite::parse(&good[..10]).unwrap_err();
    }
}

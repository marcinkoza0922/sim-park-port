//! Decoding of Windows cursor DIBs (`LOCALHEADER` + `BITMAPINFOHEADER` + XOR/AND bitmaps).

use crate::pe_cursor::{CursorImage, MAX_CURSOR_SIDE};
use crate::reader::{Reader, to_usize};
use crate::{Error, Result};

const WHAT: &str = "PE cursor DIB";
const INFO_HEADER_MIN_LEN: u32 = 40;
const BI_RGB: u32 = 0;

/// Decodes a single `RT_CURSOR` resource payload (4-byte hotspot header followed by a DIB)
/// into a top-down RGBA8 [`CursorImage`].
pub fn decode_cursor_dib(data: &[u8]) -> Result<CursorImage> {
    let mut r = Reader::new(data, WHAT);
    let hotspot_x = r.u16()?;
    let hotspot_y = r.u16()?;

    let bi_size = r.u32()?;
    if bi_size < INFO_HEADER_MIN_LEN {
        return Err(
            r.error(format!("DIB header of {bi_size} bytes (minimum {INFO_HEADER_MIN_LEN})"))
        );
    }
    let bi_width = r.u32()?.cast_signed();
    let bi_height = r.u32()?.cast_signed();
    let bi_planes = r.u16()?;
    let bi_bit_count = r.u16()?;
    let bi_compression = r.u32()?;
    let _bi_size_image = r.u32()?;
    let _bi_x_ppm = r.u32()?;
    let _bi_y_ppm = r.u32()?;
    let bi_clr_used = r.u32()?;
    let _bi_clr_important = r.u32()?;

    if bi_planes != 1 {
        return Err(r.error(format!("unsupported plane count {bi_planes}")));
    }
    if bi_compression != BI_RGB {
        return Err(r.error(format!("unsupported DIB compression {bi_compression}")));
    }
    if bi_width <= 0 || bi_height <= 0 || bi_height % 2 != 0 {
        return Err(r.error(format!("invalid cursor DIB dimensions {bi_width}×{bi_height}")));
    }

    let width = u16::try_from(bi_width)
        .ok()
        .filter(|&w| w <= MAX_CURSOR_SIDE)
        .ok_or_else(|| r.error(format!("cursor width {bi_width} exceeds {MAX_CURSOR_SIDE}")))?;
    let height =
        u16::try_from(bi_height / 2).ok().filter(|&h| h <= MAX_CURSOR_SIDE).ok_or_else(|| {
            r.error(format!("cursor height {} exceeds {MAX_CURSOR_SIDE}", bi_height / 2))
        })?;

    // Skip any extended header bytes (e.g. BITMAPV4HEADER / BITMAPV5HEADER).
    let extra_header = to_usize(bi_size - INFO_HEADER_MIN_LEN);
    let _ = r.bytes(extra_header)?;

    let palette_entries = palette_count(bi_bit_count, bi_clr_used)?;
    let palette_bytes = r.bytes(palette_entries * 4)?;
    let mut palette = Vec::with_capacity(palette_entries);
    for &[blue, green, red, _] in palette_bytes.as_chunks::<4>().0 {
        palette.push([red, green, blue]);
    }

    let w = usize::from(width);
    let h = usize::from(height);
    let bpp = usize::from(bi_bit_count);
    let xor_stride = (w * bpp).div_ceil(8).next_multiple_of(4);
    let and_stride = w.div_ceil(8).next_multiple_of(4);

    let xor_data = r.bytes(xor_stride * h)?;
    let and_data = r.bytes(and_stride * h)?;

    let rgba = match bi_bit_count {
        1 => decode_mono(w, h, &palette, xor_data, xor_stride, and_data, and_stride),
        4 => decode_4bpp(w, h, &palette, xor_data, xor_stride, and_data, and_stride),
        8 => decode_8bpp(w, h, &palette, xor_data, xor_stride, and_data, and_stride),
        24 => decode_24bpp(w, h, xor_data, xor_stride, and_data, and_stride),
        32 => decode_32bpp(w, h, xor_data, xor_stride, and_data, and_stride),
        other => return Err(Error::invalid(WHAT, format!("unsupported bit depth {other}"))),
    };

    Ok(CursorImage { width, height, hotspot_x, hotspot_y, rgba })
}

fn palette_count(bit_count: u16, clr_used: u32) -> Result<usize> {
    let max_colors: u32 = match bit_count {
        1 => 2,
        4 => 16,
        8 => 256,
        24 | 32 => {
            if clr_used > 256 {
                return Err(Error::invalid(WHAT, format!("implausible palette size {clr_used}")));
            }
            return Ok(to_usize(clr_used));
        }
        other => return Err(Error::invalid(WHAT, format!("unsupported bit depth {other}"))),
    };
    if clr_used > max_colors {
        return Err(Error::invalid(
            WHAT,
            format!("palette size {clr_used} exceeds {max_colors} for {bit_count}-bpp cursor"),
        ));
    }
    Ok(to_usize(if clr_used == 0 { max_colors } else { clr_used }))
}

fn mask_bit(row: &[u8], col: usize) -> u8 {
    let byte = row.get(col / 8).copied().unwrap_or(0);
    (byte >> (7 - (col % 8))) & 1
}

fn row_slice(buf: &[u8], stride: usize, bottom_up_y: usize) -> &[u8] {
    let start = bottom_up_y * stride;
    buf.get(start..start + stride).unwrap_or(&[])
}

fn decode_mono(
    width: usize,
    height: usize,
    palette: &[[u8; 3]],
    xor_data: &[u8],
    xor_stride: usize,
    and_data: &[u8],
    and_stride: usize,
) -> Vec<u8> {
    let c0 = palette.first().copied().unwrap_or([0, 0, 0]);
    let c1 = palette.get(1).copied().unwrap_or([255, 255, 255]);
    let mut out = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let src_y = height - 1 - row;
        let xor_row = row_slice(xor_data, xor_stride, src_y);
        let and_row = row_slice(and_data, and_stride, src_y);
        for col in 0..width {
            let xor_bit = mask_bit(xor_row, col);
            let and_bit = mask_bit(and_row, col);
            // (XOR, AND): (0,1) transparent, (0,0) colour 0 (black), (1,0) colour 1 (white),
            // (1,1) inverted in GDI -> opaque white for modern RGBA cursors.
            let px = match (xor_bit, and_bit) {
                (0, 1) => [0, 0, 0, 0],
                (0, 0) => [c0[0], c0[1], c0[2], 255],
                (1, 0) => [c1[0], c1[1], c1[2], 255],
                _ => [255, 255, 255, 255],
            };
            out.extend_from_slice(&px);
        }
    }
    out
}

fn decode_4bpp(
    width: usize,
    height: usize,
    palette: &[[u8; 3]],
    xor_data: &[u8],
    xor_stride: usize,
    and_data: &[u8],
    and_stride: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let src_y = height - 1 - row;
        let xor_row = row_slice(xor_data, xor_stride, src_y);
        let and_row = row_slice(and_data, and_stride, src_y);
        for col in 0..width {
            if mask_bit(and_row, col) == 1 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let byte = xor_row.get(col / 2).copied().unwrap_or(0);
                let idx = usize::from(if col % 2 == 0 { byte >> 4 } else { byte & 0x0F });
                let [red, green, blue] = palette.get(idx).copied().unwrap_or([0, 0, 0]);
                out.extend_from_slice(&[red, green, blue, 255]);
            }
        }
    }
    out
}

fn decode_8bpp(
    width: usize,
    height: usize,
    palette: &[[u8; 3]],
    xor_data: &[u8],
    xor_stride: usize,
    and_data: &[u8],
    and_stride: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let src_y = height - 1 - row;
        let xor_row = row_slice(xor_data, xor_stride, src_y);
        let and_row = row_slice(and_data, and_stride, src_y);
        for col in 0..width {
            if mask_bit(and_row, col) == 1 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let idx = usize::from(xor_row.get(col).copied().unwrap_or(0));
                let [red, green, blue] = palette.get(idx).copied().unwrap_or([0, 0, 0]);
                out.extend_from_slice(&[red, green, blue, 255]);
            }
        }
    }
    out
}

fn decode_24bpp(
    width: usize,
    height: usize,
    xor_data: &[u8],
    xor_stride: usize,
    and_data: &[u8],
    and_stride: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let src_y = height - 1 - row;
        let xor_row = row_slice(xor_data, xor_stride, src_y);
        let and_row = row_slice(and_data, and_stride, src_y);
        for col in 0..width {
            if mask_bit(and_row, col) == 1 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let blue = xor_row.get(col * 3).copied().unwrap_or(0);
                let green = xor_row.get(col * 3 + 1).copied().unwrap_or(0);
                let red = xor_row.get(col * 3 + 2).copied().unwrap_or(0);
                out.extend_from_slice(&[red, green, blue, 255]);
            }
        }
    }
    out
}

fn decode_32bpp(
    width: usize,
    height: usize,
    xor_data: &[u8],
    xor_stride: usize,
    and_data: &[u8],
    and_stride: usize,
) -> Vec<u8> {
    let has_alpha = (0..height).any(|src_y| {
        let xor_row = row_slice(xor_data, xor_stride, src_y);
        xor_row.as_chunks::<4>().0.iter().take(width).any(|px| px[3] != 0)
    });
    let mut out = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let src_y = height - 1 - row;
        let xor_row = row_slice(xor_data, xor_stride, src_y);
        let and_row = row_slice(and_data, and_stride, src_y);
        for col in 0..width {
            let blue = xor_row.get(col * 4).copied().unwrap_or(0);
            let green = xor_row.get(col * 4 + 1).copied().unwrap_or(0);
            let red = xor_row.get(col * 4 + 2).copied().unwrap_or(0);
            let alpha = xor_row.get(col * 4 + 3).copied().unwrap_or(0);
            if has_alpha {
                out.extend_from_slice(&[red, green, blue, alpha]);
            } else if mask_bit(and_row, col) == 1 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                out.extend_from_slice(&[red, green, blue, 255]);
            }
        }
    }
    out
}

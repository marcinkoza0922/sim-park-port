// SPDX-License-Identifier: LGPL-2.1-or-later
// Port of decode_frame in FFmpeg's libavcodec/smacker.c. See PROVENANCE.md.

//! Decoding one frame's block data into the persistent 8-bit picture.

use crate::bits::BitReader;
use crate::trees::Trees;

const BLOCK_MONO: i32 = 0;
const BLOCK_FULL: i32 = 1;
const BLOCK_SKIP: i32 = 2;

/// The picture is a grid of 4 × 4 blocks; columns and rows past the last whole block are never
/// written and keep their initial 0.
#[derive(Debug, Clone)]
pub(crate) struct Picture {
    pub(crate) pixels: Vec<u8>,
    pub(crate) width: usize,
    blocks_wide: usize,
    blocks: usize,
}

impl Picture {
    pub(crate) fn new(width: usize, height: usize) -> Self {
        let blocks_wide = width / 4;
        Self {
            pixels: vec![0; width * height],
            width,
            blocks_wide,
            blocks: blocks_wide * (height / 4),
        }
    }

    /// Offset of the top-left pixel of block `blk`.
    fn block_offset(&self, blk: usize) -> usize {
        (blk / self.blocks_wide) * self.width * 4 + (blk % self.blocks_wide) * 4
    }

    fn row(&mut self, at: usize) -> Option<&mut [u8; 4]> {
        self.pixels.get_mut(at..).and_then(<[u8]>::first_chunk_mut)
    }

    fn put(&mut self, at: usize, row: [u8; 4]) {
        if let Some(dst) = self.row(at) {
            *dst = row;
        }
    }
}

/// Run length of a block-type code (`FFmpeg`'s `block_runs` table).
fn run_length(kind: i32) -> usize {
    let index = usize::try_from((kind >> 2) & 0x3F).unwrap_or(0);
    if index < 59 { index + 1 } else { 128 << (index - 59) }
}

fn low_byte(value: i32) -> u8 {
    value.to_le_bytes()[0]
}

/// A full-block code: two pixels, low byte first. Codes are 16-bit, or [`INVALID`], which
/// `FFmpeg` truncates to 16 bits and writes as pixels.
///
/// [`INVALID`]: crate::trees::INVALID
fn pair(code: i32) -> [u8; 2] {
    let [a, b, ..] = code.to_le_bytes();
    [a, b]
}

fn join([a, b]: [u8; 2], [c, d]: [u8; 2]) -> [u8; 4] {
    [a, b, c, d]
}

/// Decodes one frame's video data on top of the previous picture. On error the picture keeps
/// whatever was decoded before it, as `FFmpeg`'s does.
pub(crate) fn decode(
    trees: &mut Trees,
    smk4: bool,
    data: &[u8],
    pic: &mut Picture,
) -> Result<(), &'static str> {
    if data.is_empty() {
        return Err("no video data");
    }
    trees.reset_last();
    let mut r = BitReader::new(data);
    let stride = pic.width;
    let mut blk = 0;
    while blk < pic.blocks {
        let kind = trees.kind.get_code(&mut r);
        if kind < 0 {
            return Err("block data truncated");
        }
        let run = run_length(kind).min(pic.blocks - blk);
        match kind & 3 {
            BLOCK_MONO => {
                for _ in 0..run {
                    let colors = trees.mclr.get_code(&mut r);
                    let mut map = trees.mmap.get_code(&mut r);
                    let (hi, lo) = (low_byte(colors >> 8), low_byte(colors));
                    let mut at = pic.block_offset(blk);
                    for _ in 0..4 {
                        let px = |bit: i32| if map & bit != 0 { hi } else { lo };
                        pic.put(at, [px(1), px(2), px(4), px(8)]);
                        map >>= 4;
                        at += stride;
                    }
                    blk += 1;
                }
            }
            BLOCK_FULL => {
                // SMK4: "1" doubles pixels in both directions, "01" doubles rows, "00" is plain.
                let mode = if smk4 {
                    if !r.has_bits() {
                        return Err("block data truncated");
                    }
                    let doubled = r.bit();
                    if doubled { 1 } else { 2 * u8::from(r.bit()) }
                } else {
                    0
                };
                for _ in 0..run {
                    let at = pic.block_offset(blk);
                    match mode {
                        0 => {
                            for row in 0..4 {
                                let right = pair(trees.full.get_code(&mut r));
                                let left = pair(trees.full.get_code(&mut r));
                                pic.put(at + row * stride, join(left, right));
                            }
                        }
                        1 => {
                            for half in 0..2 {
                                let [lo, hi] = pair(trees.full.get_code(&mut r));
                                let row = [lo, lo, hi, hi];
                                pic.put(at + half * 2 * stride, row);
                                pic.put(at + (half * 2 + 1) * stride, row);
                            }
                        }
                        _ => {
                            for half in 0..2 {
                                let right = pair(trees.full.get_code(&mut r));
                                let left = pair(trees.full.get_code(&mut r));
                                let row = join(left, right);
                                pic.put(at + half * 2 * stride, row);
                                pic.put(at + (half * 2 + 1) * stride, row);
                            }
                        }
                    }
                    blk += 1;
                }
            }
            BLOCK_SKIP => blk += run,
            _ => {
                let color = low_byte(kind >> 8);
                for _ in 0..run {
                    let at = pic.block_offset(blk);
                    for row in 0..4 {
                        pic.put(at + row * stride, [color; 4]);
                    }
                    blk += 1;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_lengths_match_the_table() {
        let runs: Vec<usize> = (0..64).map(|i| run_length(i << 2)).collect();
        assert_eq!(runs[..59], (1..=59).collect::<Vec<_>>());
        assert_eq!(runs[59..], [128, 256, 512, 1024, 2048]);
    }

    #[test]
    fn invalid_codes_become_pixels_like_ffmpeg() {
        let code = crate::trees::INVALID;
        assert_eq!(pair(code), [0xB7, 0xB1]);
        assert_eq!(low_byte(code >> 8), 0xB1);
    }

    #[test]
    fn partial_blocks_stay_zero() {
        let pic = Picture::new(6, 5);
        assert_eq!(pic.blocks, 1);
        assert_eq!(pic.block_offset(0), 0);
    }
}

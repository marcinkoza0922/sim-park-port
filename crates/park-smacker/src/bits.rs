// SPDX-License-Identifier: LGPL-2.1-or-later
// Port of the little-endian bit reader in FFmpeg's libavcodec/get_bits.h, as used by
// libavcodec/smacker.c. See PROVENANCE.md.

//! LSB-first bit reader.

/// Reads bits least-significant first, like `FFmpeg`'s `get_bits.h` with `BITSTREAM_READER_LE`.
///
/// The Smacker decoder uses `FFmpeg`'s unchecked reader, which may read a little past the end of
/// its input into zeroed padding. This reader returns zero bits past the end and keeps
/// advancing, so [`bits_left`](Self::bits_left) goes negative exactly as `FFmpeg`'s does.
#[derive(Debug, Clone)]
pub(crate) struct BitReader<'a> {
    data: &'a [u8],
    /// Position in bits; may exceed `data.len() * 8`.
    pos: usize,
}

impl<'a> BitReader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Bits remaining before the end of the input; negative after an over-read.
    pub(crate) fn bits_left(&self) -> i64 {
        let total = i64::try_from(self.data.len()).unwrap_or(i64::MAX).saturating_mul(8);
        total.saturating_sub(i64::try_from(self.pos).unwrap_or(i64::MAX))
    }

    /// Whether at least one bit remains.
    pub(crate) fn has_bits(&self) -> bool {
        self.pos >> 3 < self.data.len()
    }

    pub(crate) fn bit(&mut self) -> bool {
        let byte = self.data.get(self.pos >> 3).copied().unwrap_or(0);
        let bit = byte >> (self.pos & 7) & 1;
        self.pos = self.pos.saturating_add(1);
        bit != 0
    }

    /// Reads `n` bits (at most 32); the first bit read is the least significant.
    pub(crate) fn bits(&mut self, n: u32) -> u32 {
        let mut value = 0;
        for i in 0..n.min(32) {
            value |= u32::from(self.bit()) << i;
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lsb_first() {
        let mut r = BitReader::new(&[0b1010_0110, 0xFF]);
        assert!(!r.bit());
        assert!(r.bit());
        assert_eq!(r.bits(6), 0b10_1001);
        assert_eq!(r.bits_left(), 8);
        assert_eq!(r.bits(4), 0xF);
    }

    #[test]
    fn multi_byte_values_are_little_endian() {
        let mut r = BitReader::new(&[0x34, 0x12]);
        assert_eq!(r.bits(16), 0x1234);
    }

    #[test]
    fn over_reads_give_zeros_and_negative_bits_left() {
        let mut r = BitReader::new(&[0xFF]);
        assert_eq!(r.bits(8), 0xFF);
        assert!(!r.has_bits());
        assert_eq!(r.bits(8), 0);
        assert_eq!(r.bits_left(), -8);
    }
}

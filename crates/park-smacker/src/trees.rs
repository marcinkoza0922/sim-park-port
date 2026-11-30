// SPDX-License-Identifier: LGPL-2.1-or-later
// Port of the Huffman tree code in FFmpeg's libavcodec/smacker.c (smacker_decode_tree,
// smacker_decode_bigtree, smacker_decode_header_tree, decode_header_trees, last_reset,
// smk_get_code). See PROVENANCE.md.

//! The four header Huffman trees and code lookup with the three-entry recent-value cache.

use crate::bits::BitReader;

/// `FFmpeg`'s `AVERROR_INVALIDDATA`. [`CodeTable::get_code`] returns it on a bitstream error, and
/// `FFmpeg`'s frame decoder uses it as pixel data in places that don't check, so a port that is
/// exact on corrupt streams has to as well.
pub(crate) const INVALID: i32 = -0x4144_4E49;

/// Marks a branch in a [`CodeTable`]; the low bits hold the size of its left subtree.
const NODE: u32 = 0x8000_0000;
/// Deepest leaf of a byte tree (`SMKTREE_DECODE_MAX_RECURSION`).
const BYTE_TREE_MAX_DEPTH: u32 = 27;
/// Deepest node of a code tree (`SMKTREE_DECODE_BIG_MAX_RECURSION`).
const CODE_TREE_MAX_DEPTH: u32 = 500;

#[derive(Debug, Clone, Copy)]
enum ByteNode {
    Leaf(u8),
    /// Left child follows directly; the right child is at this index.
    Branch(usize),
}

/// A Huffman tree of byte values: one half (low or high byte) of a code tree's leaves.
#[derive(Debug, Clone)]
enum ByteTree {
    /// Not present in the stream: always 0.
    Absent,
    /// A single leaf: always this value, reading no bits.
    Single(u8),
    Tree(Vec<ByteNode>),
}

impl ByteTree {
    fn read(r: &mut BitReader<'_>) -> Result<Self, &'static str> {
        if !r.bit() {
            return Ok(Self::Absent);
        }
        let mut nodes = Vec::new();
        let mut leaves = 0;
        read_byte_node(r, &mut nodes, &mut leaves, 0)?;
        r.bit(); // terminator
        Ok(match nodes.as_slice() {
            [ByteNode::Leaf(value)] => Self::Single(*value),
            _ => Self::Tree(nodes),
        })
    }

    /// Decodes one value. The tree is complete, so this always ends at a leaf; past the end
    /// of the input the reader yields zeros, as `FFmpeg`'s padding does.
    fn decode(&self, r: &mut BitReader<'_>) -> u32 {
        let nodes = match self {
            Self::Absent => return 0,
            Self::Single(value) => return u32::from(*value),
            Self::Tree(nodes) => nodes,
        };
        let mut at = 0;
        loop {
            match nodes.get(at) {
                Some(ByteNode::Leaf(value)) => return u32::from(*value),
                Some(&ByteNode::Branch(right)) => at = if r.bit() { right } else { at + 1 },
                None => return 0,
            }
        }
    }
}

fn read_byte_node(
    r: &mut BitReader<'_>,
    nodes: &mut Vec<ByteNode>,
    leaves: &mut usize,
    depth: u32,
) -> Result<(), &'static str> {
    if depth > BYTE_TREE_MAX_DEPTH {
        return Err("byte tree too deep");
    }
    if r.bit() {
        let at = nodes.len();
        nodes.push(ByteNode::Branch(0));
        read_byte_node(r, nodes, leaves, depth + 1)?;
        let right = nodes.len();
        if let Some(node) = nodes.get_mut(at) {
            *node = ByteNode::Branch(right);
        }
        read_byte_node(r, nodes, leaves, depth + 1)
    } else {
        if *leaves >= 256 {
            return Err("byte tree has more than 256 leaves");
        }
        if r.bits_left() < 8 {
            return Err("byte tree truncated");
        }
        let [value, ..] = r.bits(8).to_le_bytes();
        nodes.push(ByteNode::Leaf(value));
        *leaves += 1;
        Ok(())
    }
}

/// A 16-bit code tree, flattened in depth-first order (`FFmpeg`'s `recode` tables), plus the
/// positions of its three "recent value" slots.
#[derive(Debug, Clone)]
pub(crate) struct CodeTable {
    values: Vec<u32>,
    last: [usize; 3],
}

struct CodeTreeReader<'t> {
    low: &'t ByteTree,
    high: &'t ByteTree,
    escapes: [u32; 3],
    /// Maximum number of slots, from the size in the file header.
    capacity: usize,
    values: Vec<u32>,
    last: [Option<usize>; 3],
}

impl CodeTreeReader<'_> {
    /// Returns the number of slots the subtree occupies.
    fn read(&mut self, r: &mut BitReader<'_>, depth: u32) -> Result<u32, &'static str> {
        if depth > CODE_TREE_MAX_DEPTH {
            return Err("code tree too deep");
        }
        if self.values.len() >= self.capacity {
            return Err("code tree larger than its declared size");
        }
        if r.bits_left() <= 0 {
            return Err("code tree truncated");
        }
        if r.bit() {
            let at = self.values.len();
            self.values.push(0);
            let left = self.read(r, depth + 1)?;
            if let Some(slot) = self.values.get_mut(at) {
                *slot = NODE | left;
            }
            let right = self.read(r, depth + 1)?;
            Ok(left.saturating_add(1).saturating_add(right))
        } else {
            let low = self.low.decode(r);
            let high = self.high.decode(r);
            let mut value = low | high << 8;
            if let Some(k) = self.escapes.iter().position(|&e| e == value) {
                if let Some(last) = self.last.get_mut(k) {
                    *last = Some(self.values.len());
                }
                value = 0;
            }
            self.values.push(value);
            Ok(1)
        }
    }
}

impl CodeTable {
    /// The table used when the stream omits a tree: every code is 0 and reads no bits.
    fn skipped() -> Self {
        Self { values: vec![0, 0], last: [1, 1, 1] }
    }

    /// Reads one tree; `size` is its size field from the file header.
    fn read(r: &mut BitReader<'_>, size: u32) -> Result<Self, &'static str> {
        if size >= u32::MAX >> 4 {
            return Err("code tree size too large");
        }
        let low = ByteTree::read(r)?;
        let high = ByteTree::read(r)?;
        let escapes = [r.bits(16), r.bits(16), r.bits(16)];
        let capacity = usize::try_from((size + 3) >> 2).unwrap_or(usize::MAX);
        let mut reader = CodeTreeReader {
            low: &low,
            high: &high,
            escapes,
            capacity,
            values: Vec::new(),
            last: [None; 3],
        };
        reader.read(r, 0)?;
        r.bit(); // terminator
        let mut values = reader.values;
        let last = reader.last.map(|slot| {
            slot.unwrap_or_else(|| {
                values.push(0);
                values.len() - 1
            })
        });
        Ok(Self { values, last })
    }

    /// Clears the recent-value slots; done at the start of every frame.
    pub(crate) fn reset_last(&mut self) {
        for &slot in &self.last {
            if let Some(value) = self.values.get_mut(slot) {
                *value = 0;
            }
        }
    }

    fn get(&self, at: usize) -> u32 {
        self.values.get(at).copied().unwrap_or(0)
    }

    fn set(&mut self, at: usize, value: u32) {
        if let Some(slot) = self.values.get_mut(at) {
            *slot = value;
        }
    }

    /// Decodes one code and updates the recent-value slots; [`INVALID`] if the input runs out.
    pub(crate) fn get_code(&mut self, r: &mut BitReader<'_>) -> i32 {
        let mut at = 0usize;
        let value = loop {
            let Some(&value) = self.values.get(at) else { return INVALID };
            if value & NODE == 0 {
                break value;
            }
            if !r.has_bits() {
                return INVALID;
            }
            if r.bit() {
                at = at.saturating_add(usize::try_from(value & !NODE).unwrap_or(usize::MAX));
            }
            at = at.saturating_add(1);
        };
        let [l0, l1, l2] = self.last;
        if value != self.get(l0) {
            self.set(l2, self.get(l1));
            self.set(l1, self.get(l0));
            self.set(l0, value);
        }
        // Leaves are at most 16 bits.
        i32::try_from(value).unwrap_or(INVALID)
    }
}

/// The four trees from the file header.
#[derive(Debug, Clone)]
pub(crate) struct Trees {
    /// Two-colour block bitmaps.
    pub(crate) mmap: CodeTable,
    /// Two-colour block colour pairs.
    pub(crate) mclr: CodeTable,
    /// Full block pixel pairs.
    pub(crate) full: CodeTable,
    /// Block types and run lengths.
    pub(crate) kind: CodeTable,
}

impl Trees {
    /// Reads the trees that follow the frame table; `sizes` are the header's `MMap`, `MClr`, `Full`
    /// and Type sizes.
    pub(crate) fn read(data: &[u8], sizes: [u32; 4]) -> Result<Self, &'static str> {
        if data.is_empty() {
            return Err("no Huffman trees");
        }
        let mut r = BitReader::new(data);
        let mut skipped = 0;
        let mut read = |r: &mut BitReader<'_>, size| {
            if r.bit() {
                CodeTable::read(r, size)
            } else {
                skipped += 1;
                Ok(CodeTable::skipped())
            }
        };
        let [mmap_size, mclr_size, full_size, type_size] = sizes;
        let mmap = read(&mut r, mmap_size)?;
        let mclr = read(&mut r, mclr_size)?;
        let full = read(&mut r, full_size)?;
        let kind = read(&mut r, type_size)?;
        if skipped == 4 {
            return Err("all four Huffman trees are missing");
        }
        if r.bits_left() < 0 {
            return Err("Huffman trees truncated");
        }
        Ok(Self { mmap, mclr, full, kind })
    }

    pub(crate) fn reset_last(&mut self) {
        for table in [&mut self.mmap, &mut self.mclr, &mut self.full, &mut self.kind] {
            table.reset_last();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes bits LSB-first, the order [`BitReader`] reads them.
    #[derive(Default)]
    struct BitWriter {
        bytes: Vec<u8>,
        len: usize,
    }

    impl BitWriter {
        fn bit(&mut self, bit: bool) -> &mut Self {
            if self.len.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if bit {
                *self.bytes.last_mut().unwrap() |= 1 << (self.len % 8);
            }
            self.len += 1;
            self
        }

        fn bits(&mut self, value: u32, n: u32) -> &mut Self {
            for i in 0..n {
                self.bit(value >> i & 1 != 0);
            }
            self
        }
    }

    #[test]
    fn byte_tree_decodes_left_zero_right_one() {
        // Branch(Leaf 7, Branch(Leaf 8, Leaf 9)), terminator.
        let mut w = BitWriter::default();
        w.bit(true).bit(true).bit(false).bits(7, 8).bit(true).bit(false).bits(8, 8);
        w.bit(false).bits(9, 8).bit(false);
        // Codes to decode: "0" -> 7, "11" -> 9, "10" -> 8.
        w.bit(false).bit(true).bit(true).bit(true).bit(false);
        let mut r = BitReader::new(&w.bytes);
        let tree = ByteTree::read(&mut r).unwrap();
        assert_eq!(tree.decode(&mut r), 7);
        assert_eq!(tree.decode(&mut r), 9);
        assert_eq!(tree.decode(&mut r), 8);
    }

    #[test]
    fn code_table_with_escape_and_recent_values() {
        let mut w = BitWriter::default();
        // Low byte tree: Branch(Leaf 5, Leaf 6). High byte tree: absent.
        w.bit(true).bit(true).bit(false).bits(5, 8).bit(false).bits(6, 8).bit(false);
        w.bit(false);
        // Escapes: 5 (marks recent slot 0), 0x100, 0x200.
        w.bits(5, 16).bits(0x100, 16).bits(0x200, 16);
        // Code tree: Branch(Leaf "0" = 5 = escape, Leaf "1" = 6), terminator.
        w.bit(true).bit(false).bit(false).bit(false).bit(true).bit(false);
        // Codes: "1" -> 6, "0" -> recent slot 0, which now holds 6.
        w.bit(true).bit(false);
        let mut r = BitReader::new(&w.bytes);
        let mut table = CodeTable::read(&mut r, 64).unwrap();
        assert_eq!(table.values, [NODE | 1, 0, 6, 0, 0]);
        assert_eq!(table.last, [1, 3, 4]);
        table.reset_last();
        assert_eq!(table.get_code(&mut r), 6);
        assert_eq!(table.get_code(&mut r), 6);
        while r.has_bits() {
            r.bit();
        }
        assert_eq!(table.get_code(&mut r), INVALID, "input exhausted");
    }

    #[test]
    fn rejects_oversized_and_deep_trees() {
        let mut w = BitWriter::default();
        w.bit(false).bit(false).bits(0, 16).bits(0, 16).bits(0, 16);
        for _ in 0..10 {
            w.bit(true);
        }
        let mut r = BitReader::new(&w.bytes);
        CodeTable::read(&mut r, 8).unwrap_err(); // capacity: 2 slots
        let deep = vec![0xFF; 64];
        ByteTree::read(&mut BitReader::new(&deep)).unwrap_err();
        Trees::read(&[0], [0; 4]).unwrap_err(); // all trees skipped
    }
}

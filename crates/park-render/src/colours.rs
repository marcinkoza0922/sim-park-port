//! Visitor colour substitution (`park-rendering.md` §9), including the BEAUREGARD cheat and
//! its leftovers: the substitution table is global, only the listed entries are ever written,
//! so index 119 keeps the last visitor's skin in cheat mode and index 116 stays purple once
//! the cheat has been used.

use park_sim::ColourSet;

/// The nine substitutable indices in the art: shirt (3), trousers (2), hair, skin (3).
pub const SUBSTITUTED: [u8; 9] = [144, 142, 140, 210, 244, 57, 115, 117, 119];

/// The cheat's entries: note 116 instead of 119.
pub const CHEAT: [(u8, u8); 9] = [
    (144, 237),
    (142, 238),
    (140, 239),
    (210, 240),
    (244, 241),
    (57, 211),
    (115, 243),
    (116, 244),
    (117, 245),
];

const SHIRTS: [[u8; 3]; 4] = [[144, 142, 140], [149, 147, 146], [74, 71, 80], [214, 211, 209]];
const TROUSERS: [[u8; 2]; 6] = [[244, 242], [68, 66], [236, 238], [52, 55], [61, 60], [100, 101]];
const HAIR: [u8; 3] = [55, 102, 35];
const SKIN: [[u8; 3]; 3] = [[115, 117, 119], [118, 119, 101], [130, 132, 133]];

/// The nine colours of set `n` = 18 *a* + 3 *b* + *c*, in [`SUBSTITUTED`] order. Sets past
/// 65 wrap.
pub fn set_colours(set: ColourSet) -> [u8; 9] {
    let n = usize::from(set.0 % ColourSet::COUNT);
    let (a, b, c) = (n / 18, (n / 3) % 6, n % 3);
    let shirt = SHIRTS.get(a).copied().unwrap_or(SHIRTS[0]);
    let trousers = TROUSERS.get(b).copied().unwrap_or(TROUSERS[0]);
    let hair = HAIR.get(c).copied().unwrap_or(HAIR[0]);
    let skin = SKIN.get(c).copied().unwrap_or(SKIN[0]);
    [shirt[0], shirt[1], shirt[2], trousers[0], trousers[1], hair, skin[0], skin[1], skin[2]]
}

/// What a sprite's colours go through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Remap {
    /// Drawn as stored.
    None,
    /// A visitor or an in-use frame: write the set's colours (or the cheat's when
    /// `cheat` is on) into the table, then draw through it.
    Visitor { set: ColourSet, cheat: bool },
}

/// The global substitution table, as persistent as the original's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColourTable {
    table: [u8; 256],
}

impl Default for ColourTable {
    fn default() -> Self {
        let mut table = [0; 256];
        for (i, slot) in table.iter_mut().enumerate() {
            *slot = u8::try_from(i).unwrap_or(0);
        }
        Self { table }
    }
}

impl ColourTable {
    /// Writes the entries for `remap` and returns the table to draw with, `None` for
    /// [`Remap::None`].
    pub fn prepare(&mut self, remap: Remap) -> Option<&[u8; 256]> {
        match remap {
            Remap::None => return None,
            Remap::Visitor { cheat: true, .. } => self.write(CHEAT),
            Remap::Visitor { set, cheat: false } => {
                self.write(SUBSTITUTED.into_iter().zip(set_colours(set)));
            }
        }
        Some(&self.table)
    }

    fn write(&mut self, entries: impl IntoIterator<Item = (u8, u8)>) {
        for (from, to) in entries {
            if let Some(slot) = self.table.get_mut(usize::from(from)) {
                *slot = to;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_decompose_into_families() {
        assert_eq!(set_colours(ColourSet(0)), [144, 142, 140, 244, 242, 55, 115, 117, 119]);
        // 18·1 + 3·2 + 1 = 25: shirt family 1, trousers 2, hair and skin 1.
        assert_eq!(set_colours(ColourSet(25)), [149, 147, 146, 236, 238, 102, 118, 119, 101]);
        // The last set, 65 = 18·3 + 3·3 + 2.
        assert_eq!(set_colours(ColourSet(65)), [214, 211, 209, 52, 55, 35, 130, 132, 133]);
    }

    #[test]
    fn cheat_leftovers_persist() {
        let mut t = ColourTable::default();
        let set = ColourSet(25);
        let table = *t.prepare(Remap::Visitor { set, cheat: false }).unwrap();
        assert_eq!((table[144], table[119], table[116]), (149, 101, 116));
        let table = *t.prepare(Remap::Visitor { set, cheat: true }).unwrap();
        // 119 keeps the last visitor's skin; 116 turns purple.
        assert_eq!((table[144], table[119], table[116]), (237, 101, 244));
        let table = *t.prepare(Remap::Visitor { set: ColourSet(0), cheat: false }).unwrap();
        assert_eq!((table[144], table[119], table[116]), (144, 119, 244));
        assert!(t.prepare(Remap::None).is_none());
        assert_eq!(table[3], 3);
    }
}

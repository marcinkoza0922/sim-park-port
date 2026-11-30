//! `.SPD` resource archives: an index of typed groups of entries. Spec: `docs/formats/spd.md`.

mod builder;

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

pub use builder::Builder;

use crate::reader::{Reader, to_usize};
use crate::{Error, Result};

/// The value that ends the index, in place of a group's type.
pub const END_MARKER: u32 = 11;

const INDEX: &str = "SPD index";

/// A group's resource type. See `docs/formats/spd.md` for what each holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResourceType(pub u32);

impl ResourceType {
    pub const SPRITE: Self = Self(0);
    pub const ANIMATION: Self = Self(1);
    pub const CALL_TEXT: Self = Self(2);
    pub const OBJECT_TABLE: Self = Self(3);
    pub const PALETTE: Self = Self(4);
    pub const SOUND: Self = Self(5);
    pub const ENCYCLOPEDIA: Self = Self(6);
    pub const EMAIL: Self = Self(7);
    pub const RIZZO_MOUTH: Self = Self(8);
    pub const RIZZO_GESTURE: Self = Self(9);
    pub const RIZZO_VOICE: Self = Self(10);

    /// A short lowercase name for known types (used in tool output and file names).
    pub fn name(self) -> Option<&'static str> {
        Some(match self {
            Self::SPRITE => "sprite",
            Self::ANIMATION => "animation",
            Self::CALL_TEXT => "call-text",
            Self::OBJECT_TABLE => "object-table",
            Self::PALETTE => "palette",
            Self::SOUND => "sound",
            Self::ENCYCLOPEDIA => "encyclopedia",
            Self::EMAIL => "email",
            Self::RIZZO_MOUTH => "rizzo-mouth",
            Self::RIZZO_GESTURE => "rizzo-gesture",
            Self::RIZZO_VOICE => "rizzo-voice",
            _ => return None,
        })
    }

    /// Whether entries of this type are Windows-1252 text.
    pub fn is_text(self) -> bool {
        matches!(
            self,
            Self::ANIMATION
                | Self::CALL_TEXT
                | Self::ENCYCLOPEDIA
                | Self::EMAIL
                | Self::RIZZO_MOUTH
                | Self::RIZZO_GESTURE
        )
    }
}

impl fmt::Display for ResourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.name() {
            Some(name) => f.write_str(name),
            None => write!(f, "type-{}", self.0),
        }
    }
}

/// One slot in a group. Empty slots (size 0) keep later entries at their index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    offset: u32,
    size: u32,
}

impl Entry {
    pub fn offset(self) -> u32 {
        self.offset
    }

    pub fn size(self) -> u32 {
        self.size
    }

    pub fn is_empty(self) -> bool {
        self.size == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub kind: ResourceType,
    pub id: u32,
    pub entries: Vec<Entry>,
}

/// A parsed archive holding its whole file in memory.
pub struct Archive {
    data: Vec<u8>,
    groups: Vec<Group>,
    by_key: BTreeMap<(ResourceType, u32), usize>,
    index_len: usize,
}

impl fmt::Debug for Archive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Archive")
            .field("len", &self.data.len())
            .field("groups", &self.groups.len())
            .field("index_len", &self.index_len)
            .finish_non_exhaustive()
    }
}

impl Archive {
    pub fn open(path: &Path) -> Result<Self> {
        let data =
            std::fs::read(path).map_err(|source| Error::Io { path: path.to_owned(), source })?;
        Self::parse(data)
    }

    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let (groups, index_len) = parse_index(&data)?;
        let mut by_key = BTreeMap::new();
        for (i, group) in groups.iter().enumerate() {
            if by_key.insert((group.kind, group.id), i).is_some() {
                return Err(Error::invalid(
                    INDEX,
                    format!("duplicate group {} {}", group.kind, group.id),
                ));
            }
        }
        Ok(Self { data, groups, by_key, index_len })
    }

    /// Groups in index order.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn group(&self, kind: ResourceType, id: u32) -> Option<&Group> {
        self.by_key.get(&(kind, id)).and_then(|&i| self.groups.get(i))
    }

    /// The data of an entry from this archive (empty for an empty slot).
    pub fn bytes(&self, entry: Entry) -> &[u8] {
        let start = to_usize(entry.offset);
        let end = start.saturating_add(to_usize(entry.size));
        self.data.get(start..end).unwrap_or_default()
    }

    /// The data of entry `index` of group (`kind`, `id`), or `None` if it's missing or empty.
    pub fn get(&self, kind: ResourceType, id: u32, index: usize) -> Option<&[u8]> {
        let entry = *self.group(kind, id)?.entries.get(index)?;
        (!entry.is_empty()).then(|| self.bytes(entry))
    }

    /// All non-empty entries with their group and index, in index order.
    pub fn entries(&self) -> impl Iterator<Item = (&Group, usize, &[u8])> {
        self.groups.iter().flat_map(move |g| {
            g.entries
                .iter()
                .enumerate()
                .filter(|(_, e)| !e.is_empty())
                .map(move |(i, &e)| (g, i, self.bytes(e)))
        })
    }

    /// Size in bytes of the index, including the end marker.
    pub fn index_len(&self) -> usize {
        self.index_len
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

fn parse_index(data: &[u8]) -> Result<(Vec<Group>, usize)> {
    let mut r = Reader::new(data, INDEX);
    let mut groups = Vec::new();
    loop {
        let kind = r.u32()?;
        if kind == END_MARKER {
            break;
        }
        if kind > END_MARKER {
            return Err(r.error(format!("unknown group type {kind} at offset {}", r.pos() - 4)));
        }
        let id = r.u32()?;
        let count = to_usize(r.u32()?);
        if count > r.remaining() / 12 {
            return Err(r.error(format!("group {kind} {id} claims {count} entries")));
        }
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let offset = r.u32()?;
            let size = r.u32()?;
            let reserved = r.u32()?;
            if reserved != 0 {
                return Err(r.error(format!("group {kind} {id}: entry field 3 is {reserved}")));
            }
            entries.push(Entry { offset, size });
        }
        groups.push(Group { kind: ResourceType(kind), id, entries });
    }
    let index_len = r.pos();
    for group in &groups {
        for entry in group.entries.iter().filter(|e| !e.is_empty()) {
            let start = to_usize(entry.offset);
            let end = start.checked_add(to_usize(entry.size));
            if start < index_len || end.is_none_or(|end| end > data.len()) {
                return Err(Error::invalid(
                    INDEX,
                    format!(
                        "group {} {}: entry at {start} (+{}) lies outside the data area",
                        group.kind, group.id, entry.size
                    ),
                ));
            }
        }
    }
    Ok((groups, index_len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut b = Builder::new();
        b.group(ResourceType::SPRITE, 100, vec![Some(b"abc".to_vec()), None, Some(b"de".to_vec())]);
        b.group(ResourceType::PALETTE, 0, vec![Some(vec![7; 768])]);
        b.build()
    }

    #[test]
    fn round_trips_groups_and_empty_slots() {
        let a = Archive::parse(sample()).unwrap();
        assert_eq!(a.groups().len(), 2);
        assert_eq!(a.get(ResourceType::SPRITE, 100, 0), Some(&b"abc"[..]));
        assert_eq!(a.get(ResourceType::SPRITE, 100, 1), None);
        assert_eq!(a.get(ResourceType::SPRITE, 100, 2), Some(&b"de"[..]));
        assert_eq!(a.get(ResourceType::PALETTE, 0, 0).map(<[u8]>::len), Some(768));
        assert_eq!(a.entries().count(), 3);
        assert_eq!(a.index_len(), 12 + 3 * 12 + 12 + 12 + 4);
    }

    #[test]
    fn rejects_missing_end_marker() {
        let data = [0u8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];
        assert!(matches!(Archive::parse(data.to_vec()), Err(Error::Truncated { .. })));
    }

    #[test]
    fn rejects_entries_outside_data_area() {
        let mut data = sample();
        // First entry's offset: point it into the index.
        data[12..16].copy_from_slice(&4u32.to_le_bytes());
        assert!(matches!(Archive::parse(data.clone()), Err(Error::Invalid { .. })));
        // ...and past the end of the file.
        data[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(Archive::parse(data), Err(Error::Invalid { .. })));
    }

    #[test]
    fn rejects_unknown_types_huge_counts_and_duplicates() {
        let mut data = sample();
        data[0..4].copy_from_slice(&12u32.to_le_bytes());
        Archive::parse(data).unwrap_err();

        let mut data = sample();
        data[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        Archive::parse(data).unwrap_err();

        let mut b = Builder::new();
        b.group(ResourceType::SOUND, 1, vec![]);
        b.group(ResourceType::SOUND, 1, vec![]);
        Archive::parse(b.build()).unwrap_err();
    }
}

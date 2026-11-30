//! Flat resource IDs across archives: group *G* with *n* entries holds IDs *G* … *G* + *n* − 1.

use std::collections::BTreeMap;

use park_formats::spd::{Archive, ResourceType};

/// Where each group of each resource type lives. Groups of one type never overlap within or
/// across archives in the retail data; if they did, the group with the highest ID not above
/// the requested one would win.
#[derive(Debug, Clone, Default)]
pub struct FlatIndex {
    /// (type, group ID) → (archive position, entry count).
    groups: BTreeMap<(ResourceType, u32), (usize, usize)>,
}

impl FlatIndex {
    pub fn new(archives: &[Archive]) -> Self {
        let mut groups = BTreeMap::new();
        for (a, archive) in archives.iter().enumerate() {
            for group in archive.groups() {
                groups.insert((group.kind, group.id), (a, group.entries.len()));
            }
        }
        Self { groups }
    }

    /// (archive position, group ID, entry index) of flat ID `id`, if a slot exists for it.
    pub fn locate(&self, kind: ResourceType, id: u32) -> Option<(usize, u32, usize)> {
        let (&(k, group), &(archive, len)) = self.groups.range(..=(kind, id)).next_back()?;
        if k != kind {
            return None;
        }
        let index = usize::try_from(id.checked_sub(group)?).ok()?;
        (index < len).then_some((archive, group, index))
    }

    /// The bytes of a non-empty slot.
    pub fn get<'a>(
        &self,
        archives: &'a [Archive],
        kind: ResourceType,
        id: u32,
    ) -> Option<&'a [u8]> {
        let (archive, group, index) = self.locate(kind, id)?;
        archives.get(archive)?.get(kind, group, index)
    }

    /// Every flat ID that has a slot (possibly empty) of resource type `kind`, ascending.
    pub fn ids(&self, kind: ResourceType) -> impl Iterator<Item = u32> + '_ {
        self.groups.range((kind, 0)..=(kind, u32::MAX)).flat_map(|(&(_, group), &(_, len))| {
            (0..u32::try_from(len).unwrap_or(0)).map(move |i| group + i)
        })
    }
}

#[cfg(test)]
mod tests {
    use park_formats::spd::Builder;

    use super::*;

    fn archive(groups: &[(u32, usize)]) -> Archive {
        let mut b = Builder::new();
        for &(id, n) in groups {
            let entries = (0..n).map(|i| Some(vec![u8::try_from(i).unwrap() + 1])).collect();
            b.group(ResourceType::SPRITE, id, entries);
        }
        Archive::parse(b.build()).unwrap()
    }

    #[test]
    fn flat_ids_resolve_to_group_and_entry() {
        let archives = [archive(&[(3000, 2), (3020, 16)]), archive(&[(300, 3)])];
        let index = FlatIndex::new(&archives);
        assert_eq!(index.locate(ResourceType::SPRITE, 3001), Some((0, 3000, 1)));
        assert_eq!(index.locate(ResourceType::SPRITE, 3002), None);
        assert_eq!(index.locate(ResourceType::SPRITE, 3035), Some((0, 3020, 15)));
        assert_eq!(index.locate(ResourceType::SPRITE, 302), Some((1, 300, 2)));
        assert_eq!(index.locate(ResourceType::SOUND, 302), None);
        assert_eq!(index.get(&archives, ResourceType::SPRITE, 3021), Some(&[2][..]));
        assert_eq!(index.ids(ResourceType::SPRITE).count(), 21);
    }
}

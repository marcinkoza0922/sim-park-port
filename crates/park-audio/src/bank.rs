//! Sounds in an `.SPD` archive, addressed by the game's sound numbers.

use std::collections::BTreeMap;
use std::fmt;

use park_formats::spd::{Archive, ResourceType};

use crate::sound::{Sound, SoundError};

/// The sounds of one resource type in an archive, decoded on first use and cached.
///
/// The game addresses a sound by a single number: group ID + entry index
/// (`docs/research/behaviour/interface.md`, Sounds), e.g. `SOUNDZ.SPD` sound 4003 is group 4000,
/// entry 3. A number belongs to the group with the highest ID not above it.
pub struct SoundBank {
    archive: Archive,
    kind: ResourceType,
    cache: BTreeMap<u32, Sound>,
}

impl fmt::Debug for SoundBank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoundBank")
            .field("archive", &self.archive)
            .field("kind", &self.kind)
            .field("cached", &self.cache.len())
            .finish()
    }
}

impl SoundBank {
    /// Sounds of type `kind`: [`ResourceType::SOUND`] (effects, Rizzo's crowd lines) or
    /// [`ResourceType::RIZZO_VOICE`].
    pub fn new(archive: Archive, kind: ResourceType) -> Self {
        Self { archive, kind, cache: BTreeMap::new() }
    }

    pub fn archive(&self) -> &Archive {
        &self.archive
    }

    pub fn kind(&self) -> ResourceType {
        self.kind
    }

    /// The group ID and entry index of sound `number`, if its slot exists (it may be empty).
    pub fn locate(&self, number: u32) -> Option<(u32, usize)> {
        let group = self
            .archive
            .groups()
            .iter()
            .filter(|g| g.kind == self.kind && g.id <= number)
            .max_by_key(|g| g.id)?;
        let index = usize::try_from(number - group.id).ok()?;
        (index < group.entries.len()).then_some((group.id, index))
    }

    /// The raw DWD bytes of sound `number`; `None` if it's missing or an empty slot.
    pub fn bytes(&self, number: u32) -> Option<&[u8]> {
        let (group, index) = self.locate(number)?;
        self.archive.get(self.kind, group, index)
    }

    /// Every sound number with data, in ascending order.
    pub fn numbers(&self) -> Vec<u32> {
        let mut numbers: Vec<u32> = self
            .archive
            .entries()
            .filter(|(group, _, _)| group.kind == self.kind)
            .filter_map(|(group, index, _)| {
                let n = group.id.checked_add(u32::try_from(index).ok()?)?;
                // Skip entries shadowed by a later group whose ID range overlaps.
                (self.locate(n) == Some((group.id, index))).then_some(n)
            })
            .collect();
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    }

    /// Sound `number`, decoded (and cached). `Ok(None)` if there is no such sound.
    pub fn sound(&mut self, number: u32) -> Result<Option<Sound>, SoundError> {
        if let Some(sound) = self.cache.get(&number) {
            return Ok(Some(sound.clone()));
        }
        let Some(bytes) = self.bytes(number) else { return Ok(None) };
        let sound = Sound::parse_dwd(bytes)?;
        self.cache.insert(number, sound.clone());
        Ok(Some(sound))
    }

    /// Forgets decoded sounds (voices still playing keep theirs).
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }
}

#[cfg(test)]
mod tests {
    use park_formats::spd::Builder;

    use super::*;
    use crate::music::tests::dwd_file;

    #[test]
    fn numbers_are_group_plus_index() {
        let mut b = Builder::new();
        let sounds = vec![Some(dwd_file(22_050, &[1])), None, Some(dwd_file(11_025, &[2]))];
        b.group(ResourceType::SOUND, 4000, sounds);
        b.group(ResourceType::SOUND, 20001, vec![Some(dwd_file(22_050, &[3, 4]))]);
        b.group(ResourceType::RIZZO_VOICE, 4002, vec![Some(dwd_file(22_050, &[5]))]);
        let mut bank = SoundBank::new(Archive::parse(b.build()).unwrap(), ResourceType::SOUND);
        assert_eq!(bank.locate(4002), Some((4000, 2)));
        assert_eq!(bank.locate(4003), None);
        assert_eq!(bank.locate(3999), None);
        assert_eq!(bank.locate(20001), Some((20001, 0)));
        assert_eq!(bank.numbers(), [4000, 4002, 20001]);
        assert!(bank.bytes(4001).is_none());
        let sound = bank.sound(4002).unwrap().unwrap();
        assert_eq!((sound.rate(), sound.samples()), (11_025, &[512][..]));
        assert!(bank.sound(4002).unwrap().unwrap().ptr_eq(&sound));
        assert!(bank.sound(4001).unwrap().is_none());
    }
}

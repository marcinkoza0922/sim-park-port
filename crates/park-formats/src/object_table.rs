//! The object table: one record per object type (plants, animals, people stuff and specials),
//! `SIMPARK.SPD` type 3, group 1. Spec: `docs/formats/object-table.md`; field meanings from
//! the behaviour spec `docs/research/behaviour/objects.md`.
//!
//! Offsets in field docs (`+14`) are from the start of the record body, right after the name.

mod body;
mod ids;

use crate::reader::Reader;
use crate::spd::{Archive, ResourceType};
use crate::{Error, Result, text};

pub use body::{Animal, Body, Growth, Natural, Structure};
pub use ids::{food_group, rainfall, resource, terrain};

/// The table's group ID in `SIMPARK.SPD`.
pub const GROUP_ID: u32 = 1;

const WHAT: &str = "object record";

/// A type number: the record's position in the table plus one. Other resources are found by
/// fixed numbering from it (see [`resource`]).
pub type ObjectId = u16;

/// The seven card-strip categories, from the low seven bits of the category byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Tree,
    Shrub,
    GrassOrFlower,
    /// People Stuff and the other structures (paths, terrain items, garbage, fire, awards).
    PeopleStuff,
    Mammal,
    Bird,
    ReptileOrAmphibian,
}

impl Category {
    pub const ALL: [Self; 7] = [
        Self::Tree,
        Self::Shrub,
        Self::GrassOrFlower,
        Self::PeopleStuff,
        Self::Mammal,
        Self::Bird,
        Self::ReptileOrAmphibian,
    ];

    /// Bit 7 of the category byte: the type flies.
    pub const FLIES: u8 = 0x80;

    /// The category's bit in the category byte.
    pub fn bit(self) -> u8 {
        match self {
            Self::Tree => 0x01,
            Self::Shrub => 0x02,
            Self::GrassOrFlower => 0x04,
            Self::PeopleStuff => 0x08,
            Self::Mammal => 0x10,
            Self::Bird => 0x20,
            Self::ReptileOrAmphibian => 0x40,
        }
    }

    /// The category whose bit is the only one set among the low seven bits of `byte`.
    pub fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|c| byte & !Self::FLIES == c.bit())
    }

    /// A short lowercase name for tool output.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tree => "tree",
            Self::Shrub => "shrub",
            Self::GrassOrFlower => "flower",
            Self::PeopleStuff => "people",
            Self::Mammal => "mammal",
            Self::Bird => "bird",
            Self::ReptileOrAmphibian => "reptile",
        }
    }

    pub fn is_plant(self) -> bool {
        matches!(self, Self::Tree | Self::Shrub | Self::GrassOrFlower)
    }

    pub fn is_animal(self) -> bool {
        matches!(self, Self::Mammal | Self::Bird | Self::ReptileOrAmphibian)
    }
}

/// The header word after the type number: what special behaviour, if any, the type has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpecialKind {
    Ordinary,
    DirtPath,
    GarbageDump,
    Fire,
    Kudzu,
    AlienTile,
    /// The water form of a land species.
    WaterForm,
    /// The Water terrain tool.
    Water,
    Garbage,
    Award,
    UberGarbage,
    JumpingFish,
    /// A value not seen in the shipped data.
    Other(u16),
}

impl SpecialKind {
    pub fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::Ordinary,
            1 => Self::DirtPath,
            2 => Self::GarbageDump,
            3 => Self::Fire,
            4 => Self::Kudzu,
            5 => Self::AlienTile,
            6 => Self::WaterForm,
            7 => Self::Water,
            8 => Self::Garbage,
            9 => Self::Award,
            10 => Self::UberGarbage,
            11 => Self::JumpingFish,
            other => Self::Other(other),
        }
    }
}

/// The ten body bytes every record starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Common {
    /// +0: one [`Category`] bit, plus [`Category::FLIES`].
    pub category_byte: u8,
    /// +1: terrain levels the type may stand on (see [`terrain`]).
    pub terrain_mask: u8,
    /// +2: purchase price in dollars.
    pub price: u16,
    /// +4: maximum age in weeks before old-age death becomes possible.
    pub lifespan: u16,
    /// +6: size of most weekly health changes; also the food an individual is worth.
    pub vigor: u8,
    /// +7: always 0, never read by the game.
    pub unused_07: u8,
    /// +8: food an animal needs per week.
    pub appetite: u8,
    /// +9: health cap and starting health.
    pub max_health: u8,
}

impl Common {
    pub(crate) const LEN: usize = 10;

    fn read(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            category_byte: r.u8()?,
            terrain_mask: r.u8()?,
            price: r.u16()?,
            lifespan: r.u16()?,
            vigor: r.u8()?,
            unused_07: r.u8()?,
            appetite: r.u8()?,
            max_health: r.u8()?,
        })
    }
}

/// One object record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectRecord {
    /// The type number stored in the record (always equal to its position plus one).
    pub id: ObjectId,
    /// Raw special kind; see [`Self::special_kind`].
    pub kind: u16,
    pub name: String,
    /// From the low seven bits of [`Common::category_byte`].
    pub category: Category,
    pub common: Common,
    pub body: Body,
}

impl ObjectRecord {
    /// Parses one table entry. The body layout follows from the category.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader::new(bytes, WHAT);
        let id = r.u16()?;
        let kind = r.u16()?;
        let name_len = r.u8()?;
        let name = text::decode(r.bytes(usize::from(name_len))?);
        let body_len = r.remaining();
        let common = Common::read(&mut r)?;
        let category = Category::from_byte(common.category_byte).ok_or_else(|| {
            r.error(format!("object {id}: category byte {:#04x}", common.category_byte))
        })?;
        let body = Body::read(&mut r, category, body_len)
            .map_err(|e| Error::invalid(WHAT, format!("object {id} ({name}): {e}")))?;
        Ok(Self { id, kind, name, category, common, body })
    }

    pub fn special_kind(&self) -> SpecialKind {
        SpecialKind::from_raw(self.kind)
    }

    pub fn flies(&self) -> bool {
        self.common.category_byte & Category::FLIES != 0
    }

    pub fn price(&self) -> u16 {
        self.common.price
    }

    /// Whether the type may stand on terrain `level` (one of the [`terrain`] bits).
    pub fn accepts_terrain(&self, level: u8) -> bool {
        self.common.terrain_mask & level != 0
    }
}

/// All records, in table order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectTable {
    records: Vec<ObjectRecord>,
}

impl ObjectTable {
    /// Parses the group's entries in slot order. Every slot must be filled and hold the record
    /// whose type number is its position plus one.
    pub fn parse<'a>(entries: impl IntoIterator<Item = &'a [u8]>) -> Result<Self> {
        let mut records = Vec::new();
        for (index, bytes) in entries.into_iter().enumerate() {
            let expected = u16::try_from(index + 1)
                .map_err(|e| Error::invalid("object table", format!("too many records: {e}")))?;
            if bytes.is_empty() {
                return Err(Error::invalid("object table", format!("slot {index} is empty")));
            }
            let record = ObjectRecord::parse(bytes)?;
            if record.id != expected {
                return Err(Error::invalid(
                    "object table",
                    format!("slot {index} holds object {}, expected {expected}", record.id),
                ));
            }
            records.push(record);
        }
        Ok(Self { records })
    }

    /// Reads the table from the main archive (type 3, group 1).
    pub fn from_archive(archive: &Archive) -> Result<Self> {
        let group = archive
            .group(ResourceType::OBJECT_TABLE, GROUP_ID)
            .ok_or_else(|| Error::invalid("object table", "no type 3 group 1 in the archive"))?;
        Self::parse(group.entries.iter().map(|&entry| archive.bytes(entry)))
    }

    pub fn records(&self) -> &[ObjectRecord] {
        &self.records
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn get(&self, id: ObjectId) -> Option<&ObjectRecord> {
        self.records.get(usize::from(id).checked_sub(1)?)
    }

    /// Resolves a type-number field (offspring, attracts, next stage). 0 and numbers with no
    /// record give `None`, as in the game.
    pub fn resolve(&self, number: u32) -> Option<&ObjectRecord> {
        self.get(ObjectId::try_from(number).ok()?)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::spd::Builder;

    pub(crate) fn record(id: u16, kind: u16, name: &str, body: &[u8]) -> Vec<u8> {
        let mut out = id.to_le_bytes().to_vec();
        out.extend_from_slice(&kind.to_le_bytes());
        out.push(u8::try_from(name.len()).unwrap());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body);
        out
    }

    /// The common block with the given category byte and price.
    pub(crate) fn common(category: u8, price: u16) -> Vec<u8> {
        let mut out = vec![category, 1];
        out.extend_from_slice(&price.to_le_bytes());
        out.extend_from_slice(&[0x80, 0x20, 3, 0, 1, 40]);
        out
    }

    fn shrub(id: u16, offspring: u32) -> Vec<u8> {
        let mut body = common(0x02, 40);
        body.extend_from_slice(&[0; 4]);
        body.extend_from_slice(&offspring.to_le_bytes());
        body.extend_from_slice(&[0; 11]);
        record(id, 0, "Bush", &body)
    }

    #[test]
    fn categories_round_trip_through_their_bits() {
        for c in Category::ALL {
            assert_eq!(Category::from_byte(c.bit()), Some(c));
            assert_eq!(Category::from_byte(c.bit() | Category::FLIES), Some(c));
        }
        for byte in [0, 0x03, 0x80, 0x18] {
            assert_eq!(Category::from_byte(byte), None);
        }
    }

    #[test]
    fn special_kinds_map_from_raw_values() {
        assert_eq!(SpecialKind::from_raw(0), SpecialKind::Ordinary);
        assert_eq!(SpecialKind::from_raw(7), SpecialKind::Water);
        assert_eq!(SpecialKind::from_raw(11), SpecialKind::JumpingFish);
        assert_eq!(SpecialKind::from_raw(12), SpecialKind::Other(12));
    }

    #[test]
    fn parses_header_name_and_common_fields() {
        let rec = ObjectRecord::parse(&record(7, 4, "Bush", &shrub(7, 7)[9..])).unwrap();
        assert_eq!((rec.id, rec.kind, rec.name.as_str()), (7, 4, "Bush"));
        assert_eq!((rec.category, rec.special_kind()), (Category::Shrub, SpecialKind::Kudzu));
        assert!(!rec.flies());
        assert_eq!(rec.price(), 40);
        assert!(rec.accepts_terrain(terrain::LAND) && !rec.accepts_terrain(terrain::DEEP));
        let c = rec.common;
        assert_eq!(
            (c.lifespan, c.vigor, c.unused_07, c.appetite, c.max_health),
            (0x2080, 3, 0, 1, 40)
        );
        assert!(matches!(rec.body, Body::Plant(n) if n.offspring == 7));
    }

    #[test]
    fn rejects_bad_records() {
        let good = shrub(1, 0);
        let mut bad_category = good.clone();
        bad_category[9] = 0x03; // two category bits
        let mut long = good.clone();
        long.push(0);
        let mut long_name = good.clone();
        long_name[4] = 200;
        for bytes in [bad_category, long, long_name, good[..good.len() - 1].to_vec(), vec![]] {
            ObjectRecord::parse(&bytes).unwrap_err();
        }
    }

    #[test]
    fn table_checks_ids_against_slots_and_resolves_numbers() {
        let (a, b) = (shrub(1, 2), shrub(2, 0));
        let table = ObjectTable::parse([a.as_slice(), b.as_slice()]).unwrap();
        assert_eq!(table.len(), 2);
        assert_eq!(table.get(2).map(|r| r.id), Some(2));
        assert!(table.get(0).is_none() && table.get(3).is_none());
        assert_eq!(table.resolve(2).map(|r| r.id), Some(2));
        assert!(table.resolve(0).is_none() && table.resolve(70_000).is_none());
        ObjectTable::parse([b.as_slice(), a.as_slice()]).unwrap_err();
        ObjectTable::parse([a.as_slice(), &[]]).unwrap_err();
    }

    #[test]
    fn reads_the_table_from_an_archive() {
        let mut builder = Builder::new();
        builder.group(ResourceType::OBJECT_TABLE, GROUP_ID, vec![Some(shrub(1, 0))]);
        let archive = Archive::parse(builder.build()).unwrap();
        assert_eq!(ObjectTable::from_archive(&archive).unwrap().len(), 1);
        let empty = Archive::parse(Builder::new().build()).unwrap();
        ObjectTable::from_archive(&empty).unwrap_err();
    }
}

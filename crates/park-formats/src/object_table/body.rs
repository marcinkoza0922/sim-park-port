//! The category-specific part of a record body, after the ten common bytes.

use super::{Category, Common};
use crate::Result;
use crate::reader::Reader;

/// Body bytes +10 to +28 of natural species (plants and animals).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Natural {
    /// +10: bit *m* set = breeds readily in month *m* (0 = January).
    pub breeding_months: u16,
    /// +12: non-zero = only every second individual is considered when breeding.
    pub alternate_breeding: u8,
    /// +13: most offspring per individual per breeding event; 0 = never breeds.
    pub brood_size: u8,
    /// +14 (4 bytes): type number of the offspring (and of what a card purchase places), or 0.
    pub offspring: u32,
    /// +18: bit set of the [food groups](super::food_group) this type counts as when eaten.
    pub food_groups: u32,
    /// +22: lowest temperature tolerated, in °F + 50.
    pub cold_limit: u8,
    /// +23: bit set of tolerated rainfall classes (see [`super::rainfall`]).
    pub rainfall_classes: u8,
    /// +24: 1, 2 or 4; 4 means the individual suffers on developed land.
    pub disturbance: u8,
    /// +25 (4 bytes): type number of a species this type draws into the park, or 0.
    pub attracts: u32,
}

impl Natural {
    const LEN: usize = 19;

    fn read(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            breeding_months: r.u16()?,
            alternate_breeding: r.u8()?,
            brood_size: r.u8()?,
            offspring: r.u32()?,
            food_groups: r.u32()?,
            cold_limit: r.u8()?,
            rainfall_classes: r.u8()?,
            disturbance: r.u8()?,
            attracts: r.u32()?,
        })
    }

    /// Whether `month` (0 = January … 11 = December) is a breeding month.
    pub fn breeds_in(&self, month: u8) -> bool {
        month < 16 && self.breeding_months & (1 << month) != 0
    }

    /// The cold limit in °F.
    pub fn cold_limit_fahrenheit(&self) -> i16 {
        i16::from(self.cold_limit) - 50
    }
}

/// Body bytes +29 to +37 of trees: the growth stages (sapling, pole, mature).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Growth {
    /// +29 (4 bytes): age in weeks at which this stage may grow into the next; 0 on the last.
    pub growth_age: u32,
    /// +33 (4 bytes): type number of the next stage, 0 on the last.
    pub next_stage: u32,
    /// +37: always 0, never read by the game.
    pub unused_37: u8,
}

impl Growth {
    const LEN: usize = 9;

    fn read(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self { growth_age: r.u32()?, next_stage: r.u32()?, unused_37: r.u8()? })
    }
}

/// Animals: the natural part plus body bytes +29 to +32.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animal {
    pub natural: Natural,
    /// +29 (4 bytes): bit set of food groups the animal eats (bits 15 and 16 included).
    pub diet: u32,
}

/// Structures (category People Stuff): body bytes +10 to +14, and +15 on three records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Structure {
    /// +10: side of the square footprint in tiles; 0 means 1.
    pub footprint: u8,
    /// +11: non-zero = placing one draws a visitor.
    pub visitor_draw: u8,
    /// +12, +13: signed entrance tile offset (dx, dy) from the footprint anchor; (0, 0) = none.
    pub entrance: (i8, i8),
    /// +14: never read by the game (0 in the data).
    pub unused_14: u8,
    /// +15: present on Gazebo, Fountain and Fire Hydrant only (value 1); never read.
    pub unused_15: Option<u8>,
}

impl Structure {
    const LEN: usize = 5;

    fn read(r: &mut Reader<'_>) -> Result<Self> {
        let footprint = r.u8()?;
        let visitor_draw = r.u8()?;
        let entrance = (i8::from_le_bytes([r.u8()?]), i8::from_le_bytes([r.u8()?]));
        let unused_14 = r.u8()?;
        let unused_15 = if r.remaining() > 0 { Some(r.u8()?) } else { None };
        Ok(Self { footprint, visitor_draw, entrance, unused_14, unused_15 })
    }

    /// Footprint side in tiles, at least 1.
    pub fn side(&self) -> u8 {
        self.footprint.max(1)
    }

    /// The entrance offset, unless it is (0, 0).
    pub fn entrance(&self) -> Option<(i8, i8)> {
        Some(self.entrance).filter(|&e| e != (0, 0))
    }
}

/// The category-specific part of a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    Tree {
        natural: Natural,
        growth: Growth,
    },
    /// Shrubs, grasses and flowers.
    Plant(Natural),
    Animal(Animal),
    Structure(Structure),
}

impl Body {
    /// Body lengths (common bytes included) accepted for a category.
    pub fn lengths(category: Category) -> &'static [usize] {
        const TREE: usize = Common::LEN + Natural::LEN + Growth::LEN;
        const PLANT: usize = Common::LEN + Natural::LEN;
        const ANIMAL: usize = Common::LEN + Natural::LEN + 4;
        const STRUCTURE: usize = Common::LEN + Structure::LEN;
        match category {
            Category::Tree => &[TREE],
            Category::Shrub | Category::GrassOrFlower => &[PLANT],
            Category::Mammal | Category::Bird | Category::ReptileOrAmphibian => &[ANIMAL],
            Category::PeopleStuff => &[STRUCTURE, STRUCTURE + 1],
        }
    }

    /// Reads the rest of a body of `len` bytes (common bytes included) whose common part has
    /// been read; `len` must be one of [`Self::lengths`].
    pub(super) fn read(r: &mut Reader<'_>, category: Category, len: usize) -> Result<Self> {
        if !Self::lengths(category).contains(&len) {
            return Err(r.error(format!(
                "{len}-byte body for a {} (expected {:?})",
                category.name(),
                Self::lengths(category)
            )));
        }
        Ok(match category {
            Category::Tree => Self::Tree { natural: Natural::read(r)?, growth: Growth::read(r)? },
            Category::Shrub | Category::GrassOrFlower => Self::Plant(Natural::read(r)?),
            Category::Mammal | Category::Bird | Category::ReptileOrAmphibian => {
                Self::Animal(Animal { natural: Natural::read(r)?, diet: r.u32()? })
            }
            Category::PeopleStuff => Self::Structure(Structure::read(r)?),
        })
    }

    pub fn natural(&self) -> Option<&Natural> {
        match self {
            Self::Tree { natural, .. }
            | Self::Plant(natural)
            | Self::Animal(Animal { natural, .. }) => Some(natural),
            Self::Structure(_) => None,
        }
    }

    pub fn growth(&self) -> Option<&Growth> {
        match self {
            Self::Tree { growth, .. } => Some(growth),
            _ => None,
        }
    }

    pub fn animal(&self) -> Option<&Animal> {
        match self {
            Self::Animal(animal) => Some(animal),
            _ => None,
        }
    }

    pub fn structure(&self) -> Option<&Structure> {
        match self {
            Self::Structure(s) => Some(s),
            _ => None,
        }
    }

    /// Type numbers this body refers to (offspring, attracts, next stage), non-zero only.
    pub fn references(&self) -> impl Iterator<Item = u32> {
        let natural = self.natural();
        [
            natural.map(|n| n.offspring),
            natural.map(|n| n.attracts),
            self.growth().map(|g| g.next_stage),
        ]
        .into_iter()
        .flatten()
        .filter(|&id| id != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::super::ObjectRecord;
    use super::super::tests::{common, record};
    use super::*;

    fn natural_bytes(offspring: u32, attracts: u32) -> Vec<u8> {
        let mut out = 0x0810u16.to_le_bytes().to_vec();
        out.extend_from_slice(&[1, 3]);
        out.extend_from_slice(&offspring.to_le_bytes());
        out.extend_from_slice(&0x2440u32.to_le_bytes());
        out.extend_from_slice(&[20, 6, 2]);
        out.extend_from_slice(&attracts.to_le_bytes());
        out
    }

    #[test]
    fn parses_a_tree_stage() {
        let mut body = common(0x01, 0);
        body.extend(natural_bytes(1, 127));
        body.extend_from_slice(&240u32.to_le_bytes());
        body.extend_from_slice(&3u32.to_le_bytes());
        body.push(0);
        let rec = ObjectRecord::parse(&record(2, 0, "Elm (pole)", &body)).unwrap();
        let Body::Tree { natural: n, growth } = rec.body else { panic!("{:?}", rec.body) };
        assert_eq!((n.breeding_months, n.alternate_breeding, n.brood_size), (0x0810, 1, 3));
        assert!(n.breeds_in(4) && n.breeds_in(11) && !n.breeds_in(0) && !n.breeds_in(200));
        assert_eq!((n.offspring, n.food_groups, n.attracts), (1, 0x2440, 127));
        assert_eq!((n.cold_limit, n.cold_limit_fahrenheit()), (20, -30));
        assert_eq!((n.rainfall_classes, n.disturbance), (6, 2));
        assert_eq!((growth.growth_age, growth.next_stage, growth.unused_37), (240, 3, 0));
        assert_eq!(rec.body.references().collect::<Vec<_>>(), [1, 127, 3]);
    }

    #[test]
    fn parses_an_animal() {
        let mut body = common(0xA0, 50);
        body.extend(natural_bytes(130, 0));
        body.extend_from_slice(&0x1_8000u32.to_le_bytes());
        let rec = ObjectRecord::parse(&record(130, 0, "Jay", &body)).unwrap();
        assert_eq!(rec.category, Category::Bird);
        assert!(rec.flies());
        assert_eq!(rec.body.animal().map(|a| a.diet), Some(0x1_8000));
        assert_eq!(rec.body.references().collect::<Vec<_>>(), [130]);
        assert!(rec.body.structure().is_none() && rec.body.growth().is_none());
    }

    #[test]
    fn parses_structures_with_and_without_the_extra_byte() {
        let mut body = common(0x08, 100);
        body.extend_from_slice(&[3, 1, 3, 0xFF, 0]);
        let tent = ObjectRecord::parse(&record(186, 0, "Tent", &body)).unwrap();
        let s = tent.body.structure().unwrap();
        assert_eq!((s.side(), s.visitor_draw, s.entrance()), (3, 1, Some((3, -1))));
        assert_eq!((s.unused_14, s.unused_15), (0, None));
        body[10] = 0;
        body[12] = 0;
        body[13] = 0;
        body.push(1);
        let hydrant = ObjectRecord::parse(&record(185, 0, "Hydrant", &body)).unwrap();
        let s = hydrant.body.structure().unwrap();
        assert_eq!((s.side(), s.entrance(), s.unused_15), (1, None, Some(1)));
        assert!(hydrant.body.natural().is_none());
    }

    #[test]
    fn rejects_wrong_lengths() {
        let mut animal = common(0x10, 50);
        animal.extend(natural_bytes(0, 0));
        ObjectRecord::parse(&record(101, 0, "Short", &animal)).unwrap_err(); // no diet
        let mut tree = common(0x01, 50);
        tree.extend(natural_bytes(0, 0));
        ObjectRecord::parse(&record(3, 0, "No growth", &tree)).unwrap_err();
        let mut structure = common(0x08, 100);
        structure.extend_from_slice(&[0; 7]);
        ObjectRecord::parse(&record(176, 0, "Long", &structure)).unwrap_err();
    }
}

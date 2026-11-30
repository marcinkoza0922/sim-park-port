//! What the animal rules read about a species: its record (`objects.md`) and its animation
//! definition's `Speed` and `Turn` list (`animals.md` §5, §7).

use park_formats::object_table::{Category, Natural, SpecialKind, food_group};

use crate::object::ObjectType;
use crate::tables::Tables;

/// The food groups below bit 16 (the ones tiles, prey and the census use).
pub const LOW_GROUPS: u32 = 0xFFFF;

/// `Speed` when a definition has no `Speed` line (`animals.md` §7).
const DEFAULT_SPEED: u32 = 1;
/// The original's speed before it has read a definition; used for a type with none.
const UNREAD_SPEED: u32 = 2;

/// An animal species, as the rules see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Species {
    pub object_type: ObjectType,
    pub category: Category,
    /// The category's "flies" bit: Bat and the flying birds.
    pub flyer: bool,
    /// Fish A and B (special kind 11).
    pub fish: bool,
    pub terrain: u8,
    /// *g*.
    pub vigor: i32,
    /// *a*.
    pub appetite: i32,
    pub max_health: u8,
    /// Weeks.
    pub lifespan: u32,
    pub natural: Natural,
    pub diet: u32,
    /// *S*: progress per tick, 1–24.
    pub speed: u8,
    /// How many ticks a turn shows turning frames: max(*m*, 1), *m* = ⌊`Turn` entries / 4⌋.
    pub turn_ticks: u8,
    /// The type has an `Away` list (birds with one start NE or NW).
    pub has_away: bool,
}

impl Species {
    /// The species of `object_type`, if it is an animal (Mammals, Birds, Reptiles and
    /// Amphibians, the water forms and the jumping fish included).
    pub fn of(tables: &Tables, object_type: ObjectType) -> Option<Self> {
        let record = tables.record(object_type)?;
        let animal = record.body.animal()?;
        let def = tables.anim(object_type);
        let speed = def.map_or(UNREAD_SPEED, |d| d.speed.unwrap_or(DEFAULT_SPEED)).clamp(1, 24);
        // `Turn` and `Loop` fill the same list (`animals.md` §7).
        let entries = def
            .and_then(|d| d.turn.as_ref().or(d.loop_frames.as_ref()))
            .map_or(0, park_formats::anim_def::Frames::len);
        let turn_ticks = (entries / 4).clamp(1, u64::from(u8::MAX));
        let common = &record.common;
        Some(Self {
            object_type,
            category: record.category,
            flyer: record.flies(),
            fish: record.special_kind() == SpecialKind::JumpingFish,
            terrain: common.terrain_mask,
            vigor: i32::from(common.vigor),
            appetite: i32::from(common.appetite),
            max_health: common.max_health,
            lifespan: u32::from(common.lifespan),
            natural: animal.natural,
            diet: animal.diet,
            speed: u8::try_from(speed).unwrap_or(1),
            turn_ticks: u8::try_from(turn_ticks).unwrap_or(1),
            has_away: def.and_then(|d| d.away.as_ref()).is_some_and(|f| !f.is_empty()),
        })
    }

    /// The food groups it counts as when eaten.
    pub fn groups(&self) -> u32 {
        self.natural.food_groups
    }

    /// *D*: the low 16 bits of the diet, what it eats at a tile or as prey.
    pub fn low_diet(&self) -> u32 {
        self.diet & LOW_GROUPS
    }

    pub fn eats_fish(&self) -> bool {
        self.diet & food_group::FISH != 0
    }

    pub fn eats_insects(&self) -> bool {
        self.diet & food_group::INSECTS != 0
    }

    pub fn eats_garbage(&self) -> bool {
        self.diet & food_group::GARBAGE != 0
    }

    /// A non-flyer counting as browsing deer, large or medium mammals picks fights
    /// (`animals.md` §9, Fights).
    pub fn fights(&self) -> bool {
        let fighters =
            food_group::BROWSING_DEER | food_group::LARGE_MAMMALS | food_group::MEDIUM_MAMMALS;
        !self.flyer && self.groups() & fighters != 0
    }

    /// The overpopulation cap *Q* (`objects.md`, Health): from the type's own food groups.
    pub fn cap(&self) -> u32 {
        let g = self.groups();
        if g & food_group::BIRDS != 0 {
            100
        } else if g & food_group::REPTILES != 0 {
            600
        } else if g & food_group::MEDIUM_MAMMALS != 0 {
            400
        } else if g & (food_group::BROWSING_DEER | food_group::LARGE_MAMMALS) != 0 {
            100
        } else {
            600
        }
    }

    /// How far offspring land from the parent (`objects.md`, Reproduction).
    pub fn brood_radius(&self) -> i32 {
        if self.flyer {
            64
        } else if self.category == Category::Bird {
            32
        } else {
            1
        }
    }

    /// The weak threshold: health below ⌊*h*<sub>max</sub> / 4⌋.
    pub fn weak_below(&self) -> u8 {
        self.max_health / 4
    }
}

/// The food groups of any natural type (0 for structures and unknown types).
pub fn food_groups(tables: &Tables, object_type: ObjectType) -> u32 {
    tables.record(object_type).and_then(|r| r.body.natural()).map_or(0, |n| n.food_groups)
}

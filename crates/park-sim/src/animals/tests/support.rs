//! Synthetic tables for the animal tests, with every field the animal rules read, and a
//! park (`State`) to run rules against through a `World`.

use std::collections::{BTreeMap, BTreeSet};

use park_formats::anim_def::AnimDef;
use park_formats::object_table::{ObjectTable, food_group as fg};

use crate::animals::species::Species;
use crate::object::{Creature, ObjectId, ObjectType, PROGRESS_CENTRE};
use crate::rng::Rng;
use crate::spawn::OnAdded;
use crate::state::{State, World};
use crate::tables::{Art, Tables};
use crate::tile::{Dir, Level, Terrain, Tile};
use crate::{Motion, Tally};

pub const FLOWER: u8 = 0x04;
pub const MAMMAL: u8 = 0x10;
pub const BIRD: u8 = 0x20;
pub const REPTILE: u8 = 0x40;
pub const FLIES: u8 = 0x80;

/// One record's fields.
#[derive(Debug, Clone, Copy)]
pub struct Rec {
    pub kind: u16,
    pub category: u8,
    pub terrain: u8,
    pub lifespan: u16,
    pub vigor: u8,
    pub appetite: u8,
    pub max_health: u8,
    pub breeding: u16,
    pub brood: u8,
    pub offspring: u32,
    pub food: u32,
    pub cold: u8,
    pub disturbance: u8,
    pub diet: u32,
}

impl Rec {
    pub fn new(category: u8, terrain: u8) -> Self {
        Self {
            kind: 0,
            category,
            terrain,
            lifespan: 520,
            vigor: 4,
            appetite: 4,
            max_health: 40,
            breeding: 0,
            brood: 0,
            offspring: 0,
            food: 0,
            cold: 0,
            disturbance: 1,
            diet: 0,
        }
    }

    fn bytes(&self, id: u16) -> Vec<u8> {
        let name = format!("T{id}");
        let mut out = id.to_le_bytes().to_vec();
        out.extend_from_slice(&self.kind.to_le_bytes());
        out.push(u8::try_from(name.len()).unwrap());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&[self.category, self.terrain]);
        out.extend_from_slice(&50u16.to_le_bytes());
        out.extend_from_slice(&self.lifespan.to_le_bytes());
        out.extend_from_slice(&[self.vigor, 0, self.appetite, self.max_health]);
        if self.category & 0x7F == 0x08 {
            // A structure: footprint, visitor draw, entrance, unused.
            out.extend_from_slice(&[self.brood, 0, 0, 0, 0]);
            return out;
        }
        out.extend_from_slice(&self.breeding.to_le_bytes());
        out.extend_from_slice(&[0, self.brood]);
        out.extend_from_slice(&self.offspring.to_le_bytes());
        out.extend_from_slice(&self.food.to_le_bytes());
        out.extend_from_slice(&[self.cold, 7, self.disturbance]);
        out.extend_from_slice(&0u32.to_le_bytes());
        if self.category & 0x70 != 0 {
            out.extend_from_slice(&self.diet.to_le_bytes());
        }
        out
    }
}

/// A structure record (footprint in `brood`'s byte).
pub fn structure(kind: u16, footprint: u8) -> Rec {
    Rec { kind, brood: footprint, ..Rec::new(0x08, 1) }
}

pub const GRASS: ObjectType = ObjectType(10);
pub const LILY: ObjectType = ObjectType(12);
pub const DEER: ObjectType = ObjectType(101);
pub const WOLF: ObjectType = ObjectType(102);
pub const MOUSE: ObjectType = ObjectType(103);
pub const OTTER: ObjectType = ObjectType(104);
pub const BEAR: ObjectType = ObjectType(105);
pub const CHIPMUNK: ObjectType = ObjectType(106);
pub const HAWK: ObjectType = ObjectType(130);
pub const ROBIN: ObjectType = ObjectType(131);
pub const GULL: ObjectType = ObjectType(132);
pub const MALLARD: ObjectType = ObjectType(134);
pub const MALLARD_WATER: ObjectType = ObjectType(197);
pub const PATH: ObjectType = ObjectType(173);
pub const SWINGSET: ObjectType = ObjectType(177);
pub const GARBAGE: ObjectType = ObjectType(188);
pub const FIRE: ObjectType = ObjectType(190);
pub const FISH_B: ObjectType = ObjectType(206);
pub const FISH_A: ObjectType = ObjectType(207);

const WALKER: &str = "Animal\nBaseID 1000\nSpeed 3\nToward 1..4\nAway 5..8\nTurn 1..8\n";

/// The standard animal test table.
pub fn tables() -> Tables {
    let mut records: BTreeMap<u16, Rec> = BTreeMap::new();
    let mut anims = BTreeMap::new();
    let plant = |food| Rec { food, vigor: 3, max_health: 20, ..Rec::new(FLOWER, 1) };
    records.insert(10, plant(fg::FOLIAGE));
    records.insert(11, plant(fg::BERRIES));
    records.insert(12, Rec { terrain: 4, ..plant(fg::WATER_PLANTS) });
    let deer = Rec {
        food: fg::BROWSING_DEER | fg::LARGE_MAMMALS,
        diet: fg::FOLIAGE,
        vigor: 9,
        appetite: 10,
        max_health: 80,
        breeding: 0xFFF,
        brood: 2,
        offspring: 101,
        cold: 20,
        ..Rec::new(MAMMAL, 1)
    };
    records.insert(101, deer);
    let wolf = Rec {
        food: fg::MEDIUM_MAMMALS,
        diet: fg::BROWSING_DEER | fg::SMALL_MAMMALS,
        vigor: 8,
        appetite: 8,
        max_health: 60,
        ..Rec::new(MAMMAL, 1)
    };
    records.insert(102, wolf);
    let small = |diet| Rec {
        food: fg::SMALL_MAMMALS,
        diet,
        vigor: 3,
        appetite: 4,
        max_health: 10,
        ..Rec::new(MAMMAL, 1)
    };
    records.insert(103, small(fg::INSECTS));
    records.insert(104, Rec { terrain: 6, ..small(fg::FISH) });
    records.insert(105, Rec { food: fg::LARGE_MAMMALS, ..small(fg::GARBAGE | fg::BERRIES) });
    records.insert(106, Rec { disturbance: 4, ..small(fg::FOLIAGE) });
    let flyer = |diet| Rec {
        food: fg::BIRDS,
        diet,
        vigor: 5,
        appetite: 3,
        max_health: 30,
        ..Rec::new(BIRD | FLIES, 7)
    };
    records.insert(130, flyer(fg::SMALL_MAMMALS | fg::INSECTS));
    records.insert(131, flyer(fg::INSECTS));
    records.insert(132, flyer(fg::FISH | fg::INSECTS));
    records.insert(134, Rec { offspring: 197, breeding: 0xFFF, brood: 3, ..flyer(fg::FOLIAGE) });
    records.insert(
        197,
        Rec { kind: 6, terrain: 4, offspring: 134, breeding: 0xFFF, brood: 3, ..flyer(0) },
    );
    if let Some(w) = records.get_mut(&197) {
        w.category = BIRD;
    }
    records.insert(173, Rec { terrain: 7, ..structure(1, 0) });
    records.insert(177, structure(0, 2));
    records.insert(188, Rec { vigor: 2, max_health: 15, ..structure(8, 0) });
    records.insert(190, structure(3, 0));
    let fish = Rec {
        kind: 11,
        lifespan: 2,
        vigor: 0,
        appetite: 1,
        max_health: 10,
        ..Rec::new(REPTILE, 6)
    };
    records.insert(206, fish);
    records.insert(207, fish);
    for id in [101, 102, 103, 104, 105, 106, 134, 197] {
        anims.insert(ObjectType(id), AnimDef::parse_str(WALKER).unwrap());
    }
    // Flyers: one with only Toward art, one with only Away, no Turn lists.
    let toward = "Animal\nBaseID 2000\nSpeed 4\nToward 1..6\n";
    let away = "Animal\nBaseID 2100\nSpeed 4\nAway 1..6\n";
    anims.insert(HAWK, AnimDef::parse_str(toward).unwrap());
    anims.insert(ROBIN, AnimDef::parse_str(away).unwrap());
    anims.insert(GULL, AnimDef::parse_str(toward).unwrap());
    let fish_def = "Animal\nBaseID 3000\nSpeed 2\nAway 1..12\n";
    anims.insert(FISH_B, AnimDef::parse_str(fish_def).unwrap());
    anims.insert(FISH_A, AnimDef::parse_str(fish_def).unwrap());
    let cards: BTreeSet<u16> =
        [10, 11, 12, 101, 102, 103, 104, 105, 106, 130, 131, 132, 134].into();
    let bytes: Vec<Vec<u8>> = (1..=207u16)
        .map(|id| records.get(&id).copied().unwrap_or_else(|| Rec::new(FLOWER, 1)).bytes(id))
        .collect();
    let objects = ObjectTable::parse(bytes.iter().map(Vec::as_slice)).unwrap();
    let art = (1..=207u16)
        .map(|id| {
            let plant = matches!(id, 10..=12);
            (ObjectType(id), Art { card: cards.contains(&id), dead: plant, ..Art::default() })
        })
        .collect();
    Tables::new(objects, art, anims)
}

pub fn species(tables: &Tables, t: ObjectType) -> Species {
    Species::of(tables, t).unwrap()
}

pub fn tile(x: i32, y: i32) -> Tile {
    Tile::new(x, y).unwrap()
}

/// A park (open, warm, all land) to run rules against.
#[derive(Debug)]
pub struct Park {
    pub tables: Tables,
    pub state: State,
}

impl Park {
    pub fn new() -> Self {
        Self::with(tables())
    }

    pub fn with(tables: Tables) -> Self {
        let mut state = State::new(1);
        state.park_open = true;
        state.view.temperature = 100;
        Self { tables, state }
    }

    pub fn world(&mut self) -> World<'_> {
        World::new(&self.tables, &mut self.state)
    }

    pub fn set_level(&mut self, t: Tile, level: Level) {
        self.state.view.set_terrain(t, Terrain { level, edges: 0, moist: level.is_water() });
    }

    /// An animal at the centre of `t`, walking `dir`.
    pub fn animal(&mut self, object_type: ObjectType, t: Tile, dir: Dir) -> ObjectId {
        let id = self.world().spawn_creature(object_type, t, OnAdded::Skip).unwrap();
        self.set_motion(id, Motion::Walking(dir), PROGRESS_CENTRE);
        id
    }

    pub fn set_motion(&mut self, id: ObjectId, motion: Motion, progress: u8) {
        let c = self.creature(id);
        self.state.view.update_creature(id, Creature { progress, motion, ..c });
    }

    pub fn fixed(&mut self, object_type: ObjectType, t: Tile) -> ObjectId {
        self.world().spawn_fixed(object_type, t, OnAdded::Skip).unwrap()
    }

    pub fn creature(&self, id: ObjectId) -> Creature {
        self.state.view.creature(id).cloned().unwrap()
    }

    pub fn health(&self, id: ObjectId) -> i32 {
        self.state.individuals.get(&id).map_or(-1, |i| i32::from(i.health))
    }

    pub fn set_health(&mut self, id: ObjectId, health: u8) {
        self.state.individuals.get_mut(&id).unwrap().health = health;
    }

    pub fn set_age(&mut self, id: ObjectId, age: u32) {
        self.state.individuals.get_mut(&id).unwrap().age = age;
    }

    pub fn alive(&self, id: ObjectId) -> bool {
        self.state.view.creature(id).is_some()
    }

    pub fn tally(&self, t: ObjectType) -> Tally {
        self.state.tallies.get(t)
    }
}

/// A generator whose next draws satisfy `want`: each entry is (n, test) for a `below(n)`.
pub fn rng_where(want: &[(u32, &dyn Fn(u32) -> bool)]) -> Rng {
    (0..1_000_000u32)
        .map(Rng::new)
        .find(|&start| {
            let mut rng = start;
            want.iter().all(|(n, ok)| ok(rng.below(*n)))
        })
        .expect("no seed gives these draws")
}

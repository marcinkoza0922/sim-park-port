//! Plant rule tests on a synthetic table with every field the rules read (the core's
//! `tests/support.rs` fixes vigor, lifespan and breeding, which these rules need to vary).
//! Types keep their retail numbers and roughly their retail values.

mod aging;
mod dead;
mod growth;
mod health;
mod kudzu;
mod seeding;
mod week;

use std::collections::BTreeMap;

use park_formats::object_table::ObjectTable;

use super::Plants;
use crate::spawn::OnAdded;
use crate::state::{Individual, World};
use crate::subsystem::Subsystem;
use crate::weekly::Phase;
use crate::{Art, Climate, Command, Difficulty, ObjectId, ObjectType, Sim, Tables, Tile};

pub const TREE: u8 = 0x01;
pub const SHRUB: u8 = 0x02;
pub const FLOWER: u8 = 0x04;
pub const PEOPLE: u8 = 0x08;
pub const MAMMAL: u8 = 0x10;

pub const LAND: u8 = 1;
pub const SHALLOW: u8 = 2;

pub const ELM_SAPLING: ObjectType = ObjectType(1);
pub const ELM_POLE: ObjectType = ObjectType(2);
pub const ELM: ObjectType = ObjectType(3);
pub const COTTONWOOD: ObjectType = ObjectType(18);
pub const PALM_SAPLING: ObjectType = ObjectType(43);
pub const BEARBERRY: ObjectType = ObjectType(58);
pub const JUNIPER_SHRUB: ObjectType = ObjectType(60);
pub const BLUEBELL: ObjectType = ObjectType(77);
pub const CATTAIL: ObjectType = ObjectType(79);
pub const ICE_PLANT: ObjectType = ObjectType(89);
pub const DEER: ObjectType = ObjectType(111);
pub const SQUIRREL: ObjectType = ObjectType(127);
pub const PATH: ObjectType = ObjectType(173);
pub const BENCH: ObjectType = ObjectType(187);
pub const CHARRED: ObjectType = ObjectType(193);
pub const KUDZU_GROUND: ObjectType = ObjectType(194);
pub const KUDZU_SHRUB: ObjectType = ObjectType(195);
pub const UBER: ObjectType = ObjectType(205);

/// Every field of a natural record.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub category: u8,
    pub kind: u16,
    pub terrain: u8,
    pub lifespan: u16,
    pub vigor: u8,
    pub max_health: u8,
    pub breeding: u16,
    pub alternate: u8,
    pub brood: u8,
    pub offspring: u32,
    pub food: u32,
    pub cold: u8,
    pub rain: u8,
    pub disturbance: u8,
    pub attracts: u32,
    pub growth_age: u32,
    pub next_stage: u32,
}

impl Spec {
    /// A land flower that breeds in every month and seeds itself.
    pub fn new(category: u8) -> Self {
        Self {
            category,
            kind: 0,
            terrain: LAND,
            lifespan: 520,
            vigor: 3,
            max_health: 10,
            breeding: 0x0FFF,
            alternate: 1,
            brood: 3,
            offspring: 0,
            food: 0x10,
            cold: 0,
            rain: 7,
            disturbance: 2,
            attracts: 0,
            growth_age: 0,
            next_stage: 0,
        }
    }
}

fn header(id: u16, kind: u16, name: &str) -> Vec<u8> {
    let mut out = id.to_le_bytes().to_vec();
    out.extend_from_slice(&kind.to_le_bytes());
    out.push(u8::try_from(name.len()).unwrap());
    out.extend_from_slice(name.as_bytes());
    out
}

pub fn natural_record(id: u16, name: &str, s: Spec) -> Vec<u8> {
    let mut out = header(id, s.kind, name);
    out.extend_from_slice(&[s.category, s.terrain]);
    out.extend_from_slice(&15u16.to_le_bytes()); // price
    out.extend_from_slice(&s.lifespan.to_le_bytes());
    out.extend_from_slice(&[s.vigor, 0, 1, s.max_health]);
    out.extend_from_slice(&s.breeding.to_le_bytes());
    out.extend_from_slice(&[s.alternate, s.brood]);
    out.extend_from_slice(&s.offspring.to_le_bytes());
    out.extend_from_slice(&s.food.to_le_bytes());
    out.extend_from_slice(&[s.cold, s.rain, s.disturbance]);
    out.extend_from_slice(&s.attracts.to_le_bytes());
    if s.category == TREE {
        out.extend_from_slice(&s.growth_age.to_le_bytes());
        out.extend_from_slice(&s.next_stage.to_le_bytes());
        out.push(0);
    } else if s.category & 0x70 != 0 {
        out.extend_from_slice(&0u32.to_le_bytes()); // diet
    }
    out
}

/// A 1 × 1 People Stuff record (kind 1 for the path).
pub fn structure_record(id: u16, kind: u16, name: &str) -> Vec<u8> {
    let mut out = header(id, kind, name);
    out.extend_from_slice(&[PEOPLE, 7]);
    out.extend_from_slice(&50u16.to_le_bytes());
    out.extend_from_slice(&5200u16.to_le_bytes());
    out.extend_from_slice(&[1, 0, 1, 10]);
    out.extend_from_slice(&[0, 0, 0, 0, 0]); // footprint, visitor draw, entrance, unused
    out
}

/// The plant test table: records by type, which have a card, which have a dead image.
#[derive(Debug, Clone)]
pub struct Builder {
    pub records: BTreeMap<u16, Vec<u8>>,
    pub cards: Vec<u16>,
    pub dead_images: Vec<u16>,
}

impl Builder {
    pub fn natural(&mut self, id: u16, name: &str, s: Spec) -> &mut Self {
        self.records.insert(id, natural_record(id, name, s));
        self
    }

    pub fn build(&self) -> Tables {
        let bytes: Vec<Vec<u8>> = (1..=207u16)
            .map(|id| {
                self.records
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| structure_record(id, 0, &format!("Filler {id}")))
            })
            .collect();
        let objects = ObjectTable::parse(bytes.iter().map(Vec::as_slice)).unwrap();
        let art = (1..=207u16)
            .map(|id| {
                let art = Art {
                    card: self.cards.contains(&id),
                    dead: self.dead_images.contains(&id),
                    ..Art::default()
                };
                (ObjectType(id), art)
            })
            .collect();
        Tables::new(objects, art, BTreeMap::new())
    }
}

/// The standard plant table.
pub fn builder() -> Builder {
    let tree = |vigor, max_health, growth_age, next_stage, brood, offspring| Spec {
        vigor,
        max_health,
        growth_age,
        next_stage,
        brood,
        offspring,
        lifespan: 8320,
        breeding: 0x800,
        rain: 2,
        disturbance: 4,
        attracts: 127,
        ..Spec::new(TREE)
    };
    let mut b = Builder { records: BTreeMap::new(), cards: vec![], dead_images: vec![] };
    b.natural(1, "Am Elm (sap)", tree(3, 40, 96, 2, 0, 0))
        .natural(2, "Am Elm (pole)", tree(10, 100, 240, 3, 4, 1))
        .natural(3, "American Elm", tree(12, 250, 0, 0, 4, 1))
        .natural(18, "Cottonwood", Spec { rain: 4, ..tree(10, 200, 0, 0, 4, 1) })
        .natural(43, "Palm (sap)", tree(3, 20, 144, 0, 0, 43))
        .natural(58, "Bearberry", Spec { max_health: 30, offspring: 58, ..Spec::new(SHRUB) })
        .natural(
            60,
            "Every Shrub",
            Spec { max_health: 20, offspring: 60, alternate: 0, ..Spec::new(SHRUB) },
        )
        .natural(77, "Bluebell", Spec { offspring: 77, cold: 15, ..Spec::new(FLOWER) })
        .natural(
            79,
            "Cattail",
            Spec { terrain: SHALLOW, vigor: 4, max_health: 30, offspring: 79, ..Spec::new(FLOWER) },
        )
        .natural(89, "Ice Plant", Spec { offspring: 89, cold: 75, rain: 3, ..Spec::new(FLOWER) })
        .natural(111, "Deer", Spec { offspring: 111, ..Spec::new(MAMMAL) })
        .natural(127, "Tree Squirrel", Spec::new(MAMMAL))
        .natural(
            193,
            "Charred Ground",
            Spec { vigor: 0, max_health: 3, brood: 0, alternate: 0, ..Spec::new(FLOWER) },
        );
    let kudzu =
        |food| Spec { kind: 4, vigor: 2, lifespan: 5200, brood: 0, food, ..Spec::new(FLOWER) };
    b.natural(194, "Kudzo (ground)", kudzu(0x10)).natural(195, "Kudzu (shrub)", kudzu(0)).natural(
        205,
        "UberGarbage (hidden)",
        Spec { kind: 10, vigor: 255, max_health: 255, brood: 0, cold: 20, ..Spec::new(FLOWER) },
    );
    b.records.insert(173, structure_record(173, 1, "Dirt Path"));
    b.records.insert(187, structure_record(187, 0, "Bench"));
    b.cards = vec![3, 18, 58, 60, 77, 79, 89, 111, 127, 173, 187];
    b.dead_images = vec![1, 2, 3, 18, 43, 58, 60, 77, 79, 89];
    b
}

pub fn tables() -> Tables {
    builder().build()
}

pub fn tile(x: i32, y: i32) -> Tile {
    Tile::new(x, y).unwrap()
}

/// An open Continental Warm park (moderate rainfall) on an all-land, dry map, with only the
/// plants subsystem.
pub fn park_with(tables: Tables, seed: u32) -> Sim {
    let mut sim = Sim::with_subsystems(tables, seed, || vec![Box::new(Plants)]);
    sim.apply(Command::NewPark {
        name: "Plants".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::ContinentalWarm,
    });
    sim
}

pub fn park(seed: u32) -> Sim {
    park_with(tables(), seed)
}

/// Runs `f` against the sim's world (rules called directly).
pub fn with_world<R>(sim: &mut Sim, f: impl FnOnce(&mut World<'_>) -> R) -> R {
    let mut world = World::new(&sim.tables, &mut sim.state);
    f(&mut world)
}

/// Adds a plant (no attraction), optionally with its health and age set.
pub fn plant(sim: &mut Sim, object_type: ObjectType, t: Tile) -> ObjectId {
    with_world(sim, |w| w.spawn_fixed(object_type, t, OnAdded::Skip)).unwrap()
}

pub fn set_life(sim: &mut Sim, id: ObjectId, health: u8, age: u32) {
    sim.state.individuals.insert(id, Individual { health, age });
}

pub fn life(sim: &Sim, id: ObjectId) -> Individual {
    sim.state.individuals[&id]
}

/// Runs one species phase of the plants subsystem for one type.
pub fn run_phase(sim: &mut Sim, phase: Phase, object_type: ObjectType) {
    with_world(sim, |w| Plants.species(w, phase, object_type));
}

/// Runs the first park-wide update.
pub fn run_park_wide(sim: &mut Sim) {
    with_world(sim, |w| Plants.park_wide(w, Phase::ParkWide1));
}

pub fn is_dead(sim: &Sim, id: ObjectId) -> bool {
    sim.view().object(id).is_some_and(|o| o.dead)
}

/// The type on a tile, if any.
pub fn type_at(sim: &Sim, t: Tile) -> Option<ObjectType> {
    let view = sim.view();
    view.object_at(t).and_then(|id| view.object(id)).map(|o| o.object_type)
}

/// Makes a tile moist (as if it had been water).
pub fn moisten(sim: &mut Sim, t: Tile) {
    let terrain = sim.view().terrain(t);
    sim.view_mut().set_terrain(t, crate::Terrain { moist: true, ..terrain });
}

/// Sets a tile's level directly (water is moist).
pub fn set_level(sim: &mut Sim, t: Tile, level: crate::Level) {
    let terrain = sim.view().terrain(t);
    let moist = terrain.moist || level.is_water();
    sim.view_mut().set_terrain(t, crate::Terrain { level, moist, ..terrain });
}

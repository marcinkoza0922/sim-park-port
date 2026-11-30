//! Synthetic tables for the hazard tests (retail type numbers for everything the rules name),
//! a park to run rules against through a `World`, and generator searches.

use std::collections::BTreeMap;

use park_formats::anim_def::AnimDef;
use park_formats::object_table::ObjectTable;

use crate::hazards::Pressures;
use crate::object::{ObjectId, ObjectType};
use crate::rng::Rng;
use crate::spawn::OnAdded;
use crate::state::{State, World};
use crate::subsystem::session_bytes;
use crate::tables::{AlienPicture, Art, Tables};
use crate::tile::{Level, Terrain, Tile};
use crate::{Climate, Command, Difficulty, Event, Removal, Sim};

pub const TREE: u8 = 0x01;
pub const SHRUB: u8 = 0x02;
pub const FLOWER: u8 = 0x04;
pub const PEOPLE: u8 = 0x08;
pub const MAMMAL: u8 = 0x10;
pub const BIRD: u8 = 0x20;
pub const FLIES: u8 = 0x80;

pub const ELM: ObjectType = ObjectType(3);
pub const BLUEBERRY: ObjectType = ObjectType(60);
pub const BLUEBELL: ObjectType = ObjectType(77);
pub const CATTAIL: ObjectType = ObjectType(79);
pub const DEER: ObjectType = ObjectType(111);
pub const RAT: ObjectType = ObjectType(122);
pub const PELICAN: ObjectType = ObjectType(147);
pub const PATH: ObjectType = ObjectType(173);
pub const PACKED_EARTH: ObjectType = ObjectType(174);
pub const WATER: ObjectType = ObjectType(175);
pub const TRASH_CAN: ObjectType = ObjectType(176);
pub const SWINGSET: ObjectType = ObjectType(177);
pub const HYDRANT: ObjectType = ObjectType(185);
pub const BENCH: ObjectType = ObjectType(187);
pub const GARBAGE: ObjectType = ObjectType(188);
pub const DUMP: ObjectType = ObjectType(189);
pub const FIRE: ObjectType = ObjectType(190);
pub const FIRE_SHRUB: ObjectType = ObjectType(191);
pub const FIRE_TREE: ObjectType = ObjectType(192);
pub const CHARRED: ObjectType = ObjectType(193);
pub const KUDZU: ObjectType = ObjectType(194);
pub const KUDZU_SHRUB: ObjectType = ObjectType(195);
pub const ALIEN: ObjectType = ObjectType(196);
pub const CAMPFIRE: ObjectType = ObjectType(201);
pub const AWARD: ObjectType = ObjectType(203);

/// One record's fields.
#[derive(Debug, Clone, Copy)]
struct Rec {
    kind: u16,
    category: u8,
    terrain: u8,
    vigor: u8,
    max_health: u8,
    footprint: u8,
}

impl Rec {
    fn natural(category: u8, terrain: u8) -> Self {
        Self { kind: 0, category, terrain, vigor: 3, max_health: 20, footprint: 0 }
    }

    fn structure(kind: u16, terrain: u8, footprint: u8) -> Self {
        Self { kind, category: PEOPLE, terrain, vigor: 1, max_health: 10, footprint }
    }

    fn bytes(self, id: u16) -> Vec<u8> {
        let name = format!("T{id}");
        let mut out = id.to_le_bytes().to_vec();
        out.extend_from_slice(&self.kind.to_le_bytes());
        out.push(u8::try_from(name.len()).unwrap());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&[self.category, self.terrain]);
        out.extend_from_slice(&50u16.to_le_bytes());
        out.extend_from_slice(&5200u16.to_le_bytes());
        out.extend_from_slice(&[self.vigor, 0, 2, self.max_health]);
        if self.category & 0x7F == PEOPLE {
            out.extend_from_slice(&[self.footprint, 0, 0, 0, 0]);
            return out;
        }
        out.extend_from_slice(&0u16.to_le_bytes()); // breeding months
        out.extend_from_slice(&[0, 0]); // alternate breeding, brood
        out.extend_from_slice(&0u32.to_le_bytes()); // offspring
        out.extend_from_slice(&0u32.to_le_bytes()); // food groups
        out.extend_from_slice(&[0, 7, 1]); // cold, rain, disturbance
        out.extend_from_slice(&0u32.to_le_bytes()); // attracts
        if self.category & 0x7F == TREE {
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.push(0);
        } else if self.category & 0x70 != 0 {
            out.extend_from_slice(&0u32.to_le_bytes()); // diet
        }
        out
    }
}

/// The fire loop of the data: five entries.
const FIRE_DEF: &str = "Animal\nBaseID 39500\nSpeed 6\nLoop 1..5\n";

/// The standard hazard table. Types not listed are land flowers with no individuals.
pub fn tables() -> Tables {
    let mut records: BTreeMap<u16, Rec> = BTreeMap::new();
    records.insert(3, Rec::natural(TREE, 1));
    records.insert(60, Rec::natural(SHRUB, 1));
    records.insert(77, Rec::natural(FLOWER, 1));
    records.insert(79, Rec::natural(FLOWER, 2));
    records.insert(111, Rec::natural(MAMMAL, 1));
    records.insert(122, Rec::natural(MAMMAL, 1));
    records.insert(147, Rec::natural(BIRD | FLIES, 7));
    records.insert(173, Rec::structure(1, 7, 0));
    records.insert(174, Rec::structure(0, 1, 0));
    records.insert(175, Rec::structure(7, 1, 0));
    records.insert(176, Rec::structure(0, 1, 0));
    records.insert(177, Rec::structure(0, 1, 2));
    records.insert(185, Rec::structure(0, 1, 0));
    records.insert(187, Rec::structure(0, 1, 0));
    records.insert(188, Rec { vigor: 2, max_health: 15, ..Rec::structure(8, 1, 0) });
    records.insert(189, Rec { vigor: 200, max_health: 200, ..Rec::structure(2, 1, 5) });
    for fire in 190..=192 {
        records.insert(fire, Rec::structure(3, 1, 0));
    }
    records.insert(193, Rec { vigor: 0, max_health: 3, ..Rec::natural(FLOWER, 1) });
    records.insert(194, Rec { kind: 4, ..Rec::natural(FLOWER, 1) });
    records.insert(195, Rec { kind: 4, ..Rec::natural(FLOWER, 1) });
    records.insert(196, Rec::structure(5, 7, 0));
    records.insert(201, Rec::structure(0, 1, 0));
    records.insert(203, Rec::structure(9, 1, 0));
    records.insert(204, Rec::structure(9, 1, 0));
    let bytes: Vec<Vec<u8>> = (1..=207u16)
        .map(|id| records.get(&id).copied().unwrap_or_else(|| Rec::natural(FLOWER, 1)).bytes(id))
        .collect();
    let objects = ObjectTable::parse(bytes.iter().map(Vec::as_slice)).unwrap();
    // The Water tool has a card (it's bought from the strip).
    let art = (1..=207u16)
        .map(|id| (ObjectType(id), Art { card: id == 175, ..Art::default() }))
        .collect();
    let anims =
        (190..=192u16).map(|id| (ObjectType(id), AnimDef::parse_str(FIRE_DEF).unwrap())).collect();
    let mut tables = Tables::new(objects, art, anims);
    // Picture p (0–25): tiles (p, 0) and (p, 1), and (p, 5) for HIALIENS's.
    tables.alien_pictures = (0..26)
        .map(|p| {
            let mut tiles = vec![tile(p, 0), tile(p, 1)];
            if p >= 10 {
                tiles.push(tile(p, 5));
            }
            AlienPicture { tiles }
        })
        .collect();
    tables
}

pub fn tile(x: i32, y: i32) -> Tile {
    Tile::new(x, y).unwrap()
}

/// A park (open, all land) to run rules against.
#[derive(Debug)]
pub struct Park {
    pub tables: Tables,
    pub state: State,
}

impl Park {
    pub fn new() -> Self {
        let mut state = State::new(1);
        state.park_open = true;
        Self { tables: tables(), state }
    }

    pub fn world(&mut self) -> World<'_> {
        World::new(&self.tables, &mut self.state)
    }

    /// Runs `f` on a world and returns its events.
    pub fn run<T>(&mut self, f: impl FnOnce(&mut World<'_>) -> T) -> (T, Vec<Event>) {
        let mut world = self.world();
        let out = f(&mut world);
        (out, world.events)
    }

    pub fn set_level(&mut self, t: Tile, level: Level) {
        self.state.view.set_terrain(t, Terrain { level, edges: 0, moist: level.is_water() });
    }

    /// Every tile water except the rectangle `x0..=x1` × `y0..=y1`.
    pub fn island(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        for t in Tile::all() {
            let inside = (x0..=x1).contains(&t.x()) && (y0..=y1).contains(&t.y());
            if !inside {
                self.set_level(t, Level::Shallow);
            }
        }
    }

    pub fn fixed(&mut self, object_type: ObjectType, t: Tile) -> ObjectId {
        self.world().spawn_fixed(object_type, t, OnAdded::Skip).unwrap()
    }

    pub fn creature(&mut self, object_type: ObjectType, t: Tile) -> ObjectId {
        self.world().spawn_creature(object_type, t, OnAdded::Skip).unwrap()
    }

    pub fn type_at(&self, t: Tile) -> Option<ObjectType> {
        let view = &self.state.view;
        view.object_at(t).and_then(|id| view.object(id)).map(|o| o.object_type)
    }

    pub fn count(&self, object_type: ObjectType) -> usize {
        self.state.view.of_type(object_type).count()
    }

    /// Sets the generator.
    pub fn rng(&mut self, rng: Rng) {
        self.state.rng = rng;
    }
}

/// A generator whose next draws satisfy `want`: each entry is (n, test) for a `below(n)`.
pub fn rng_where(want: &[(u32, &dyn Fn(u32) -> bool)]) -> Rng {
    (0..5_000_000u32)
        .map(Rng::new)
        .find(|&start| {
            let mut rng = start;
            want.iter().all(|(n, ok)| ok(rng.below(*n)))
        })
        .expect("no seed gives these draws")
}

/// `rng_where` for exact values.
pub fn rng_giving(draws: &[(u32, u32)]) -> Rng {
    (0..5_000_000u32)
        .map(Rng::new)
        .find(|&start| {
            let mut rng = start;
            draws.iter().all(|&(n, v)| rng.below(n) == v)
        })
        .expect("no seed gives these draws")
}

/// The events' removals of creatures and objects, by cause.
pub fn removed(events: &[Event], cause: Removal) -> Vec<ObjectId> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Removed { id, cause: c, .. } if *c == cause => Some(*id),
            _ => None,
        })
        .collect()
}

/// A sim over the hazard table with only the hazards subsystem, and an open park.
pub fn sim() -> Sim {
    sim_with(|| vec![Box::new(crate::hazards::Hazards::default())])
}

pub fn sim_with(
    registry: impl Fn() -> Vec<Box<dyn crate::Subsystem>> + Send + Sync + 'static,
) -> Sim {
    let mut sim = Sim::with_subsystems(tables(), 7, registry);
    sim.apply(Command::NewPark {
        name: "Hazards".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::ContinentalWarm,
    });
    sim
}

/// The hazards subsystem's pressures in a sim (from its session bytes).
pub fn pressures(sim: &Sim) -> Pressures {
    let sections = session_bytes(&sim.subsystems);
    let (_, bytes) = sections.iter().find(|(n, _)| *n == "hazards").unwrap();
    Pressures::read(&mut crate::save::Reader::new(bytes)).unwrap()
}

/// Sets the hazards subsystem's pressures in a sim.
pub fn set_pressures(sim: &mut Sim, p: Pressures) {
    let mut w = crate::save::Writer::new();
    p.write(&mut w);
    let bytes = w.into_bytes();
    for s in &mut sim.subsystems {
        if s.name() == "hazards" {
            s.load_session(&mut crate::save::Reader::new(&bytes)).unwrap();
        }
    }
}

/// A fixed object put straight into a sim's park (no rules, no draws), with its individual.
pub fn put(sim: &mut Sim, object_type: ObjectType, t: Tile) -> ObjectId {
    let mut world = World::new(&sim.tables, &mut sim.state);
    world.spawn_fixed(object_type, t, OnAdded::Skip).unwrap()
}

//! Synthetic object tables for the rule tests. Types keep their retail numbers (the gated
//! cards and the cheats use them), and every number not set explicitly is a cardless filler
//! flower, so `ObjectTable::parse` sees a full table.

use std::collections::{BTreeMap, BTreeSet};

use park_formats::anim_def::AnimDef;
use park_formats::object_table::ObjectTable;

use crate::{
    Art, Climate, Command, Difficulty, Event, Level, ObjectId, ObjectType, Sim, Tables, Terrain,
    Tile,
};

pub const TREE: u8 = 0x01;
pub const FLOWER: u8 = 0x04;
pub const PEOPLE: u8 = 0x08;
pub const MAMMAL: u8 = 0x10;
pub const BIRD: u8 = 0x20;
pub const REPTILE: u8 = 0x40;
pub const FLIES: u8 = 0x80;

pub const LAND: u8 = 1;
pub const SHALLOW: u8 = 2;
pub const DEEP: u8 = 4;

/// A natural species.
#[derive(Debug, Clone, Copy)]
pub struct Natural {
    pub category: u8,
    pub terrain: u8,
    pub price: u16,
    pub max_health: u8,
    pub offspring: u32,
    pub attracts: u32,
    pub cold: u8,
    pub rain: u8,
    /// Trees: the next growth stage (0 on the mature stage).
    pub next_stage: u32,
    pub food: u32,
}

impl Natural {
    pub fn new(category: u8, terrain: u8, price: u16) -> Self {
        Self {
            category,
            terrain,
            price,
            max_health: 40,
            offspring: 0,
            attracts: 0,
            cold: 0,
            rain: 7,
            next_stage: 0,
            food: 0,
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

fn common(out: &mut Vec<u8>, category: u8, terrain: u8, price: u16, max_health: u8) {
    out.extend_from_slice(&[category, terrain]);
    out.extend_from_slice(&price.to_le_bytes());
    out.extend_from_slice(&520u16.to_le_bytes()); // lifespan
    out.extend_from_slice(&[3, 0, 2, max_health]); // vigor, unused, appetite, max health
}

pub fn natural_record(id: u16, kind: u16, name: &str, n: Natural) -> Vec<u8> {
    let mut out = header(id, kind, name);
    common(&mut out, n.category, n.terrain, n.price, n.max_health);
    out.extend_from_slice(&0x0810u16.to_le_bytes()); // breeding months
    out.extend_from_slice(&[0, 2]); // alternate breeding, brood size
    out.extend_from_slice(&n.offspring.to_le_bytes());
    out.extend_from_slice(&n.food.to_le_bytes());
    out.extend_from_slice(&[n.cold, n.rain, 2]);
    out.extend_from_slice(&n.attracts.to_le_bytes());
    if n.category & 0x7F == TREE {
        out.extend_from_slice(&0u32.to_le_bytes()); // growth age
        out.extend_from_slice(&n.next_stage.to_le_bytes());
        out.push(0);
    } else if n.category & 0x70 != 0 {
        out.extend_from_slice(&0u32.to_le_bytes()); // diet
    }
    out
}

#[expect(clippy::too_many_arguments, reason = "mirrors the record fields")]
pub fn structure_record(
    id: u16,
    kind: u16,
    name: &str,
    terrain: u8,
    price: u16,
    footprint: u8,
    visitor_draw: u8,
    entrance: (i8, i8),
) -> Vec<u8> {
    let mut out = header(id, kind, name);
    common(&mut out, PEOPLE, terrain, price, 10);
    out.extend_from_slice(&[footprint, visitor_draw]);
    out.extend_from_slice(&entrance.0.to_le_bytes());
    out.extend_from_slice(&entrance.1.to_le_bytes());
    out.push(0);
    out
}

/// A table under construction.
#[derive(Debug, Default)]
pub struct TableBuilder {
    records: BTreeMap<u16, Vec<u8>>,
    cards: BTreeSet<u16>,
    anims: BTreeMap<u16, AnimDef>,
    /// Dead and winter images, by type.
    images: BTreeMap<u16, (bool, bool)>,
}

impl TableBuilder {
    pub fn natural(&mut self, id: u16, name: &str, n: Natural, card: bool) -> &mut Self {
        self.natural_kind(id, 0, name, n, card)
    }

    pub fn natural_kind(
        &mut self,
        id: u16,
        kind: u16,
        name: &str,
        n: Natural,
        card: bool,
    ) -> &mut Self {
        self.records.insert(id, natural_record(id, kind, name, n));
        if card {
            self.cards.insert(id);
        }
        self
    }

    #[expect(clippy::too_many_arguments, reason = "mirrors the record fields")]
    pub fn structure(
        &mut self,
        id: u16,
        kind: u16,
        name: &str,
        terrain: u8,
        price: u16,
        footprint: u8,
        visitor_draw: u8,
        entrance: (i8, i8),
        card: bool,
    ) -> &mut Self {
        self.records.insert(
            id,
            structure_record(id, kind, name, terrain, price, footprint, visitor_draw, entrance),
        );
        if card {
            self.cards.insert(id);
        }
        self
    }

    /// Gives a type a dead image and/or a winter image.
    pub fn images(&mut self, id: u16, dead: bool, winter: bool) -> &mut Self {
        self.images.insert(id, (dead, winter));
        self
    }

    pub fn anim(&mut self, id: u16, source: &str) -> &mut Self {
        self.anims.insert(id, AnimDef::parse_str(source).unwrap());
        self
    }

    pub fn build(&self) -> Tables {
        let last = self.records.keys().copied().max().unwrap_or(0).max(207);
        let bytes: Vec<Vec<u8>> = (1..=last)
            .map(|id| {
                self.records.get(&id).cloned().unwrap_or_else(|| {
                    natural_record(id, 0, &format!("Filler {id}"), Natural::new(FLOWER, LAND, 15))
                })
            })
            .collect();
        let objects = ObjectTable::parse(bytes.iter().map(Vec::as_slice)).unwrap();
        let art = (1..=last)
            .map(|id| {
                let (dead, winter) = self.images.get(&id).copied().unwrap_or_default();
                let art = Art { card: self.cards.contains(&id), dead, winter, ..Art::default() };
                (ObjectType(id), art)
            })
            .collect();
        let anims = self.anims.iter().map(|(&id, a)| (ObjectType(id), a.clone())).collect();
        Tables::new(objects, art, anims)
    }
}

pub const ELM_SAPLING: ObjectType = ObjectType(1);
pub const ELM: ObjectType = ObjectType(3);
pub const BLUEBELL: ObjectType = ObjectType(77);
pub const CATTAIL: ObjectType = ObjectType(79);
pub const LILY: ObjectType = ObjectType(91);
pub const DEER: ObjectType = ObjectType(111);
pub const SQUIRREL: ObjectType = ObjectType(127);
pub const MALLARD: ObjectType = ObjectType(134);
pub const SNAPPER: ObjectType = ObjectType(172);
pub const PATH: ObjectType = ObjectType(173);
pub const PACKED_EARTH: ObjectType = ObjectType(174);
pub const WATER: ObjectType = ObjectType(175);
pub const SWINGSET: ObjectType = ObjectType(177);
pub const BENCH: ObjectType = ObjectType(187);
pub const GARBAGE: ObjectType = ObjectType(188);
pub const DUMP: ObjectType = ObjectType(189);
pub const FIRE: ObjectType = ObjectType(190);
pub const MALLARD_WATER: ObjectType = ObjectType(197);
pub const SNAPPER_WATER: ObjectType = ObjectType(200);

/// Food groups of the test species: berries for the bluebell, foliage for the elm stages.
pub const BERRIES: u32 = 1;
pub const FOLIAGE: u32 = 1 << 4;
/// The deer counts as this group when eaten.
pub const VENISON: u32 = 1 << 6;

/// The standard test table: a few of each category with retail numbers.
pub fn tables() -> Tables {
    builder().build()
}

/// The standard test table's builder, for tests that add to it.
pub fn builder() -> TableBuilder {
    let mut b = TableBuilder::default();
    let elm = |price, offspring, next_stage| Natural {
        offspring,
        attracts: 127,
        rain: 2,
        next_stage,
        food: FOLIAGE,
        ..Natural::new(TREE, LAND, price)
    };
    b.natural(1, "Am Elm (sap)", elm(0, 0, 2), false)
        .natural(2, "Am Elm (pole)", elm(0, 1, 3), false)
        .natural(3, "American Elm", elm(50, 1, 0), true)
        .natural(77, "Bluebell", Natural { food: BERRIES, ..Natural::new(FLOWER, LAND, 15) }, true)
        .natural(79, "Cattail", Natural::new(FLOWER, SHALLOW, 15), true)
        .natural(91, "Water Lily", Natural::new(FLOWER, DEEP, 15), true)
        .natural(
            111,
            "Deer",
            Natural { offspring: 111, food: VENISON, ..Natural::new(MAMMAL, LAND, 100) },
            true,
        )
        .natural(127, "Tree Squirrel", Natural::new(MAMMAL, LAND, 50), true)
        .natural(
            134,
            "Mallard Duck",
            Natural { offspring: 197, ..Natural::new(BIRD | FLIES, 7, 50) },
            true,
        )
        .natural(
            172,
            "Snapping Turtle",
            Natural { offspring: 200, ..Natural::new(REPTILE, LAND, 50) },
            true,
        )
        .natural_kind(
            197,
            6,
            "Mallard (water)",
            Natural { offspring: 134, ..Natural::new(BIRD, DEEP, 50) },
            false,
        )
        .natural_kind(
            200,
            6,
            "Snp Turtle (water)",
            Natural { offspring: 172, ..Natural::new(REPTILE, DEEP, 50) },
            false,
        )
        .structure(173, 1, "Dirt Path", 7, 50, 0, 0, (0, 0), true)
        .structure(174, 0, "Packed Earth", LAND, 25, 0, 0, (0, 0), true)
        .structure(175, 7, "Water", LAND, 100, 0, 0, (0, 0), true)
        .structure(177, 0, "Swingset", LAND, 100, 2, 1, (0, 1), true)
        .structure(181, 0, "Merry-Go-Round", LAND, 200, 4, 1, (-1, -2), true)
        .structure(187, 0, "Bench", LAND, 100, 0, 1, (1, 0), true)
        .structure(188, 8, "Garbage", LAND, 0, 0, 0, (0, 0), false)
        .structure(189, 2, "Garbage Dump", LAND, 0, 5, 0, (0, 0), false)
        .structure(190, 3, "Fire (ground)", LAND, 0, 0, 0, (0, 0), false)
        .structure(203, 9, "Ranger Award", LAND, 0, 0, 1, (0, 0), true)
        .structure(204, 9, "Rizzo Award", LAND, 0, 0, 1, (0, 0), true)
        .images(77, true, false)
        .images(1, false, true);
    b
}

pub fn tile(x: i32, y: i32) -> Tile {
    Tile::new(x, y).unwrap()
}

/// A sim with an open Easy park on an all-land map.
pub fn park() -> Sim {
    park_with(tables())
}

/// A sim with no subsystems: the core's rules alone (the subsystems test their own).
pub fn bare(tables: Tables, seed: u32) -> Sim {
    Sim::with_subsystems(tables, seed, Vec::new)
}

pub fn park_with(tables: Tables) -> Sim {
    open_park(Sim::new(tables, 7))
}

/// [`park`] with no subsystems, for core bookkeeping that the subsystems' random draws
/// would disturb.
pub fn bare_park() -> Sim {
    open_park(bare(tables(), 7))
}

fn open_park(mut sim: Sim) -> Sim {
    sim.apply(Command::NewPark {
        name: "Test".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::ContinentalWarm,
    });
    sim
}

/// Sets tiles' levels directly (no rules), with edges recomputed from true neighbours.
pub fn set_levels(sim: &mut Sim, tiles: &[(Tile, Level)]) {
    for &(t, level) in tiles {
        let old = sim.view().terrain(t);
        sim.view_mut().set_terrain(t, Terrain { level, moist: level.is_water(), ..old });
    }
    for t in Tile::all() {
        let view = sim.view();
        let edges = crate::terrain::edit_edges(|x| view.level(x), t);
        let old = view.terrain(t);
        sim.view_mut().set_terrain(t, Terrain { edges, ..old });
    }
}

pub fn place(sim: &mut Sim, object_type: ObjectType, t: Tile) -> Vec<Event> {
    sim.apply(Command::Place { object_type, tile: t })
}

/// The handle of the object or creature a `Placed` event reports.
pub fn placed_id(events: &[Event]) -> ObjectId {
    events
        .iter()
        .find_map(|e| match e {
            Event::Placed { id, .. } => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("nothing placed: {events:?}"))
}

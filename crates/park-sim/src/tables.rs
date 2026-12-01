//! The game data the sim needs, separated from the archives so tests can build it by hand.

use std::collections::BTreeMap;

use park_assets::GameData;
use park_formats::anim_def::AnimDef;
use park_formats::object_table::{Category, ObjectRecord, ObjectTable, SpecialKind, resource};

use crate::object::ObjectType;
use crate::tile::Tile;

/// The first alien picture's sprite (`hazards.md` §5: `COMPUTER.SPD` sprite group 14000).
pub const ALIEN_PICTURE_BASE: u32 = 14_000;
/// The number of alien pictures (entries 0–25).
pub const ALIEN_PICTURES: u32 = 26;

/// One alien picture (`hazards.md` §5): the map tiles its opaque pixels cover, pixel
/// (*c*, *r*) on tile (*c*, *r*), in row order and left to right.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AlienPicture {
    pub tiles: Vec<Tile>,
}

impl AlienPicture {
    /// The picture of a sprite's opacity mask (`width` pixels per row, row-major); pixels
    /// off the map are dropped.
    pub fn from_mask(width: usize, opaque: &[bool]) -> Self {
        let tiles = opaque
            .iter()
            .enumerate()
            .filter(|&(_, &o)| o)
            .filter_map(|(i, _)| {
                let x = i32::try_from(i % width.max(1)).ok()?;
                let y = i32::try_from(i / width.max(1)).ok()?;
                Tile::new(x, y)
            })
            .collect();
        Self { tiles }
    }
}

/// Which optional images a type has. The game checks these once at load; they decide whether
/// a type is buyable (card), seasonal, and whether a dead plant stays on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[expect(clippy::struct_excessive_bools, reason = "four independent existence flags")]
pub struct Art {
    /// 8000 + *N*: the type has a card, so it's buyable.
    pub card: bool,
    /// 6000 + *N*.
    pub autumn: bool,
    /// 7000 + *N*.
    pub winter: bool,
    /// 4000 + *N*.
    pub dead: bool,
}

/// Object table, art flags and animation definitions, plus the links between types derived
/// from them (tree stages, water forms).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tables {
    pub objects: ObjectTable,
    pub art: BTreeMap<ObjectType, Art>,
    /// By object type (0 = visitor).
    pub anims: BTreeMap<ObjectType, AnimDef>,
    /// The alien pictures by entry (0–25; a missing sprite is an empty picture). Empty in
    /// tables built by hand unless a test sets them.
    pub alien_pictures: Vec<AlienPicture>,
    links: Links,
    /// Precomputed table-order list of types (avoids allocating per tick).
    type_list: Vec<ObjectType>,
    /// Precomputed food-group bitmask per `ObjectType` (indexed by `object_type.0`).
    food_groups: Vec<u32>,
}

/// Tree stages and water forms, derived once from the object table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Links {
    /// Every tree stage → its line's mature stage (the last one reached by following "next
    /// stage"; a mature tree maps to itself).
    mature: BTreeMap<ObjectType, ObjectType>,
    /// Land form → water form, for the four species with one.
    water: BTreeMap<ObjectType, ObjectType>,
    /// Water form → land form.
    land: BTreeMap<ObjectType, ObjectType>,
}

impl Links {
    fn new(objects: &ObjectTable, art: &BTreeMap<ObjectType, Art>) -> Self {
        let resolve = |n: u32| objects.resolve(n).map(|r| ObjectType(r.id));
        let mut links = Self::default();
        for r in objects.records() {
            let t = ObjectType(r.id);
            if r.category == Category::Tree {
                let mut stage = t;
                // A stage chain is three long in the data; the bound only stops a cycle.
                for _ in 0..objects.len() {
                    let next = objects
                        .get(stage.0)
                        .and_then(|s| s.body.growth())
                        .and_then(|g| resolve(g.next_stage))
                        .filter(|&n| n != stage);
                    match next {
                        Some(n) => stage = n,
                        None => break,
                    }
                }
                links.mature.insert(t, stage);
            }
            // A land form: a card whose offspring is a different type of special kind 6.
            let has_card = art.get(&t).is_some_and(|a| a.card);
            let water = r.body.natural().and_then(|n| resolve(n.offspring)).filter(|&o| {
                o != t
                    && objects.get(o.0).is_some_and(|w| w.special_kind() == SpecialKind::WaterForm)
            });
            if let Some(w) = water.filter(|_| has_card) {
                links.water.insert(t, w);
                links.land.insert(w, t);
            }
        }
        links
    }
}

impl Tables {
    pub fn new(
        objects: ObjectTable,
        art: BTreeMap<ObjectType, Art>,
        anims: BTreeMap<ObjectType, AnimDef>,
    ) -> Self {
        let links = Links::new(&objects, &art);
        let type_list: Vec<ObjectType> =
            objects.records().iter().map(|r| ObjectType(r.id)).collect();
        let max_id = objects.records().iter().map(|r| usize::from(r.id)).max().unwrap_or(0);
        let mut food_groups = vec![0u32; max_id + 1];
        for r in objects.records() {
            if let Some(n) = r.body.natural()
                && let Some(slot) = food_groups.get_mut(usize::from(r.id))
            {
                *slot = n.food_groups;
            }
        }
        Self { objects, art, anims, alien_pictures: Vec::new(), links, type_list, food_groups }
    }

    pub fn from_game_data(data: &GameData) -> Self {
        let objects = data.objects().clone();
        let mut art = BTreeMap::new();
        let mut anims = BTreeMap::new();
        if let Some(def) = data.anim_def_for(0) {
            anims.insert(ObjectType::VISITOR, def.clone());
        }
        for record in objects.records() {
            let n = record.id;
            art.insert(
                ObjectType(n),
                Art {
                    card: data.has_sprite(resource::card_sprite(n)),
                    autumn: data.has_sprite(resource::autumn_sprite(n)),
                    winter: data.has_sprite(resource::winter_sprite(n)),
                    dead: data.has_sprite(resource::dead_sprite(n)),
                },
            );
            if let Some(def) = data.anim_def_for(n) {
                anims.insert(ObjectType(n), def.clone());
            }
        }
        let mut tables = Self::new(objects, art, anims);
        tables.alien_pictures = (0..ALIEN_PICTURES)
            .map(|p| {
                data.sprite(ALIEN_PICTURE_BASE + p).map_or_else(AlienPicture::default, |s| {
                    AlienPicture::from_mask(usize::from(s.width), s.opacity())
                })
            })
            .collect();
        tables
    }

    /// Every type in the table, in table order.
    pub fn types(&self) -> impl Iterator<Item = ObjectType> + '_ {
        self.type_list.iter().copied()
    }

    /// Every type in the table as a slice, in table order.
    pub fn type_list(&self) -> &[ObjectType] {
        &self.type_list
    }

    /// The natural food-group bitmask for `object_type` (0 for non-natural / unknown types).
    pub fn food_groups(&self, object_type: ObjectType) -> u32 {
        self.food_groups.get(usize::from(object_type.0)).copied().unwrap_or(0)
    }

    /// A tree stage's mature stage (the last stage of its line, `plants.md`: next stage 0);
    /// `None` for types that aren't trees.
    pub fn mature_stage(&self, object_type: ObjectType) -> Option<ObjectType> {
        self.links.mature.get(&object_type).copied()
    }

    /// The stages of the tree line whose mature stage is `mature`, in table order (the
    /// mature stage included); empty if `mature` isn't a mature tree.
    pub fn stages(&self, mature: ObjectType) -> Vec<ObjectType> {
        if self.mature_stage(mature) != Some(mature) {
            return Vec::new();
        }
        self.links.mature.iter().filter(|&(_, &m)| m == mature).map(|(&t, _)| t).collect()
    }

    /// The water form of a land species (Mallard Duck, Loon, Swan, Snapping Turtle).
    pub fn water_form(&self, land: ObjectType) -> Option<ObjectType> {
        self.links.water.get(&land).copied()
    }

    /// The land form of a water form (types 197–200 in the data).
    pub fn land_form(&self, water: ObjectType) -> Option<ObjectType> {
        self.links.land.get(&water).copied()
    }

    /// The type a type reports as: a tree stage as its mature stage, a water form as its
    /// land form, anything else as itself (`animals.md` §13, `plants.md` §11, `rizzo.md`
    /// §10). Cause tallies and the microphone use it.
    pub fn report_type(&self, object_type: ObjectType) -> ObjectType {
        self.mature_stage(object_type)
            .or_else(|| self.land_form(object_type))
            .unwrap_or(object_type)
    }

    pub fn record(&self, object_type: ObjectType) -> Option<&ObjectRecord> {
        self.objects.get(object_type.0)
    }

    pub fn art(&self, object_type: ObjectType) -> Art {
        self.art.get(&object_type).copied().unwrap_or_default()
    }

    pub fn anim(&self, object_type: ObjectType) -> Option<&AnimDef> {
        self.anims.get(&object_type)
    }
}

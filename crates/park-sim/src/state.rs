//! The sim's whole mutable state ([`State`]) and the context rules run in ([`World`]).
//!
//! Everything in `State` is saved (`save.rs`) except the MERRYMERRY flag and the free units;
//! `Sim::state_hash` covers the save and those two. Rules are
//! methods on `World`, spread over one module per concern (`place`, `remove`, `terrain`,
//! `paths`, `cards`, `arrivals`, `weekly`).

use std::collections::BTreeMap;

use park_formats::object_table::{Category, ObjectRecord, SpecialKind};

use crate::command::{Event, Removal};
use crate::money::Money;
use crate::object::{ObjectId, ObjectType};
use crate::rng::Rng;
use crate::tables::Tables;
use crate::tile::{Level, Tile};
use crate::view::ParkView;

/// Per-individual life state of a plant or animal (`objects.md`: health and age). Created at
/// full health and age 0 when the individual appears; the weekly ecology (wave 3) changes it.
/// Structures have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Individual {
    /// 0 … the type's max health.
    pub health: u8,
    /// Age in weeks.
    pub age: u32,
}

/// The complete state of a tile, as the invalid-terrain hint compares it (`objects.md`,
/// Natural species step 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileState {
    pub level: Level,
    pub edges: u8,
    pub moist: bool,
    pub developed: bool,
    pub occupied: bool,
}

/// The run of invalid-terrain attempts on land with the same tile state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct HintCounter {
    pub last: Option<TileState>,
    pub count: u32,
}

/// Everything the sim keeps between commands and ticks, except the tables and subsystems.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub view: ParkView,
    pub rng: Rng,
    /// The seed given to `Sim::new` (kept for dumps; the generator state is `rng`).
    pub seed: u32,
    /// Ticks into the current week, 0 … 39.
    pub tick_in_week: u32,
    /// A park has been started (`NewPark`) or loaded; before that, only setup commands work.
    pub park_open: bool,
    pub individuals: BTreeMap<ObjectId, Individual>,
    pub hint: HintCounter,
    /// The arrival queue: types waiting to arrive, newest first (a stack, `arrivals.rs`).
    pub arrivals: Vec<ObjectType>,
    /// The MERRYMERRY cheat was typed: the Merry-Go-Round is available at $200. Not saved;
    /// cleared by `NewMap`, `NewPark` and loading (`objects.md`, MERRYMERRY).
    pub merry: bool,
}

impl State {
    pub fn new(seed: u32) -> Self {
        Self {
            view: ParkView::new(),
            rng: Rng::new(seed),
            seed,
            tick_in_week: 0,
            park_open: false,
            individuals: BTreeMap::new(),
            hint: HintCounter::default(),
            arrivals: Vec::new(),
            merry: false,
        }
    }
}

/// What a rule runs against: the tables, the state, and the events produced so far.
#[derive(Debug)]
pub struct World<'a> {
    pub tables: &'a Tables,
    pub state: &'a mut State,
    pub events: Vec<Event>,
}

/// A fixed object of this type is a structure that occupies land: People Stuff (and the
/// other category-8 specials) except the ground coverings (Dirt Path, Packed Earth, Garbage).
pub fn is_structure(tables: &Tables, object_type: ObjectType) -> bool {
    !object_type.is_ground_covering()
        && tables.record(object_type).is_some_and(|r| {
            r.category == Category::PeopleStuff && r.special_kind() != SpecialKind::DirtPath
        })
}

pub fn is_path(tables: &Tables, object_type: ObjectType) -> bool {
    tables.record(object_type).is_some_and(|r| r.special_kind() == SpecialKind::DirtPath)
}

/// The type a record field names (offspring, attracts, next stage), if it resolves.
pub fn resolve(tables: &Tables, number: u32) -> Option<ObjectType> {
    tables.objects.resolve(number).map(|r| ObjectType(r.id))
}

impl<'a> World<'a> {
    pub fn new(tables: &'a Tables, state: &'a mut State) -> Self {
        Self { tables, state, events: Vec::new() }
    }

    pub fn view(&self) -> &ParkView {
        &self.state.view
    }

    pub fn record(&self, object_type: ObjectType) -> Option<&'a ObjectRecord> {
        self.tables.record(object_type)
    }

    pub fn emit(&mut self, event: Event) {
        self.events.push(event);
    }

    /// Occupied land: a land tile inside a structure's footprint (not a ground covering).
    pub fn is_occupied(&self, tile: Tile) -> bool {
        let tables = self.tables;
        self.state.view.is_occupied(tile, |t| is_structure(tables, t))
    }

    /// Developed land: a land tile under a path or inside a structure's footprint.
    pub fn is_developed(&self, tile: Tile) -> bool {
        let view = &self.state.view;
        view.level(tile) == Level::Land
            && view.object_at(tile).and_then(|id| view.object(id)).is_some_and(|o| {
                self.record(o.object_type).is_some_and(|r| r.category == Category::PeopleStuff)
            })
    }

    /// Whether `object_type`'s terrain mask includes the tile's level.
    pub fn terrain_allows(&self, tile: Tile, object_type: ObjectType) -> bool {
        let bit = self.state.view.level(tile).mask_bit();
        self.record(object_type).is_some_and(|r| r.accepts_terrain(bit))
    }

    /// A tile accepts a type when the terrain allows it and the tile isn't occupied land.
    pub fn accepts(&self, tile: Tile, object_type: ObjectType) -> bool {
        self.terrain_allows(tile, object_type) && !self.is_occupied(tile)
    }

    pub fn tile_state(&self, tile: Tile) -> TileState {
        let t = self.state.view.terrain(tile);
        TileState {
            level: t.level,
            edges: t.edges,
            moist: t.moist,
            developed: self.is_developed(tile),
            occupied: self.is_occupied(tile),
        }
    }

    /// The number of individuals (fixed objects and creatures, dead plants included) of a
    /// type in the park.
    pub fn population(&self, object_type: ObjectType) -> usize {
        let view = &self.state.view;
        view.objects().filter(|(_, o)| o.object_type == object_type).count()
            + view.creatures().filter(|(_, c)| c.object_type == object_type).count()
    }

    /// Sets the money, emitting `MoneyChanged` if it changed.
    pub fn set_money(&mut self, money: Money) {
        if self.state.view.money != money {
            self.state.view.money = money;
            self.emit(Event::MoneyChanged(money));
        }
    }

    /// Removes a fixed object (its whole footprint) and its individual state, and updates
    /// the path joins around it.
    pub fn remove_object(&mut self, id: ObjectId, cause: Removal) {
        let entrance = self.entrance(id);
        let Some(object) = self.state.view.remove_object(id) else { return };
        self.state.individuals.remove(&id);
        self.emit(Event::Removed { id, object_type: object.object_type, cause });
        let mut touched: Vec<Tile> = object.tiles().collect();
        touched.extend(entrance);
        self.refresh_joins_around(&touched);
    }

    pub fn remove_creature(&mut self, id: ObjectId, cause: Removal) {
        let Some(creature) = self.state.view.remove_creature(id) else { return };
        self.state.individuals.remove(&id);
        self.emit(Event::Removed { id, object_type: creature.object_type, cause });
    }

    /// Gives a new plant or animal its full health and age 0.
    pub fn add_individual(&mut self, id: ObjectId, object_type: ObjectType) {
        let health = self.record(object_type).map_or(1, |r| r.common.max_health);
        self.state.individuals.insert(id, Individual { health, age: 0 });
    }
}

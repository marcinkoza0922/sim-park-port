//! The SimPark simulation: headless and deterministic.
//!
//! The shell sends [`Command`]s and calls [`Sim::tick`] once per 125 ms frame while the park
//! view is open; the renderer draws [`Sim::view`]. Design and the decisions this crate is
//! held to (tick and week, randomness, determinism, who owns what): `docs/design/sim.md`.
//!
//! Layout: `state::State` holds everything that is saved; rules are methods on
//! `state::World`, one module per concern (`place`, `remove`, `terrain`, `paths`, `cards`,
//! `arrivals`, `weekly`); `mapgen` makes new maps; `save` is our own format.

mod arrivals;
mod cards;
mod clock;
mod command;
mod mapgen;
mod money;
mod motion;
mod object;
mod paths;
mod place;
mod remove;
mod rng;
mod save;
mod state;
mod tables;
mod terrain;
mod tile;
mod view;
mod weekly;

#[cfg(test)]
mod tests;

use park_formats::object_table::Category;

pub use arrivals::QUEUE_LEN;
pub use cards::{MERRY_GO_ROUND, MERRY_PRICE, RANGER_AWARD, RIZZO_AWARD};
pub use clock::{
    Calendar, Climate, Rainfall, START_STEP, STEPS_PER_MONTH, STEPS_PER_YEAR, Season, TICK_MS,
    TICKS_PER_WEEK, Vegetation, cold_level,
};
pub use command::{Card, Command, Event, Rating, Refusal, Removal};
pub use mapgen::{edge_mask, generate as generate_map};
pub use money::{
    Budget, CHEAT_MONEY, Difficulty, MONEY_CAP, Money, REVENUE_PER_VISITOR, RangerClass, year_end,
};
pub use motion::{Motion, TurnState};
pub use object::{
    ColourSet, Creature, InUse, Look, ObjectId, ObjectType, PROGRESS_CENTRE, PROGRESS_MAX,
    PlacedObject, UsePhase,
};
pub use place::HINT_AFTER;
pub use rng::Rng;
pub use save::VERSION as SAVE_VERSION;
pub use state::{Individual, TileState};
pub use tables::{Art, Tables};
pub use tile::{Dir, Level, MAP_SIZE, TILE_COUNT, Terrain, Tile};
pub use view::{Layers, ObjectState, ParkView, PlaceError};

use state::{HintCounter, State, World};
use weekly::Subsystem;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoadError {
    #[error("not a saved park")]
    BadMagic,
    #[error("saved by an unsupported version {0}")]
    Version(u32),
    #[error("corrupt save: {0}")]
    Corrupt(String),
}

/// The simulation.
#[derive(Debug, Clone)]
pub struct Sim {
    tables: Tables,
    state: State,
    /// The wave-3 subsystems, in run order (`weekly::registry`).
    subsystems: Vec<Box<dyn Subsystem>>,
}

impl Sim {
    /// A sim with an empty all-land map and no park, seeded for map generation and
    /// everything random.
    pub fn new(tables: Tables, seed: u32) -> Self {
        Self { tables, state: State::new(seed), subsystems: weekly::registry() }
    }

    pub fn tables(&self) -> &Tables {
        &self.tables
    }

    pub fn view(&self) -> &ParkView {
        &self.state.view
    }

    /// Mutable access to the park for tools and tests (synthetic parks, scenario setup).
    /// Edits bypass the rules: masks, joins and indexes are the caller's to keep consistent.
    pub fn view_mut(&mut self) -> &mut ParkView {
        &mut self.state.view
    }

    /// The seed given to [`Sim::new`].
    pub fn seed(&self) -> u32 {
        self.state.seed
    }

    /// The random generator's current state.
    pub fn rng_state(&self) -> u32 {
        self.state.rng.state()
    }

    /// Ticks into the current week, 0 … [`TICKS_PER_WEEK`] − 1.
    pub fn tick_in_week(&self) -> u32 {
        self.state.tick_in_week
    }

    /// Whether a park is running (started or loaded). Before that only setup commands work.
    pub fn park_open(&self) -> bool {
        self.state.park_open
    }

    /// Health and age of a plant or animal.
    pub fn individual(&self, id: ObjectId) -> Option<Individual> {
        self.state.individuals.get(&id).copied()
    }

    /// Types waiting to arrive, newest first: the queue is a stack, and the weekly arrival
    /// takes the first entry (`objects.md`, Attraction and arrivals).
    pub fn arrival_queue(&self) -> &[ObjectType] {
        &self.state.arrivals
    }

    /// Whether the MERRYMERRY cheat has been typed since this park was started or opened. It
    /// isn't saved, and `NewMap`, `NewPark` and opening a park clear it (`objects.md`,
    /// MERRYMERRY).
    pub fn merry_cheat(&self) -> bool {
        self.state.merry
    }

    /// Whether `object_type`'s card is available (card picture, ranger class, cheat).
    pub fn is_available(&self, object_type: ObjectType) -> bool {
        cards::available(&self.tables, &self.state, object_type)
    }

    /// The invalid-terrain attempts counted so far for Rizzo's hint (`objects.md`, Natural
    /// species step 4). It keeps counting past [`HINT_AFTER`] until Rizzo acts on the hint.
    pub fn terrain_hint_count(&self) -> u32 {
        self.state.hint.count
    }

    /// The list price of `object_type`, ignoring free units.
    pub fn price(&self, object_type: ObjectType) -> Money {
        cards::price(&self.tables, &self.state, object_type)
    }

    /// The climate suitability of `object_type` in this park's climate.
    pub fn rating(&self, object_type: ObjectType) -> Option<Rating> {
        Some(cards::rating(self.tables.record(object_type)?, self.state.view.climate))
    }

    /// The entrance tile of fixed object `id`, if its type has one on the map.
    pub fn entrance(&self, id: ObjectId) -> Option<Tile> {
        paths::entrance_of(&self.tables, self.state.view.object(id)?)
    }

    /// Occupied land: a land tile inside a structure's footprint (not a ground covering).
    pub fn is_occupied(&self, tile: Tile) -> bool {
        let tables = &self.tables;
        self.state.view.is_occupied(tile, |t| state::is_structure(tables, t))
    }

    /// Developed land: a land tile under a path or a structure's footprint.
    pub fn is_developed(&self, tile: Tile) -> bool {
        let view = &self.state.view;
        view.level(tile) == Level::Land
            && view.object_at(tile).and_then(|id| view.object(id)).is_some_and(|o| {
                let record = self.tables.record(o.object_type);
                record.is_some_and(|r| r.category == Category::PeopleStuff)
            })
    }

    /// Applies one command and returns what happened.
    pub fn apply(&mut self, command: Command) -> Vec<Event> {
        let mut world = World::new(&self.tables, &mut self.state);
        match command {
            Command::NewMap => {
                let terrain = mapgen::generate(&mut world.state.rng);
                let mut view = ParkView::new();
                for (t, terrain) in Tile::all().zip(terrain) {
                    view.set_terrain(t, terrain);
                }
                reset_park(world.state, view);
                world.state.park_open = false;
                world.emit(Event::MapGenerated);
            }
            Command::NewPark { name, difficulty, climate } => {
                new_park(world.state, name, difficulty, climate);
                world.emit(Event::ParkStarted);
                // The first week starts with the park: its climate update runs now.
                weekly::climate_update(&mut world);
            }
            Command::Place { object_type, tile } => world.place(object_type, tile),
            Command::Bulldoze { tile, target } => world.bulldoze(tile, target),
            Command::Net { target } => world.net(target),
            // The microphone report (Rizzo, visitor remarks) is wave 3; it changes nothing.
            Command::Microphone { .. } => {}
            Command::CardsShown(types) => {
                for t in types {
                    cards::use_free_unit(world.state, t);
                }
            }
            Command::SetPaused(paused) => {
                world.state.view.paused = paused;
                world.emit(Event::Paused(paused));
            }
            Command::SetLayers(layers) => world.state.view.layers = layers,
            Command::Cheat(word) => {
                if world.state.park_open {
                    world.cheat(&word);
                }
            }
        }
        world.events
    }

    /// Advances one 125 ms tick. Nothing happens while paused or before a park is open. On
    /// a week's last tick the rest of the week's work runs, the step advances, and the next
    /// week's climate update runs.
    pub fn tick(&mut self) -> Vec<Event> {
        if !self.state.park_open || self.state.view.paused {
            return Vec::new();
        }
        self.state.tick_in_week += 1;
        if self.state.tick_in_week < TICKS_PER_WEEK {
            return Vec::new();
        }
        self.state.tick_in_week = 0;
        let mut world = World::new(&self.tables, &mut self.state);
        weekly::run_week(&mut world, &mut self.subsystems);
        world.events
    }

    /// The cards a category tool shows, in strip order.
    pub fn cards(&self, category: Category) -> Vec<Card> {
        cards::cards(&self.tables, &self.state, category)
    }

    /// A hash of the whole sim state (FNV-1a over [`Self::save`] followed by what a save
    /// leaves out: MERRYMERRY and the free units): equal on every platform for the same seed
    /// and commands.
    pub fn state_hash(&self) -> u64 {
        let mut bytes = self.save();
        bytes.extend(save::session(&self.state));
        fnv1a(&bytes)
    }

    /// Serializes the park in our own format (decision D5; `docs/design/sim.md`).
    pub fn save(&self) -> Vec<u8> {
        save::save(&self.state, &self.subsystems)
    }

    /// Restores a park written by [`Self::save`] in a new session: no free units, as after
    /// a restart of the original.
    pub fn load(tables: Tables, bytes: &[u8]) -> Result<Self, LoadError> {
        let mut subsystems = weekly::registry();
        let state = save::load(bytes, &mut subsystems)?;
        Ok(Self { tables, state, subsystems })
    }

    /// Park > Open within this session: replaces the park with one written by
    /// [`Self::save`], keeping the session's free units (`objects.md`: they aren't saved, and
    /// Open doesn't reset them). On error the sim is unchanged.
    pub fn open(&mut self, bytes: &[u8]) -> Result<(), LoadError> {
        let mut subsystems = weekly::registry();
        let mut state = save::load(bytes, &mut subsystems)?;
        state.view.free_units = std::mem::take(&mut self.state.view.free_units);
        self.state = state;
        self.subsystems = subsystems;
        Ok(())
    }
}

/// FNV-1a, 64-bit.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Replaces the park with `view`, clearing everything that belongs to a park. The session's
/// free units carry over (`objects.md`: neither Park > New nor Open resets them), and the
/// MERRYMERRY cheat is lost (the ranger-class unlocks are reapplied at every park start).
fn reset_park(state: &mut State, mut view: ParkView) {
    view.free_units = std::mem::take(&mut state.view.free_units);
    state.view = view;
    state.tick_in_week = 0;
    state.individuals.clear();
    state.arrivals.clear();
    state.hint = HintCounter::default();
    state.merry = false;
}

/// Starts a park on the current terrain: R1's starting money and budget, the start step, and
/// R2's start origin. The caller then runs the first week's climate update.
fn new_park(state: &mut State, name: String, difficulty: Difficulty, climate: Climate) {
    let mut view = ParkView::new();
    for t in Tile::all() {
        view.set_terrain(t, state.view.terrain(t));
    }
    view.name = name;
    view.difficulty = difficulty;
    view.climate = climate;
    view.money = difficulty.starting_money();
    view.budget = Budget::new_game(difficulty);
    view.start_origin = mapgen::start_origin(&mut state.rng, |t| view.level(t));
    reset_park(state, view);
    state.park_open = true;
}

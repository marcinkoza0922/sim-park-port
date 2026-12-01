//! The SimPark simulation: headless and deterministic.
//!
//! The shell sends [`Command`]s and calls [`Sim::tick`] once per 125 ms frame while the park
//! view is open; the renderer draws [`Sim::view`]. Design and the decisions this crate is
//! held to (tick and week, randomness, determinism, who owns what, the wave 3 contract):
//! `docs/design/sim.md`.
//!
//! Layout: `state::State` holds the park (saved) and the session (not saved); rules are
//! methods on `state::World`, one module per concern (`place`, `remove`, `terrain`, `paths`,
//! `cards`, `arrivals`, `spawn`, `food`, `weekly`, `tick`, `evaluation`); shared wave 3
//! storage is in `history`, `tallies`, `mailbox` and `session`; the subsystems plug in through
//! [`Subsystem`]; `mapgen` makes new maps; `save` is our own format. [`Sim`]'s command
//! dispatch is in `apply`, its read accessors in `access`.

mod access;
mod animals;
mod apply;
mod arrivals;
mod cards;
mod clock;
mod command;
mod evaluation;
pub mod events;
mod food;
mod hazards;
mod history;
mod mailbox;
mod mapgen;
mod money;
mod motion;
mod object;
mod paths;
mod place;
mod plants;
mod prk_import;
mod remove;
mod rizzo;
mod rng;
mod save;
mod session;
mod spawn;
mod state;
mod subsystem;
mod tables;
mod tallies;
mod terrain;
mod tick;
mod tile;
mod view;
pub mod visitors;
mod weekly;

#[cfg(test)]
mod tests;

pub use animals::{AnimalReport, FoodCensus, animal_report, food_types_present};
pub use arrivals::QUEUE_LEN;
pub use cards::{MERRY_GO_ROUND, MERRY_PRICE, RANGER_AWARD, RIZZO_AWARD};
pub use clock::{
    Calendar, Climate, Rainfall, START_STEP, STEPS_PER_MONTH, STEPS_PER_YEAR, Season, TICK_MS,
    TICKS_PER_WEEK, Vegetation, cold_level,
};
pub use command::{
    Appearance, AppearanceSide, Card, Command, Event, GraphSlots, Rating, Refusal, Removal,
    SnackScene,
};
pub use evaluation::{
    Census, EVALUATION_MS, Evaluation, RizzoScheduler, RizzoTry, RunningTotals, Source, Sources,
    Stage,
};
pub use food::GARBAGE_BIT;
pub use history::{GRAPH_POINTS, GraphYears, Histories, History, RING_LENS};
pub use mailbox::{MAILBOX_LEN, MailAction, MailId, Mailbox, Message};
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
pub use save::{Reader, Writer};
pub use session::{DisasterKind, Screen, Session, ViewRect};
pub use spawn::OnAdded;
pub use state::{HintCounter, Individual, State, TileState, World};
pub use subsystem::Subsystem;
pub use tables::{ALIEN_PICTURE_BASE, ALIEN_PICTURES, AlienPicture, Art, Tables};
pub use tallies::{Cause, Tallies, Tally};
pub use tile::{Dir, Level, MAP_SIZE, TILE_COUNT, Terrain, Tile};
pub use view::{Layers, ObjectState, ParkView, PlaceError};
pub use weekly::Phase;

use subsystem::{restore_sessions, session_bytes};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoadError {
    #[error("not a saved park")]
    BadMagic,
    #[error("saved by an unsupported version {0}")]
    Version(u32),
    #[error("corrupt save: {0}")]
    Corrupt(String),
}

/// Where a sim gets fresh subsystems: `weekly::registry`, or a test's probes.
#[derive(Clone)]
struct Registry(std::sync::Arc<dyn Fn() -> Vec<Box<dyn Subsystem>> + Send + Sync>);

impl Default for Registry {
    fn default() -> Self {
        Self(std::sync::Arc::new(weekly::registry))
    }
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Registry")
    }
}

impl Registry {
    fn build(&self) -> Vec<Box<dyn Subsystem>> {
        (self.0)()
    }
}

/// The simulation.
#[derive(Debug, Clone)]
pub struct Sim {
    tables: Tables,
    state: State,
    /// The wave-3 subsystems, in run order (`weekly::registry`).
    subsystems: Vec<Box<dyn Subsystem>>,
    registry: Registry,
}

impl Sim {
    /// A sim with an empty all-land map and no park, seeded for map generation and
    /// everything random. A new session.
    pub fn new(tables: Tables, seed: u32) -> Self {
        Self::with_registry(tables, seed, Registry::default())
    }

    fn with_registry(tables: Tables, seed: u32, registry: Registry) -> Self {
        Self { tables, state: State::new(seed), subsystems: registry.build(), registry }
    }

    /// A sim whose subsystems come from `registry` instead of `weekly::registry` (tests).
    #[cfg(test)]
    pub(crate) fn with_subsystems(
        tables: Tables,
        seed: u32,
        registry: impl Fn() -> Vec<Box<dyn Subsystem>> + Send + Sync + 'static,
    ) -> Self {
        Self::with_registry(tables, seed, Registry(std::sync::Arc::new(registry)))
    }

    /// Advances one 125 ms tick (`tick.rs`): the creature tick, the week's work on its last
    /// tick, the disaster roll after it, then the evaluation test. Nothing happens while
    /// paused or before a park is open.
    pub fn tick(&mut self) -> Vec<Event> {
        if !self.state.park_open || self.state.view.paused {
            return Vec::new();
        }
        let mut world = World::new(&self.tables, &mut self.state);
        tick::run(&mut world, &mut self.subsystems);
        world.events
    }

    /// A hash of the whole sim state (FNV-1a over [`Self::save`] followed by what a save
    /// leaves out: the free units and the session, the subsystems' included): equal on every
    /// platform for the same seed and commands.
    pub fn state_hash(&self) -> u64 {
        let mut bytes = self.save();
        bytes.extend(save::session(&self.state, &self.subsystems));
        fnv1a(&bytes)
    }

    /// Serializes the park in our own format (decision D5; `docs/design/sim.md`).
    pub fn save(&self) -> Vec<u8> {
        save::save(&self.state, &self.subsystems)
    }

    /// Restores a park written by [`Self::save`] in a new session: no free units, a fresh
    /// session clock, and *I* = the park's identified species, as after a restart of the
    /// original.
    pub fn load(tables: Tables, bytes: &[u8]) -> Result<Self, LoadError> {
        Self::load_with(tables, bytes, Registry::default())
    }

    fn load_with(tables: Tables, bytes: &[u8], registry: Registry) -> Result<Self, LoadError> {
        let mut subsystems = registry.build();
        let mut state = save::load(bytes, &mut subsystems)?;
        state.session.park_changed();
        state.session.identified_count = count(state.identified.len());
        Ok(Self { tables, state, subsystems, registry })
    }

    /// [`Self::load`] with this sim's registry (tests with probe subsystems).
    #[cfg(test)]
    pub(crate) fn reload(&self, bytes: &[u8]) -> Result<Self, LoadError> {
        Self::load_with(self.tables.clone(), bytes, self.registry.clone())
    }

    /// Park > Open within this session: replaces the park with one written by
    /// [`Self::save`], keeping the session (free units, clock, *I* plus the park's
    /// identified species, Rizzo, the subsystems' session state; `objects.md`, `events.md`
    /// §2). MERRYMERRY is lost. On error the sim is unchanged.
    pub fn open(&mut self, bytes: &[u8]) -> Result<(), LoadError> {
        let mut subsystems = self.registry.build();
        let mut state = save::load(bytes, &mut subsystems)?;
        restore_sessions(&mut subsystems, &session_bytes(&self.subsystems))?;
        state.view.free_units = std::mem::take(&mut self.state.view.free_units);
        state.session = std::mem::take(&mut self.state.session);
        state.session.park_changed();
        let identified = count(state.identified.len());
        state.session.identified_count = state.session.identified_count.saturating_add(identified);
        self.state = state;
        self.subsystems = subsystems;
        Ok(())
    }

    /// Imports an original SimPark `.PRK` park (`park_formats::prk::Park`) into this session
    /// with [`Self::open`] semantics. On error the sim is unchanged.
    pub fn import_prk(&mut self, park: &park_formats::prk::Park) -> Result<(), LoadError> {
        prk_import::import(self, park)
    }

    /// Parses and imports an original SimPark `.PRK` file into this session with [`Self::open`]
    /// semantics. On error the sim is unchanged.
    pub fn open_prk(&mut self, bytes: &[u8]) -> Result<(), LoadError> {
        prk_import::open_bytes(self, bytes)
    }

    /// Opens either an original `.PRK` save (detected by its `FFIM` magic) or a port `.spk`
    /// save into this session. On error the sim is unchanged.
    pub fn open_any(&mut self, bytes: &[u8]) -> Result<(), LoadError> {
        if bytes.starts_with(&park_formats::prk::ChunkId::MIFF.to_disk()) {
            self.open_prk(bytes)
        } else {
            self.open(bytes)
        }
    }

    /// Fresh subsystems from the registry carrying the current ones' session state: a new
    /// park resets their park state only.
    fn renew_subsystems(&mut self) {
        let mut fresh = self.registry.build();
        self.subsystems = match restore_sessions(&mut fresh, &session_bytes(&self.subsystems)) {
            Ok(()) => fresh,
            // A subsystem that can't read its own session bytes starts a fresh session.
            Err(_) => self.registry.build(),
        };
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// FNV-1a, 64-bit.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

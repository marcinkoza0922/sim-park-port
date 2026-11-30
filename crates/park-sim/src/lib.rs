//! The SimPark simulation: headless and deterministic.
//!
//! The shell sends [`Command`]s and calls [`Sim::tick`] once per 125 ms frame while the park
//! view is open; the renderer draws [`Sim::view`]. Design and the decisions this crate is
//! held to (tick and week, randomness, determinism, who owns what): `docs/design/sim.md`.
//!
//! Wave 2 step 0 (the contract): the public types are fixed here; most rules are stubs that
//! task 2A fills in. 2A may add to the public API; renaming or removing needs the coordinator.

mod clock;
mod command;
mod money;
mod object;
mod tables;
mod tile;
mod view;

use park_formats::object_table::Category;

pub use clock::{
    Calendar, Climate, Rainfall, START_STEP, STEPS_PER_MONTH, STEPS_PER_YEAR, Season, TICK_MS,
    TICKS_PER_WEEK, Vegetation,
};
pub use command::{Card, Command, Event, Rating, Refusal, Removal};
pub use money::{Budget, Difficulty, Money, RangerClass};
pub use object::{
    Axis, ColourSet, Creature, Facing, InUse, Look, Motion, ObjectId, ObjectType, PROGRESS_CENTRE,
    PROGRESS_MAX, PlacedObject,
};
pub use tables::{Art, Tables};
pub use tile::{Dir, Level, MAP_SIZE, TILE_COUNT, Terrain, Tile};
pub use view::{Layers, ObjectState, ParkView, PlaceError};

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
    view: ParkView,
    seed: u32,
    /// Ticks into the current week, 0…[`TICKS_PER_WEEK`] − 1.
    tick_in_week: u32,
}

impl Sim {
    /// A sim with an empty all-land map, seeded for map generation and everything random.
    pub fn new(tables: Tables, seed: u32) -> Self {
        Self { tables, view: ParkView::new(), seed, tick_in_week: 0 }
    }

    pub fn tables(&self) -> &Tables {
        &self.tables
    }

    pub fn view(&self) -> &ParkView {
        &self.view
    }

    /// Applies one command. Stub: only `NewPark`, `SetPaused` and `SetLayers` do anything yet.
    pub fn apply(&mut self, command: Command) -> Vec<Event> {
        match command {
            Command::NewPark { name, difficulty, climate } => {
                let money = difficulty.starting_money();
                let mut view = ParkView::new();
                (view.name, view.difficulty, view.climate, view.money) =
                    (name, difficulty, climate, money);
                view.budget = Budget { park_revenue: money, ..Budget::default() };
                self.view = view;
                self.tick_in_week = 0;
                vec![Event::ParkStarted]
            }
            Command::SetPaused(paused) => {
                self.view.paused = paused;
                vec![Event::Paused(paused)]
            }
            Command::SetLayers(layers) => {
                self.view.layers = layers;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Advances one 125 ms tick. Nothing happens while paused. On a week's last tick the
    /// week's work runs and the step advances. Stub: only the step advances.
    pub fn tick(&mut self) -> Vec<Event> {
        if self.view.paused {
            return Vec::new();
        }
        self.tick_in_week += 1;
        if self.tick_in_week < TICKS_PER_WEEK {
            return Vec::new();
        }
        self.tick_in_week = 0;
        self.view.calendar.step += 1;
        vec![Event::DateChanged(self.view.calendar)]
    }

    /// The cards a category tool shows, in strip order. Stub: none.
    pub fn cards(&self, category: Category) -> Vec<Card> {
        let _ = category;
        Vec::new()
    }

    /// A hash of the whole sim state (FNV-1a over [`Self::save`]): equal on every platform
    /// for the same seed and commands.
    pub fn state_hash(&self) -> u64 {
        self.save().iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    /// Serializes the park in our own format (decision D5). Stub: step, money and seed only.
    pub fn save(&self) -> Vec<u8> {
        let mut out = b"SPRK".to_vec();
        out.extend_from_slice(&self.view.calendar.step.to_le_bytes());
        out.extend_from_slice(&self.view.money.0.to_le_bytes());
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.tick_in_week.to_le_bytes());
        out
    }

    /// Restores a park written by [`Self::save`]. Stub: step, money and seed only.
    pub fn load(tables: Tables, bytes: &[u8]) -> Result<Self, LoadError> {
        let rest = bytes.strip_prefix(b"SPRK").ok_or(LoadError::BadMagic)?;
        let word = |i: usize| -> Result<[u8; 4], LoadError> {
            rest.get(i * 4..i * 4 + 4)
                .and_then(|w| w.try_into().ok())
                .ok_or_else(|| LoadError::Corrupt("truncated".into()))
        };
        let mut sim = Self::new(tables, u32::from_le_bytes(word(2)?));
        sim.view.calendar.step = u32::from_le_bytes(word(0)?);
        sim.view.money = Money(i32::from_le_bytes(word(1)?));
        sim.tick_in_week = u32::from_le_bytes(word(3)?);
        Ok(sim)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use park_formats::object_table::ObjectTable;

    use super::*;

    fn sim() -> Sim {
        let objects = ObjectTable::parse(std::iter::empty::<&[u8]>()).unwrap();
        Sim::new(Tables::new(objects, BTreeMap::default(), BTreeMap::default()), 1)
    }

    #[test]
    fn a_week_is_forty_ticks_and_pause_stops_them() {
        let mut sim = sim();
        sim.apply(Command::NewPark {
            name: "Test".into(),
            difficulty: Difficulty::Hard,
            climate: Climate::Arid,
        });
        assert_eq!(sim.view().money, Money(5_000));
        assert_eq!(sim.view().calendar.step, START_STEP);
        for _ in 0..TICKS_PER_WEEK - 1 {
            assert_eq!(sim.tick(), Vec::<Event>::new());
        }
        assert_eq!(sim.tick(), [Event::DateChanged(Calendar { step: START_STEP + 1 })]);
        sim.apply(Command::SetPaused(true));
        for _ in 0..100 {
            sim.tick();
        }
        assert_eq!(sim.view().calendar.step, START_STEP + 1);
    }

    #[test]
    fn state_hash_tracks_state() {
        let (a, mut b) = (sim(), sim());
        assert_eq!(a.state_hash(), b.state_hash());
        b.tick();
        assert_ne!(a.state_hash(), b.state_hash());
        let c = Sim::load(b.tables().clone(), &b.save()).unwrap();
        assert_eq!(c.state_hash(), b.state_hash());
    }
}

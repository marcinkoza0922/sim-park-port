//! The [`Subsystem`] trait: how plants, animals, visitors, hazards, events and Rizzo plug into
//! the core. Every hook has an empty default; a subsystem implements the ones it needs and is
//! listed once in `weekly::registry()`. Which task fills in which hook: `docs/design/sim.md`,
//! "Wave 3 contract".
//!
//! Within one hook call site, subsystems run in registry order. A subsystem keeps its own
//! state in its type: park state through [`Subsystem::save`]/[`Subsystem::load`] (reset by a
//! new park, which rebuilds the subsystems from the registry), session state through
//! [`Subsystem::save_session`]/[`Subsystem::load_session`] (carried across a new park and
//! Park > Open, fresh after `Sim::load`, hashed by `Sim::state_hash`).

use std::fmt;

use crate::LoadError;
use crate::command::Command;
use crate::evaluation::{Evaluation, Stage};
use crate::object::ObjectType;
use crate::save::{Reader, Writer};
use crate::state::World;
use crate::weekly::Phase;

/// A wave-3 simulation subsystem.
pub trait Subsystem: fmt::Debug + Send + Sync {
    /// A unique, stable name: the tag of its save sections.
    fn name(&self) -> &'static str;

    // --- the week ---

    /// Passes A–D: called once per type that has a live individual when the pass draws it
    /// (B: trees only), in the pass's random order. The final pass: once per type in the
    /// table, after the core has sampled its population history and decayed its tallies.
    fn species(&mut self, world: &mut World<'_>, phase: Phase, species: ObjectType) {
        let _ = (world, phase, species);
    }

    /// Called once in each park-wide phase. In `ParkWide2` the core's weekly arrival has
    /// already run.
    fn park_wide(&mut self, world: &mut World<'_>, phase: Phase) {
        let _ = (world, phase);
    }

    /// The weekly arrival of `object_type`, popped from the arrival queue by the core in
    /// `ParkWide2`. Return true if this subsystem handled it (placed it, or lost it on
    /// purpose); with no taker the core places natural types on a random tile
    /// (`objects.md`, Attraction and arrivals) and drops visitors.
    fn place_arrival(&mut self, world: &mut World<'_>, object_type: ObjectType) -> bool {
        let _ = (world, object_type);
        false
    }

    // --- every tick ---

    /// The creature tick: called for each type in table order that has a live individual at
    /// its turn (so types gaining one earlier in the tick are visited), before visitors.
    fn tick_species(&mut self, world: &mut World<'_>, species: ObjectType) {
        let _ = (world, species);
    }

    /// After the creature tick: every visitor's step.
    fn tick_visitors(&mut self, world: &mut World<'_>) {
        let _ = world;
    }

    /// The random disaster roll, every 40 running ticks after the week's work. The core only
    /// calls it while No Disasters is off and no disaster is in progress (`hazards.md` §1).
    fn disaster_roll(&mut self, world: &mut World<'_>) {
        let _ = world;
    }

    /// An evaluation stage (`evaluation.rs`). While it runs the evaluation is passed here,
    /// not in `world.state.session`.
    fn evaluate(&mut self, world: &mut World<'_>, stage: Stage, eval: &mut Evaluation) {
        let _ = (world, stage, eval);
    }

    // --- commands ---

    /// A command the subsystems own: `Microphone`, `StartDisaster`, `RizzoPeekEnded`,
    /// `RizzoDone`, `Mail`. Return true if handled: the next subsystems don't see it, and for
    /// `Mail` the core's plain bookkeeping ([`crate::Mailbox::apply`]) is skipped.
    fn command(&mut self, world: &mut World<'_>, command: &Command) -> bool {
        let _ = (world, command);
        false
    }

    /// A cheat word the core doesn't know, upper case. Return true if it was this
    /// subsystem's. Called only with a park open (paused or not).
    fn cheat(&mut self, world: &mut World<'_>, word: &str) -> bool {
        let _ = (world, word);
        false
    }

    // --- lifecycle and saving ---

    /// A new park was started (`Command::NewPark`), after the core reset it and rebuilt the
    /// subsystems' park state from the registry, before its first climate update. For session
    /// state a new park resets (the disaster pressures).
    fn new_park(&mut self, world: &mut World<'_>) {
        let _ = world;
    }

    /// Writes this subsystem's park state (saved with the park).
    fn save(&self, out: &mut Writer) {
        let _ = out;
    }

    /// Reads what [`Self::save`] wrote; the section must be read completely.
    fn load(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        let _ = input;
        Ok(())
    }

    /// Writes this subsystem's session state: not saved, but carried into a new park and
    /// across Park > Open, and hashed.
    fn save_session(&self, out: &mut Writer) {
        let _ = out;
    }

    /// Reads what [`Self::save_session`] wrote, into a fresh subsystem.
    fn load_session(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        let _ = input;
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Subsystem>;
}

impl Clone for Box<dyn Subsystem> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// The subsystems' session sections: per subsystem, its name and bytes.
pub fn session_bytes(subsystems: &[Box<dyn Subsystem>]) -> Vec<(&'static str, Vec<u8>)> {
    subsystems
        .iter()
        .map(|s| {
            let mut w = Writer::new();
            s.save_session(&mut w);
            (s.name(), w.into_bytes())
        })
        .collect()
}

/// Loads session sections from [`session_bytes`] into fresh subsystems (matched by name).
pub fn restore_sessions(
    subsystems: &mut [Box<dyn Subsystem>],
    sections: &[(&'static str, Vec<u8>)],
) -> Result<(), LoadError> {
    for s in subsystems.iter_mut() {
        if let Some((_, bytes)) = sections.iter().find(|(n, _)| *n == s.name()) {
            let mut r = Reader::new(bytes);
            s.load_session(&mut r)?;
            if !r.is_empty() {
                return Err(LoadError::Corrupt(format!("session of {} not read", s.name())));
            }
        }
    }
    Ok(())
}

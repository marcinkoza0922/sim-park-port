//! Hazards (`hazards.md`, R9): the disaster roll and its pressures, fire, the Garbage Dump and
//! its rats, kudzu's start, the alien invasion, and the cheat words HIALIENS, CATSNDOGS, SDI
//! and PAVEME.
//!
//! - the disaster roll (`disaster_roll`, called by the core every 40 running ticks while No
//!   Disasters is off and no disaster is in progress): the four pressures grow and one case is
//!   rolled ([`roll`]);
//! - `Command::StartDisaster` (the Disasters menu): any disaster at once, paused or not, on top
//!   of any in progress; only the aliens refuse while an Alien Tile exists;
//! - the creature tick for the three fire types: each fire spreads, burns out or waits, and
//!   advances its loop ([`fire`]);
//! - pass A for the Garbage Dump: it regains its vigor in health ([`dump`]);
//! - the cheat words ([`cheats`]).
//!
//! Every disaster that actually starts emits `Event::DisasterStarted` (the shell plays
//! 4000–4003) and sets the session's disaster note for the next email (§7). No Disasters is the
//! core's (`Command::SetNoDisasters`, saved with the park). The pressures are session state:
//! zeroed by a new park, fresh after `Sim::load`, kept by `Sim::open` (`docs/design/sim.md`,
//! "Hazards (3E)").

mod aliens;
mod cheats;
mod dump;
mod fire;
mod kudzu;
mod roll;

#[cfg(test)]
mod tests;

use park_formats::object_table::Category;

use crate::LoadError;
use crate::command::{Command, Event};
use crate::object::ObjectType;
use crate::save::{Reader, Writer};
use crate::session::DisasterKind;
use crate::state::World;
use crate::subsystem::Subsystem;
use crate::weekly::Phase;

pub use roll::Pressures;

/// Rat (122): the Garbage Dump's swarm.
pub const RAT: ObjectType = ObjectType(122);
/// Pelican (147): drives the alien pressure.
pub const PELICAN: ObjectType = ObjectType(147);
/// Trash Can (176): never burns.
pub const TRASH_CAN: ObjectType = ObjectType(176);
/// Fire Hydrant (185): never burns, and protects the tiles around it.
pub const FIRE_HYDRANT: ObjectType = ObjectType(185);
/// Campfire (201): drives the fire pressure.
pub const CAMPFIRE: ObjectType = ObjectType(201);
/// The awards (203, 204): never burn.
pub const AWARDS: [ObjectType; 2] = [ObjectType(203), ObjectType(204)];

/// The hazards subsystem: its only state is the four pressures (session state).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hazards {
    pub pressures: Pressures,
}

impl Subsystem for Hazards {
    fn name(&self) -> &'static str {
        "hazards"
    }

    fn species(&mut self, world: &mut World<'_>, phase: Phase, species: ObjectType) {
        if phase == Phase::A && species == ObjectType::GARBAGE_DUMP {
            dump::regain(world);
        }
    }

    fn tick_species(&mut self, world: &mut World<'_>, species: ObjectType) {
        if species.is_fire() {
            fire::tick(world, species);
        }
    }

    fn disaster_roll(&mut self, world: &mut World<'_>) {
        roll::roll(world, &mut self.pressures);
    }

    fn command(&mut self, world: &mut World<'_>, command: &Command) -> bool {
        let &Command::StartDisaster(kind) = command else { return false };
        start(world, kind);
        true
    }

    fn cheat(&mut self, world: &mut World<'_>, word: &str) -> bool {
        cheats::cheat(world, word)
    }

    fn new_park(&mut self, _world: &mut World<'_>) {
        self.pressures = Pressures::default();
    }

    fn save_session(&self, out: &mut Writer) {
        self.pressures.write(out);
    }

    fn load_session(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        self.pressures = Pressures::read(input)?;
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(*self)
    }
}

/// Starts a disaster as the Disasters menu does (and a successful roll): fire, kudzu, the
/// dump, or the aliens with a picture from entries 0–9. Returns whether it started.
pub fn start(world: &mut World<'_>, kind: DisasterKind) -> bool {
    match kind {
        DisasterKind::Fire => fire::start(world),
        DisasterKind::Kudzu => kudzu::start(world),
        DisasterKind::GarbageDump => dump::start(world),
        DisasterKind::Aliens => {
            let picture = aliens::menu_picture(world);
            aliens::start(world, picture)
        }
    }
}

/// A disaster started: the event the shell plays its sound for, and the note for the next
/// email (`hazards.md` §7; a later note replaces an earlier one).
fn started(world: &mut World<'_>, kind: DisasterKind) {
    world.state.session.disaster_note = Some(kind);
    world.emit(Event::DisasterStarted(kind));
}

/// The species scan of the fire and kudzu starts (`hazards.md` §2 step 1, §4): every type of
/// the table in random order without repetition, the first that `qualifies` being taken. One
/// draw is made and discarded, then the first position; each time a type is taken out (the
/// last remaining one moving into its place), the next position is drawn at once if any
/// remain, before the taken type is examined.
fn scan_species(
    world: &mut World<'_>,
    qualifies: impl Fn(&World<'_>, ObjectType) -> bool,
) -> Option<ObjectType> {
    let mut candidates: Vec<ObjectType> = world.tables.types().collect();
    world.state.rng.next_u15();
    if candidates.is_empty() {
        return None;
    }
    let mut position = world.state.rng.index(candidates.len());
    loop {
        let taken = candidates.swap_remove(position.min(candidates.len() - 1));
        if !candidates.is_empty() {
            position = world.state.rng.index(candidates.len());
        }
        if qualifies(world, taken) {
            return Some(taken);
        }
        if candidates.is_empty() {
            return None;
        }
    }
}

/// One of a type's live individuals, `rand(count)` in handle order.
fn random_live(world: &mut World<'_>, species: ObjectType) -> Option<crate::ObjectId> {
    let ids: Vec<_> = world.state.view.live_of_type(species).collect();
    if ids.is_empty() {
        return None;
    }
    let i = world.state.rng.index(ids.len());
    ids.get(i).copied()
}

/// A type's object-table category.
fn category(world: &World<'_>, object_type: ObjectType) -> Option<Category> {
    world.record(object_type).map(|r| r.category)
}

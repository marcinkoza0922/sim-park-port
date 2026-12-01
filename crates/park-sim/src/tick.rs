//! One running tick, in the order of `animals.md` §1, `visitors.md` §2 and `events.md` §1:
//!
//! 1. the session clock advances 125 ms, and the census goes out of date;
//! 2. the creature tick: every type in table order with a live individual *at its turn*
//!    (`hazards.md` §2: fires started earlier in the tick are reached), then the visitors;
//! 3. on the week's last tick, the rest of the week's work (`weekly::run_week`), then the
//!    disaster roll (the original's 5 s cycle, here every 40 running ticks after the week);
//! 4. the evaluation test and the per-pass Rizzo bookkeeping (`evaluation::test`).

use crate::clock::{TICK_MS, TICKS_PER_WEEK};
use crate::evaluation;
use crate::session::DisasterKind;
use crate::state::World;
use crate::subsystem::Subsystem;
use crate::weekly;

/// The creature tick: each type with a live individual at its turn, in table order, then
/// every visitor.
fn creature_tick(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    let count = world.tables.type_list().len();
    for i in 0..count {
        let Some(&t) = world.tables.type_list().get(i) else { break };
        if !world.state.view.has_live(t) {
            continue;
        }
        for s in subsystems.iter_mut() {
            s.tick_species(world, t);
        }
    }
    for s in subsystems.iter_mut() {
        s.tick_visitors(world);
    }
}

/// Whether any disaster is in progress (`hazards.md` §1): a fire, kudzu, the Garbage Dump or
/// an Alien Tile in the park.
pub fn disaster_in_progress(world: &World<'_>) -> bool {
    DisasterKind::ALL
        .iter()
        .flat_map(|k| k.types())
        .any(|&t| world.state.view.of_type(t).next().is_some())
}

/// The disaster roll, unless No Disasters is on or a disaster is in progress.
fn disaster_roll(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    if world.state.no_disasters || disaster_in_progress(world) {
        return;
    }
    for s in subsystems.iter_mut() {
        s.disaster_roll(world);
    }
}

/// One running tick (the caller checks that a park is open and not paused).
pub fn run(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    let session = &mut world.state.session;
    session.ms = session.ms.saturating_add(u64::from(TICK_MS));
    session.evaluation.census_stale = true;
    creature_tick(world, subsystems);
    world.state.tick_in_week += 1;
    if world.state.tick_in_week >= TICKS_PER_WEEK {
        world.state.tick_in_week = 0;
        weekly::run_week(world, subsystems);
        disaster_roll(world, subsystems);
    }
    evaluation::test(world, subsystems);
}

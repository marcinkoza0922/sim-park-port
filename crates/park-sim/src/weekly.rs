//! The week's work, in `clock-and-money.md`'s order, and the registry of wave-3 subsystems.
//!
//! One week of R1's order: (1) the climate update for the week's step, then (2) the
//! per-species passes A (all), B (trees only), C (first week of the month only) and D (all),
//! each drawing every type in a fresh random order and visiting it if it has a live
//! individual when drawn (`plants.md` §1), (3) the two park-wide updates (the second starts
//! with the weekly arrival), (4) the final per-species pass over **every** type in the table,
//! absent ones included (`plants.md` §1, R12), where the core samples the population
//! histories and decays the cause tallies, and (5) the step advance and, on a multiple of 48,
//! the year-end budget.
//!
//! In the original the climate update runs at the start of the week, about half a second
//! after the date change, and the rest at its end. The port runs (2)–(5) at once on the
//! week's last tick and then, straight away, the *next* week's climate update (1); a new
//! park runs its first climate update when it starts. So the vegetation and snow for a step
//! show with that step's date, as in the original.
//!
//! A subsystem (plants, animals, visitors, hazards, events, Rizzo) implements
//! [`Subsystem`] in its own module directory and adds one line to [`registry`]. Subsystems
//! run in registry order within each phase; for a per-species phase, every subsystem sees one
//! species before the next species is visited.

use park_formats::object_table::Category;

use crate::STEPS_PER_YEAR;
use crate::clock::{Vegetation, cold_level};
use crate::command::Event;
use crate::money::year_end;
use crate::object::ObjectType;
use crate::state::World;
use crate::subsystem::Subsystem;

/// A phase of the week. A–D and `Final` visit species; the two park-wide phases don't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Phase {
    /// All species (health, per `objects.md`).
    A,
    /// Trees only (growth).
    B,
    /// All species, first week of each month only (reproduction).
    C,
    /// All species (aging).
    D,
    /// First park-wide update.
    ParkWide1,
    /// Second park-wide update.
    ParkWide2,
    /// The final pass over every type in the table, present or not (`plants.md` §1).
    Final,
}

impl Phase {
    /// The species phases' category filter: B visits trees only.
    pub fn category(self) -> Option<Category> {
        (self == Self::B).then_some(Category::Tree)
    }
}

/// Every subsystem, in the order they run within a phase. Wave 3 adds one line each, in this
/// order: visitors, plants, animals, hazards, events, Rizzo (so the first park-wide update
/// runs the visitors' litter before the plants' dead-plant pass), e.g.
/// `Box::new(plants::Plants::default()),`.
pub fn registry() -> Vec<Box<dyn Subsystem>> {
    vec![
        Box::new(crate::visitors::Visitors::default()),
        Box::new(crate::plants::Plants),
        Box::new(crate::animals::Animals::default()),
        Box::new(crate::hazards::Hazards::default()),
        Box::new(crate::events::Events::default()),
        Box::new(crate::rizzo::Rizzo::default()),
    ]
}

/// The climate update at the start of the week (for the current step): emits the vegetation
/// and cold-level changes.
pub fn climate_update(world: &mut World<'_>) {
    let view = &mut world.state.view;
    let t = view.calendar.t();
    let temperature = view.climate.temperature(t);
    view.temperature = temperature;
    let vegetation = Vegetation::for_temperature(t, temperature);
    let cold = cold_level(temperature);
    let changed_vegetation = view.vegetation != vegetation;
    let changed_cold = view.cold_level != cold;
    view.vegetation = vegetation;
    view.cold_level = cold;
    if changed_vegetation {
        world.emit(Event::VegetationChanged(vegetation));
    }
    if changed_cold {
        world.emit(Event::ColdLevelChanged(cold));
    }
}

/// The types a per-species phase draws: every type in the table (B: trees only).
fn drawn(world: &World<'_>, phase: Phase) -> Vec<ObjectType> {
    let category = phase.category();
    world
        .tables
        .objects
        .records()
        .iter()
        .filter(|r| category.is_none_or(|c| r.category == c))
        .map(|r| ObjectType(r.id))
        .collect()
}

/// The final pass's core work for one type: its population sample and its tallies' decay.
fn final_bookkeeping(world: &mut World<'_>, species: ObjectType) {
    let live = u32::try_from(world.state.view.live_count(species)).unwrap_or(u32::MAX);
    world.state.histories.record(species, live);
    world.state.tallies.decay(species);
}

fn species_pass(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>], phase: Phase) {
    let mut remaining = drawn(world, phase);
    if phase == Phase::Final {
        world.state.histories.begin_sample();
    }
    // R1's visiting order: pick a random unvisited entry, then move the last unvisited one
    // into its place. A–D visit a type only if it has a live individual when drawn.
    while !remaining.is_empty() {
        let i = world.state.rng.index(remaining.len());
        let species = remaining.swap_remove(i);
        if phase == Phase::Final {
            final_bookkeeping(world, species);
        } else if !world.state.view.has_live(species) {
            continue;
        }
        for s in subsystems.iter_mut() {
            s.species(world, phase, species);
        }
    }
}

/// Runs the rest of one week's work (its climate update ran when the week started), advances
/// the step, applies the year-end if due, and runs the new week's climate update.
pub fn run_week(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    let monthly = world.state.view.calendar.week() == 0;
    for phase in [Phase::A, Phase::B, Phase::C, Phase::D] {
        if phase != Phase::C || monthly {
            species_pass(world, subsystems, phase);
        }
    }
    for phase in [Phase::ParkWide1, Phase::ParkWide2] {
        if phase == Phase::ParkWide2 {
            world.arrival(subsystems);
        }
        for s in subsystems.iter_mut() {
            s.park_wide(world, phase);
        }
    }
    species_pass(world, subsystems, Phase::Final);

    let view = &mut world.state.view;
    view.calendar.step += 1;
    let calendar = view.calendar;
    world.emit(Event::DateChanged(calendar));
    if calendar.step.is_multiple_of(STEPS_PER_YEAR) {
        let view = &mut world.state.view;
        let visitors = view.creatures().filter(|(_, c)| c.is_visitor()).count();
        let visitors = u32::try_from(visitors).unwrap_or(u32::MAX);
        let money = year_end(view.money, &mut view.budget, view.difficulty, visitors);
        let budget = view.budget;
        world.emit(Event::YearEnd(budget));
        world.set_money(money);
    }
    // The new week starts now: its climate update (after any year-end, R1).
    climate_update(world);
}

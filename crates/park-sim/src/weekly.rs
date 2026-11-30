//! The week's work, in `clock-and-money.md`'s order, and the registry of wave-3 subsystems.
//!
//! One week of R1's order: (1) the climate update for the week's step, then (2) the
//! per-species passes A (all), B (trees only), C (first week of the month only) and D (all),
//! each over the species present in the park in a fresh random order, (3) the two park-wide
//! updates, (4) the final per-species pass over **every** type in the table, absent ones
//! included (`plants.md` §1, R12), and (5) the step advance and, on a multiple of 48, the
//! year-end budget.
//!
//! In the original the climate update runs at the start of the week, about half a second
//! after the date change, and the rest at its end. The port runs (2)–(5) at once on the
//! week's last tick and then, straight away, the *next* week's climate update (1); a new
//! park runs its first climate update when it starts. So the vegetation and snow for a step
//! show with that step's date, as in the original.
//!
//! A subsystem (plants, animals, visitors, events, hazards) implements [`Subsystem`] in its
//! own module directory and adds one line to [`registry`]. Subsystems run in registry order
//! within each phase; for a per-species phase, every subsystem sees one species before the
//! next species is visited.

use std::collections::BTreeSet;
use std::fmt;

use park_formats::object_table::Category;

use crate::clock::{Vegetation, cold_level};
use crate::command::Event;
use crate::money::year_end;
use crate::object::ObjectType;
use crate::save::{Reader, Writer};
use crate::state::World;
use crate::{LoadError, STEPS_PER_YEAR};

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

/// A wave-3 simulation subsystem. Its persistent state lives in the implementing type and is
/// saved through [`Subsystem::save`] in a section tagged with [`Subsystem::name`].
pub trait Subsystem: fmt::Debug + Send + Sync {
    /// A unique, stable name: the save section's tag.
    fn name(&self) -> &'static str;

    /// Called once per species present in passes A–D, and once per type in the table, present
    /// or not, in the final pass.
    fn species(&mut self, world: &mut World<'_>, phase: Phase, species: ObjectType) {
        let _ = (world, phase, species);
    }

    /// Called once in each park-wide phase.
    fn park_wide(&mut self, world: &mut World<'_>, phase: Phase) {
        let _ = (world, phase);
    }

    fn save(&self, out: &mut Writer) {
        let _ = out;
    }

    fn load(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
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

/// Every subsystem, in the order they run within a phase. Wave 3 adds one line each, e.g.
/// `Box::new(plants::Plants::default()),`.
pub fn registry() -> Vec<Box<dyn Subsystem>> {
    Vec::new()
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

/// The species present in the park (with at least one individual, dead plants included),
/// ascending.
fn present_species(world: &World<'_>, category: Option<Category>) -> Vec<ObjectType> {
    let view = world.view();
    let types: BTreeSet<ObjectType> = view
        .objects()
        .map(|(_, o)| o.object_type)
        .chain(view.creatures().filter(|(_, c)| !c.is_visitor()).map(|(_, c)| c.object_type))
        .collect();
    types
        .into_iter()
        .filter(|&t| category.is_none_or(|c| world.record(t).is_some_and(|r| r.category == c)))
        .collect()
}

/// The types a per-species phase visits: the present species for A–D (B: trees only), every
/// type in the table for the final pass.
fn visited(world: &World<'_>, phase: Phase) -> Vec<ObjectType> {
    if phase == Phase::Final {
        world.tables.objects.records().iter().map(|r| ObjectType(r.id)).collect()
    } else {
        present_species(world, phase.category())
    }
}

fn species_pass(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>], phase: Phase) {
    let mut remaining = visited(world, phase);
    // R1's visiting order: pick a random unvisited entry, then move the last unvisited one
    // into its place.
    while !remaining.is_empty() {
        let i = world.state.rng.index(remaining.len());
        let species = remaining.swap_remove(i);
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

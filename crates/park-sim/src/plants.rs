//! Plants (`plants.md`, R5; `objects.md` R4 for the field meanings): the weekly life of every
//! tree stage, shrub, grass and flower, and kudzu's spread.
//!
//! - pass A: the health update ([`health`]) with climate, rainfall and moisture, development
//!   and, for trees, crowding by mature trees; kudzu spreads instead ([`kudzu`]);
//! - pass B: tree growth to the next stage ([`growth`]);
//! - pass C (first week of a month): seeding ([`seeding`]);
//! - pass D: aging and old-age death ([`aging`]);
//! - park-wide 1: dead plants revive or rot ([`dead`]).
//!
//! Deaths go through [`World::kill`], so a dead plant stays when its type has a dead or winter
//! image (also when animals eat a plant or a fire kills one: those are other subsystems'
//! rules). Moisture is the core's (`terrain.rs` sets it, `mapgen.rs` starts it). The food marks
//! are derived by the core (`food.rs`). Plants keep no state of their own: health and age are
//! the core's individuals and the dead flag is the object's, so the save section is empty.
//!
//! Individuals of a type are visited in handle order (`docs/design/sim.md`, join order), and
//! ones that join the type during the visit are reached by it ([`for_each_live`]).

mod aging;
mod dead;
mod growth;
mod health;
mod kudzu;
mod seeding;

#[cfg(test)]
mod tests;

use park_formats::object_table::{Category, Growth, Natural, SpecialKind};

use crate::object::{ObjectId, ObjectType};
use crate::state::{World, resolve};
use crate::subsystem::Subsystem;
use crate::weekly::Phase;

/// The plants subsystem. Stateless: everything it changes is core state.
#[derive(Debug, Clone, Copy, Default)]
pub struct Plants;

impl Subsystem for Plants {
    fn name(&self) -> &'static str {
        "plants"
    }

    fn species(&mut self, world: &mut World<'_>, phase: Phase, species: ObjectType) {
        let Some(stats) = Stats::of(world, species) else { return };
        match phase {
            Phase::A if stats.kind == SpecialKind::Kudzu => kudzu::spread(world, species),
            Phase::A => health::pass(world, species, &stats),
            Phase::B => growth::pass(world, species, &stats),
            Phase::C => seeding::pass(world, species, &stats),
            Phase::D => aging::pass(world, species, &stats),
            _ => {}
        }
    }

    fn park_wide(&mut self, world: &mut World<'_>, phase: Phase) {
        if phase == Phase::ParkWide1 {
            dead::pass(world);
        }
    }

    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(*self)
    }
}

/// What the rules read from a plant type's record.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stats {
    pub category: Category,
    pub kind: SpecialKind,
    pub vigor: u8,
    pub max_health: u8,
    pub lifespan: u16,
    pub natural: Natural,
    /// Trees only.
    pub growth: Option<Growth>,
}

impl Stats {
    /// A plant type's stats; `None` for animals, structures and unknown types.
    pub fn of(world: &World<'_>, object_type: ObjectType) -> Option<Self> {
        let r = world.record(object_type).filter(|r| r.category.is_plant())?;
        Some(Self {
            category: r.category,
            kind: r.special_kind(),
            vigor: r.common.vigor,
            max_health: r.common.max_health,
            lifespan: r.common.lifespan,
            natural: *r.body.natural()?,
            growth: r.body.growth().copied(),
        })
    }

    /// ⌊*h*<sub>max</sub> / 4⌋: the weak threshold, the breeding minimum, and the growth
    /// margin.
    pub fn quarter(&self) -> u8 {
        self.max_health / 4
    }

    /// The stage this one grows into (a tree with a next stage that resolves to another
    /// type); `None` for mature trees and everything else.
    pub fn next_stage(&self, world: &World<'_>, this: ObjectType) -> Option<ObjectType> {
        self.growth.and_then(|g| resolve(world.tables, g.next_stage)).filter(|&n| n != this)
    }
}

/// Whether a type is a tree's mature stage (a tree whose next stage is 0 or doesn't resolve).
pub(crate) fn is_mature_tree(world: &World<'_>, object_type: ObjectType) -> bool {
    world.tables.mature_stage(object_type) == Some(object_type)
}

/// Visits every live individual of `object_type` in handle order, including those that join
/// the type while the visit runs (they get higher handles). Each is checked again just before
/// its turn: one killed, removed or turned into another type earlier in the visit is skipped.
pub(crate) fn for_each_live(
    world: &mut World<'_>,
    object_type: ObjectType,
    mut visit: impl FnMut(&mut World<'_>, ObjectId),
) {
    let mut after: Option<ObjectId> = None;
    loop {
        let batch: Vec<ObjectId> = world
            .state
            .view
            .of_type(object_type)
            .filter(|&id| after.is_none_or(|a| id > a))
            .collect();
        let Some(&last) = batch.last() else { return };
        for id in batch {
            let live = world
                .state
                .view
                .object(id)
                .is_some_and(|o| o.object_type == object_type && !o.dead);
            if live {
                visit(world, id);
            }
        }
        after = Some(last);
    }
}

/// The 1-in-`n` roll (`rand(n)` = 0).
pub(crate) fn one_in(world: &mut World<'_>, n: u32) -> bool {
    world.state.rng.below(n) == 0
}

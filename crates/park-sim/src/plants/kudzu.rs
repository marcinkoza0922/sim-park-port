//! Kudzu's spread (`plants.md` §8), in pass A instead of the health update. Starting kudzu
//! (the disaster) is the hazards subsystem's.
//!
//! Each live kudzu at least 3 weeks old, with chance 1/3, makes rand(4) attempts; each picks a
//! tile at (rand(5) − 2, rand(5) − 2) from it (*x* first; off the map: skipped). An attempt
//! takes a **land** tile whose fixed object is a shrub or a grass or flower, alive or dead,
//! other than kudzu and Charred Ground: the object is removed (`Removal::Sim`) and a new kudzu
//! takes its place at full health and age 0, Kudzo (ground) for a grass or flower, Kudzu
//! (shrub) for a shrub. New kudzu joins its type and is visited later in the same pass, but at
//! age 0 it doesn't spread.

use park_formats::object_table::{Category, SpecialKind};

use crate::command::Removal;
use crate::object::{ObjectId, ObjectType};
use crate::plants::{for_each_live, one_in};
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::{Level, Tile};

/// The spread chance per week, 1 in this.
pub const SPREAD_ODDS: u32 = 3;
/// Kudzu spreads from this age (weeks).
pub const SPREAD_AGE: u32 = 3;
/// Attempts per spreading week: rand(this).
pub const ATTEMPTS: u32 = 4;
/// The square's half side: a 5 × 5 square centred on the kudzu.
pub const REACH: i32 = 2;

/// The kudzu that would take the object on `tile`, if it can be taken.
pub fn takes(world: &World<'_>, tile: Tile) -> Option<(ObjectId, ObjectType)> {
    let view = &world.state.view;
    if view.level(tile) != Level::Land {
        return None;
    }
    let id = view.object_at(tile)?;
    let victim = view.object(id)?.object_type;
    if victim == ObjectType::CHARRED_GROUND {
        return None;
    }
    let record = world.record(victim)?;
    if record.special_kind() == SpecialKind::Kudzu {
        return None;
    }
    match record.category {
        Category::GrassOrFlower => Some((id, ObjectType::KUDZU_GROUND)),
        Category::Shrub => Some((id, ObjectType::KUDZU_SHRUB)),
        _ => None,
    }
}

/// Pass A for a kudzu type: every live kudzu's spread.
pub fn spread(world: &mut World<'_>, species: ObjectType) {
    for_each_live(world, species, |world, id| {
        let old_enough = world.state.individuals.get(&id).is_some_and(|i| i.age >= SPREAD_AGE);
        if !old_enough || !one_in(world, SPREAD_ODDS) {
            return;
        }
        let Some(from) = world.state.view.object(id).map(|o| o.anchor) else { return };
        let attempts = world.state.rng.below(ATTEMPTS);
        for _ in 0..attempts {
            attempt(world, from);
        }
    });
}

fn attempt(world: &mut World<'_>, from: Tile) {
    let span = u32::try_from(2 * REACH + 1).unwrap_or(1);
    let dx = i32::try_from(world.state.rng.below(span)).unwrap_or(0) - REACH;
    let dy = i32::try_from(world.state.rng.below(span)).unwrap_or(0) - REACH;
    let Some(tile) = from.offset(dx, dy) else { return };
    let Some((victim, kudzu)) = takes(world, tile) else { return };
    world.remove_object(victim, Removal::Sim);
    world.spawn_fixed(kudzu, tile, OnAdded::Apply);
}

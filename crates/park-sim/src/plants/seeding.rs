//! Pass C (first week of each month): seeding (`plants.md` §4, `objects.md` "Reproduction").
//!
//! Every plant type with a brood size *b* > 0 and an offspring type. Per live individual in
//! visiting order (only the 1st, 3rd, 5th… with alternate breeding; skipped ones make no
//! draws): the season roll (7/8 in a breeding month, else 1/88), then age ≥ 24 weeks and
//! health ≥ ⌊*h*<sub>max</sub>/4⌋, then rand(2*b* + 1) seeds, each to a tile within the
//! parent's category radius (*x* drawn first). A seed lands if the tile is on the map and
//! accepts the offspring type and its fixed object allows it ([`Landing`]); the offspring is a
//! new individual at full health and age 0, and an arrival for the attraction rules. Seeds
//! added to the type during the pass are visited too (with alternate breeding they count).

use park_formats::object_table::Category;

use crate::command::Removal;
use crate::object::{ObjectId, ObjectType};
use crate::plants::{Stats, for_each_live};
use crate::spawn::OnAdded;
use crate::state::{World, resolve};
use crate::tile::Tile;

/// The minimum age for breeding, in weeks.
pub const BREEDING_AGE: u32 = 24;

/// The seed radius by the parent's category.
pub fn radius(category: Category) -> i32 {
    match category {
        Category::Tree => 5,
        Category::Shrub => 7,
        _ => 3,
    }
}

/// What a seed finds on its tile (after the terrain check).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// Nothing there: the seed grows.
    Free,
    /// An object the seed replaces (Charred Ground, a dead shrub or flower, a dead tree stage
    /// whose own offspring is 0): it is removed and the seed grows.
    Replace(ObjectId),
    /// The seed is lost.
    Lost,
}

/// What happens to a seed on `tile`, given its fixed object (`plants.md` §4 step 6).
pub fn landing(world: &World<'_>, tile: Tile) -> Landing {
    let view = &world.state.view;
    let Some(id) = view.object_at(tile) else { return Landing::Free };
    let Some(object) = view.object(id) else { return Landing::Free };
    if object.object_type == ObjectType::CHARRED_GROUND {
        return Landing::Replace(id);
    }
    if !object.dead {
        return Landing::Lost;
    }
    let Some(record) = world.record(object.object_type) else { return Landing::Lost };
    let replaceable = match record.category {
        Category::Shrub | Category::GrassOrFlower => true,
        Category::Tree => {
            record.body.natural().is_none_or(|n| resolve(world.tables, n.offspring).is_none())
        }
        _ => false,
    };
    if replaceable { Landing::Replace(id) } else { Landing::Lost }
}

/// The season roll: 7/8 if `month`'s bit is set in `months`, else 1/88.
fn season_roll(world: &mut World<'_>, months: u16, month: u32) -> bool {
    let rng = &mut world.state.rng;
    if (months >> month) & 1 != 0 { rng.below(8) < 7 } else { rng.below(88) == 0 }
}

/// Pass C for one plant type.
pub fn pass(world: &mut World<'_>, species: ObjectType, stats: &Stats) {
    let n = stats.natural;
    let Some(offspring) = resolve(world.tables, n.offspring) else { return };
    if n.brood_size == 0 {
        return;
    }
    let month = world.state.view.calendar.month();
    let mut visited = 0u32;
    for_each_live(world, species, |world, id| {
        let turn = visited;
        visited += 1;
        if n.alternate_breeding != 0 && turn % 2 == 1 {
            return;
        }
        if !season_roll(world, n.breeding_months, month) {
            return;
        }
        let Some(i) = world.state.individuals.get(&id).copied() else { return };
        if i.age < BREEDING_AGE || i.health < stats.quarter() {
            return;
        }
        let Some(parent) = world.state.view.object(id).map(|o| o.anchor) else { return };
        let seeds = world.state.rng.below(2 * u32::from(n.brood_size) + 1);
        for _ in 0..seeds {
            sow(world, parent, radius(stats.category), offspring);
        }
    });
}

/// One seed: a random tile within `r` of `parent` (x drawn first), then the landing rules.
fn sow(world: &mut World<'_>, parent: Tile, r: i32, offspring: ObjectType) {
    let span = u32::try_from(2 * r + 1).unwrap_or(1);
    let dx = i32::try_from(world.state.rng.below(span)).unwrap_or(0) - r;
    let dy = i32::try_from(world.state.rng.below(span)).unwrap_or(0) - r;
    let Some(tile) = parent.offset(dx, dy) else { return };
    if !world.accepts(tile, offspring) {
        return;
    }
    match landing(world, tile) {
        Landing::Lost => return,
        Landing::Replace(id) => world.remove_object(id, Removal::Sim),
        Landing::Free => {}
    }
    if world.record(offspring).is_some_and(|r| r.common.max_health > 1) {
        world.spawn_fixed(offspring, tile, OnAdded::Apply);
    }
}

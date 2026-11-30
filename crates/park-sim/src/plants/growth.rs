//! Pass B: tree growth (`plants.md` §3, `objects.md` "Growth (trees)").
//!
//! A stage with a next stage becomes it when its age ≥ the growth age, its health is above
//! *h*<sub>max</sub> − ⌊*h*<sub>max</sub>/4⌋ of the current stage, and a 1-in-6 roll succeeds
//! (rolled only when the other two hold). It keeps its handle, tile and age; its health becomes
//! the new stage's *h*<sub>max</sub>. Growing isn't an arrival (no attraction). A tree whose new
//! stage is drawn later in the same pass can grow again if it is already old enough.

use crate::object::{ObjectId, ObjectType};
use crate::plants::{Stats, for_each_live, one_in};
use crate::state::World;

/// The weekly growth chance, 1 in this.
pub const GROWTH_ODDS: u32 = 6;

/// Pass B for one tree type.
pub fn pass(world: &mut World<'_>, species: ObjectType, stats: &Stats) {
    let Some(next) = stats.next_stage(world, species) else { return };
    let Some(growth) = stats.growth else { return };
    let new_health = world.record(next).map_or(1, |r| r.common.max_health);
    let threshold = stats.max_health - stats.quarter();
    for_each_live(world, species, |world, id| {
        let Some(i) = world.state.individuals.get(&id).copied() else { return };
        if i.age >= growth.growth_age && i.health > threshold && one_in(world, GROWTH_ODDS) {
            grow(world, id, next, new_health);
        }
    });
}

fn grow(world: &mut World<'_>, id: ObjectId, next: ObjectType, health: u8) {
    world.state.view.set_object_type(id, next);
    if let Some(i) = world.state.individuals.get_mut(&id) {
        i.health = health;
    }
}

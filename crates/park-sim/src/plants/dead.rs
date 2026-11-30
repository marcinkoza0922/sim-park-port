//! The first park-wide update's dead-plant pass (`plants.md` §6): every dead plant, in handle
//! order, revives with chance 2 / (6 *h*<sub>max</sub> + 1) (health ⌊*h*<sub>max</sub>/2⌋,
//! age 0, not an arrival); otherwise, unless it is a tree stage with a next stage (a sapling or
//! a pole), it rots away with chance 1/100 (removed, `Removal::Died`).
//!
//! Registry order puts the visitors' litter before this pass (`visitors.md` §8).

use crate::command::Removal;
use crate::object::ObjectId;
use crate::plants::{Stats, one_in};
use crate::state::{Individual, World};

/// The weekly removal chance of a dead plant that can rot, 1 in this.
pub const ROT_ODDS: u32 = 100;

/// Revival succeeds when `rand(revival_range(h_max))` < 2.
pub fn revival_range(max_health: u8) -> u32 {
    6 * u32::from(max_health) + 1
}

/// The dead-plant pass.
pub fn pass(world: &mut World<'_>) {
    let dead: Vec<ObjectId> =
        world.state.view.objects().filter(|(_, o)| o.dead).map(|(id, _)| id).collect();
    for id in dead {
        visit(world, id);
    }
}

fn visit(world: &mut World<'_>, id: ObjectId) {
    let Some(species) = world.state.view.object(id).filter(|o| o.dead).map(|o| o.object_type)
    else {
        return;
    };
    let Some(stats) = Stats::of(world, species) else { return };
    if world.state.rng.below(revival_range(stats.max_health)) < 2 {
        world.state.view.edit_object(id, |s| s.dead = false);
        let health = stats.max_health / 2;
        world.state.individuals.insert(id, Individual { health, age: 0 });
    } else if stats.next_stage(world, species).is_none() && one_in(world, ROT_ODDS) {
        world.remove_object(id, Removal::Died);
    }
}

//! Pass D: aging and old-age death (`plants.md` §5, `objects.md` "Aging and death").
//!
//! Every live plant ages one week (kudzu, Charred Ground and `UberGarbage` too); once its age is
//! above its type's lifespan, a 1-in-6 roll each week kills it (health 0, then
//! [`World::kill`]: a dead plant if the type has a dead or winter image, else removed). Dead
//! plants don't age. Old age isn't a health loss, so nothing is tallied.

use crate::command::Removal;
use crate::object::ObjectType;
use crate::plants::{Stats, for_each_live, one_in};
use crate::state::World;

/// The weekly old-age death chance past the lifespan, 1 in this.
pub const OLD_AGE_ODDS: u32 = 6;

/// Pass D for one plant type.
pub fn pass(world: &mut World<'_>, species: ObjectType, stats: &Stats) {
    let lifespan = u32::from(stats.lifespan);
    for_each_live(world, species, |world, id| {
        let Some(i) = world.state.individuals.get_mut(&id) else { return };
        i.age = i.age.saturating_add(1);
        if i.age > lifespan && one_in(world, OLD_AGE_ODDS) {
            if let Some(i) = world.state.individuals.get_mut(&id) {
                i.health = 0;
            }
            world.kill(id, Removal::Died);
        }
    });
}

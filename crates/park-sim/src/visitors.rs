//! Visitors and the structures they use (`visitors.md`, R7): arrivals from the queue and gazebo
//! rentals (§1), the movement step and path following (§2–§4), facilities in use (§5), litter,
//! trash cans and Garbage's weekly regain (§8), and the microphone remark (§9). Decisions and
//! deviations: `docs/design/sim.md`, "Visitors (3C)".
//!
//! Visitors are creatures of the built-in type [`ObjectType::VISITOR`] with a colour set and no
//! [`crate::Individual`]. Their only other state, the age in weeks (counted, saved, never read:
//! §8), is kept here per handle and pruned when they vanish. A facility in use keeps its own
//! state in the core ([`crate::InUse`] on the object), which the renderer draws from.
//!
//! What other subsystems call:
//! - [`rent_gazebo`]: 3D's gazebo rentals (§1b);
//! - [`remark`]: 3G's microphone on a visitor (§9);
//! - [`count`]: *V*, the visitors walking the park (§10), for the census and the disaster
//!   pressures (the year-end count in `weekly.rs` is the same number).

mod arrive;
mod facility;
mod litter;
mod walk;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::LoadError;
use crate::object::{ObjectId, ObjectType};
use crate::save::{Reader, Writer};
use crate::state::World;
use crate::subsystem::Subsystem;
use crate::view::ParkView;
use crate::weekly::Phase;

pub use arrive::{RENTAL_TRIES, Rental, rent_gazebo};
pub use facility::{MERRY_GO_ROUND_SOUND, is_facility};
pub use litter::{TRASH_CAN, protection};

/// The Gazebo (`events.md`, object types): rentals animate it.
pub const GAZEBO: ObjectType = ObjectType(178);
/// The Merry-Go-Round: a visitor entering it queues [`MERRY_GO_ROUND_SOUND`].
pub const MERRY_GO_ROUND: ObjectType = ObjectType(181);

/// The visitors subsystem. Its park state is the visitors' ages.
#[derive(Debug, Clone, Default)]
pub struct Visitors {
    /// Weeks walked, by visitor handle (§8: counted and saved, never read). A visitor with no
    /// entry is 0 weeks old; entries of visitors that are gone are dropped weekly.
    ages: BTreeMap<ObjectId, u32>,
}

impl Visitors {
    /// The age in weeks of visitor `id` (0 for a visitor that hasn't seen a week yet).
    pub fn age(&self, id: ObjectId) -> u32 {
        self.ages.get(&id).copied().unwrap_or(0)
    }
}

/// *V*: the visitors walking the park. Visitors inside a facility aren't creatures while it
/// lasts and aren't counted (§10).
pub fn count(view: &ParkView) -> u32 {
    u32::try_from(view.live_count(ObjectType::VISITOR)).unwrap_or(u32::MAX)
}

/// The remark visitor `id` makes to the microphone (§9): with *g* = colour set mod 4, the
/// `RIZZO.SPD` type 5 sound 1000 + 100 *g* + rand(*c*<sub>*g*</sub>), *c* = (36, 16, 13, 9).
/// One draw. `None` (and no draw) unless `id` is a visitor walking the park: a facility in
/// use gives no remark.
pub fn remark(world: &mut World<'_>, id: ObjectId) -> Option<u32> {
    const LINES: [u32; 4] = [36, 16, 13, 9];
    let creature = world.state.view.creature(id).filter(|c| c.is_visitor())?;
    let set = creature.colours.map_or(0, |c| c.0);
    let group = set % 4;
    let lines = LINES.get(usize::from(group)).copied().unwrap_or(1);
    Some(1000 + 100 * u32::from(group) + world.state.rng.below(lines))
}

impl Subsystem for Visitors {
    fn name(&self) -> &'static str {
        "visitors"
    }

    fn species(&mut self, world: &mut World<'_>, phase: Phase, species: ObjectType) {
        if phase == Phase::A && species == ObjectType::GARBAGE {
            litter::regain(world);
        }
    }

    fn park_wide(&mut self, world: &mut World<'_>, phase: Phase) {
        if phase == Phase::ParkWide1 {
            self.ages = litter::week(world, &self.ages);
        }
    }

    fn place_arrival(&mut self, world: &mut World<'_>, object_type: ObjectType) -> bool {
        if object_type != ObjectType::VISITOR {
            return false;
        }
        arrive::from_queue(world);
        true
    }

    fn tick_species(&mut self, world: &mut World<'_>, species: ObjectType) {
        if facility::animates(world.tables, species) {
            facility::tick(world, species);
        }
    }

    fn tick_visitors(&mut self, world: &mut World<'_>) {
        let walker = walk::Walker::new(world.tables);
        let visitors: Vec<ObjectId> = world.state.view.of_type(ObjectType::VISITOR).collect();
        for id in visitors {
            walk::step(world, walker, id);
        }
    }

    fn save(&self, out: &mut Writer) {
        out.len(self.ages.len());
        for (id, &age) in &self.ages {
            out.u32(id.0);
            out.u32(age);
        }
    }

    fn load(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        let n = input.len(8)?;
        let mut ages = BTreeMap::new();
        let mut last = None;
        for _ in 0..n {
            let id = ObjectId(input.u32()?);
            if last.is_some_and(|l| l >= id) {
                return Err(LoadError::Corrupt("visitor ages out of order".into()));
            }
            last = Some(id);
            ages.insert(id, input.u32()?);
        }
        self.ages = ages;
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(self.clone())
    }
}

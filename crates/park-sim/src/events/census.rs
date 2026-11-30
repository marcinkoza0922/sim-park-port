//! The census (`events.md` §2): live counts of the counted species, visitors and facilities,
//! and the running total *D*. The core calls the `Census` stage only when a tick ran since the
//! last census, so *D* grows once per computation, as in the original.

use park_formats::object_table::Category;

use crate::cards;
use crate::command::Rating;
use crate::evaluation::{Census, RunningTotals};
use crate::history::GraphYears;
use crate::object::ObjectType;
use crate::state::World;

use super::entries::GAZEBO;

/// Fire Hydrant (185).
pub const HYDRANT: ObjectType = ObjectType(185);
/// Trash Can (176).
pub const TRASH_CAN: ObjectType = ObjectType(176);

/// Ten newest 50-year values all at least this: a thriving species (*Y*).
const THRIVING_MIN: u32 = 2;
/// The values *Y* looks at.
const THRIVING_SPAN: usize = 10;
/// *D*: the newest 50-year value is 0 and the one before above this.
const COLLAPSE_BEFORE: u32 = 5;

fn n(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// Whether `object_type` is a counted species right now: of a natural category, with a live
/// individual, and available (buyable) or a tree (every tree stage counts on its own). Water
/// forms have no card and aren't trees, so they never count.
pub fn is_counted(world: &World<'_>, object_type: ObjectType) -> Option<Category> {
    let record = world.record(object_type)?;
    let category = record.category;
    let natural = category.is_plant() || category.is_animal();
    let counted = natural
        && world.state.view.has_live(object_type)
        && (category == Category::Tree || cards::available(world.tables, world.state, object_type));
    counted.then_some(category)
}

/// Computes the census and adds this computation's collapsed species to *D*.
pub fn count(world: &World<'_>, totals: &mut RunningTotals) -> Census {
    let mut c = Census::default();
    let climate = world.state.view.climate;
    let mut collapsed = 0;
    for t in world.tables.types() {
        let Some(category) = is_counted(world, t) else { continue };
        c.species += 1;
        let slot = match category {
            Category::Tree => &mut c.trees,
            Category::Shrub => &mut c.shrubs,
            Category::GrassOrFlower => &mut c.flowers,
            Category::Mammal => &mut c.mammals,
            Category::Bird => &mut c.birds,
            Category::ReptileOrAmphibian | Category::PeopleStuff => &mut c.reptiles,
        };
        *slot += 1;
        if let Some(record) = world.record(t) {
            match cards::rating(record, climate) {
                Rating::Good => c.good += 1,
                Rating::Fair => c.fair += 1,
                Rating::Poor => c.poor += 1,
            }
        }
        // Each type on its own history: a tree stage, or a land animal without its water form.
        let v = world.state.histories.get(t).values(GraphYears::Fifty);
        if v.iter().take(THRIVING_SPAN).all(|&x| x >= THRIVING_MIN) {
            c.thriving += 1;
        }
        if v.first() == Some(&0) && v.get(1).is_some_and(|&x| x > COLLAPSE_BEFORE) {
            collapsed += 1;
        }
    }
    totals.declining = totals.declining.saturating_add(collapsed);
    let view = &world.state.view;
    c.visitors = crate::visitors::count(view);
    c.gazebos = n(view.live_count(GAZEBO));
    c.hydrants = n(view.live_count(HYDRANT));
    c.trash_cans = n(view.live_count(TRASH_CAN));
    c.paths = n(view.live_count(ObjectType::PATH));
    // X: the original sums only the structure types that have none in the park (`events.md`
    // §2, Edge cases), so it is always 0.
    c.facility_total = 0;
    c
}

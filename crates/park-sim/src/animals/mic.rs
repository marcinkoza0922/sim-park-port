//! What the microphone report needs from an animal (`animals.md` §15, `rizzo.md` §10). The
//! report itself (clip choice, the tallies' threshold, the rating) is the Rizzo subsystem's.

use crate::Sim;
use crate::object::{ObjectId, ObjectType};
use crate::state::State;
use crate::tables::Tables;
use crate::view::ParkView;

use super::species::food_groups;

/// The facts about one animal the report is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnimalReport {
    /// The type the report names and whose tallies it reads: the land form for a water form,
    /// else the animal's own type.
    pub report_type: ObjectType,
    /// The report type has a card; without one only the pick sound plays.
    pub available: bool,
    /// *b*: the individual's voice, 0 ("he") or 1 ("she"): its handle's low bit.
    pub voice: u8,
    /// Health ≥ 0.6 · its own type's maximum health.
    pub content: bool,
    /// *f*: [`food_types_present`] for the report type.
    pub food_types: u32,
}

/// *f* (`animals.md` §15): the number of natural types with a live individual whose food
/// groups share a bit with `object_type`'s diet (plants included, its own type if it eats its
/// kind). 0 for a type that isn't an animal.
pub fn food_types_present(tables: &Tables, view: &ParkView, object_type: ObjectType) -> u32 {
    let Some(diet) = tables.record(object_type).and_then(|r| r.body.animal()).map(|a| a.diet)
    else {
        return 0;
    };
    let n = tables
        .types()
        .filter(|&t| food_groups(tables, t) & diet != 0 && view.has_live(t))
        .count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The report facts for the animal `id`; `None` if it isn't an animal in the park.
pub fn animal_report(tables: &Tables, state: &State, id: ObjectId) -> Option<AnimalReport> {
    let view = &state.view;
    let creature = view.creature(id)?;
    let health = state.individuals.get(&id).map_or(0, |i| i.health);
    let record = tables.record(creature.object_type).filter(|r| r.category.is_animal())?;
    let report_type = tables.report_type(creature.object_type);
    let max = u32::from(record.common.max_health);
    Some(AnimalReport {
        report_type,
        available: tables.art(report_type).card,
        voice: u8::try_from(id.0 & 1).unwrap_or(0),
        // health / max ≥ 0.6, exactly.
        content: 10 * u32::from(health) >= 6 * max,
        food_types: food_types_present(tables, view, report_type),
    })
}

impl Sim {
    /// [`animal_report`] for the animal `id`.
    pub fn animal_report(&self, id: ObjectId) -> Option<AnimalReport> {
        animal_report(&self.tables, &self.state, id)
    }

    /// [`food_types_present`] for `object_type`.
    pub fn food_types_present(&self, object_type: ObjectType) -> u32 {
        food_types_present(&self.tables, &self.state.view, object_type)
    }
}

//! Animals (`animals.md`, R6; wave 3 task 3B): the creature tick for every animal type
//! (`movement`), the weekly health update with fights and feeding (pass A: `health`,
//! `forage`), breeding (pass C) and aging (pass D) (`breeding`), and in the second park-wide
//! update the jumping fish (`fish`) and the food census with the insect and fish pools
//! (`census`). `mic` exposes what the microphone report needs. Decisions: `docs/design/sim.md`,
//! "Animals (3B)".
//!
//! Park state kept here (saved in the "animals" section): each animal's target tile and the
//! last census. Entries for animals that are gone (eaten, netted, burnt, under a structure)
//! are pruned every week; they are never read, since handles aren't reused.

mod breeding;
mod census;
mod fish;
mod forage;
mod health;
mod mic;
mod movement;
mod species;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

pub use census::FoodCensus;
#[cfg(test)]
pub(crate) use health::change_health;
pub use mic::{AnimalReport, animal_report, food_types_present};

use crate::LoadError;
use crate::object::{ObjectId, ObjectType};
use crate::save::{Reader, Writer};
use crate::state::World;
use crate::subsystem::Subsystem;
use crate::tile::Tile;
use crate::weekly::Phase;
use species::Species;

/// The animals subsystem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Animals {
    /// The tile each non-flyer steers towards (`animals.md` §4), set by its weekly foraging.
    targets: BTreeMap<ObjectId, Tile>,
    /// The last food census (`animals.md` §10, §14).
    census: FoodCensus,
}

impl Animals {
    /// The target of an animal, if it has one.
    #[cfg(test)]
    pub fn target(&self, id: ObjectId) -> Option<Tile> {
        self.targets.get(&id).copied()
    }

    #[cfg(test)]
    pub fn census(&self) -> &FoodCensus {
        &self.census
    }

    /// Drops the targets of animals no longer in the park.
    fn prune(&mut self, world: &World<'_>) {
        self.targets.retain(|&id, _| world.state.view.creature(id).is_some());
    }
}

impl Subsystem for Animals {
    fn name(&self) -> &'static str {
        "animals"
    }

    fn tick_species(&mut self, world: &mut World<'_>, species: ObjectType) {
        if let Some(sp) = Species::of(world.tables, species) {
            movement::tick(world, &sp, &self.targets);
        }
    }

    fn species(&mut self, world: &mut World<'_>, phase: Phase, species: ObjectType) {
        let Some(sp) = Species::of(world.tables, species) else { return };
        match phase {
            Phase::A => health::pass_a(world, sp, &mut self.targets, &mut self.census),
            Phase::C => breeding::breed(world, &sp, &self.census),
            Phase::D => breeding::age(world, &sp),
            _ => {}
        }
    }

    fn park_wide(&mut self, world: &mut World<'_>, phase: Phase) {
        if phase == Phase::ParkWide2 {
            fish::spawn(world);
            self.census = FoodCensus::take(world);
            self.prune(world);
        }
    }

    fn save(&self, out: &mut Writer) {
        out.len(self.targets.len());
        for (&id, &tile) in &self.targets {
            out.u32(id.0);
            out.u8(u8::try_from(tile.x()).unwrap_or(0));
            out.u8(u8::try_from(tile.y()).unwrap_or(0));
        }
        self.census.write(out);
    }

    fn load(&mut self, input: &mut Reader<'_>) -> Result<(), LoadError> {
        let n = input.len(6)?;
        let mut targets = BTreeMap::new();
        for _ in 0..n {
            let id = ObjectId(input.u32()?);
            let (x, y) = (input.u8()?, input.u8()?);
            let tile = Tile::new(i32::from(x), i32::from(y))
                .ok_or_else(|| LoadError::Corrupt(format!("animal target {x},{y}")))?;
            if targets.insert(id, tile).is_some() {
                return Err(LoadError::Corrupt(format!("animal target {} twice", id.0)));
            }
        }
        self.targets = targets;
        self.census = FoodCensus::read(input)?;
        Ok(())
    }

    fn clone_box(&self) -> Box<dyn Subsystem> {
        Box::new(self.clone())
    }
}

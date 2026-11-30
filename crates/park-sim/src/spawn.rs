//! Adding and killing individuals for the subsystems: births, arrivals, seeds, rentals, rats,
//! litter, fires and the rest all go through [`World::spawn_fixed`] and
//! [`World::spawn_creature`]; deaths through [`World::kill`]. Player placement keeps its own
//! path (`place.rs`) for the money, refusals and the hint counter.

use park_formats::object_table::Body;

use crate::command::{Event, Removal};
use crate::motion::Motion;
use crate::object::{ColourSet, Creature, ObjectId, ObjectType, PROGRESS_CENTRE, PlacedObject};
use crate::state::World;
use crate::tile::{Dir, Tile};

/// Whether a spawn applies the attraction rules (`objects.md`, Attraction and arrivals):
/// births and arrivals do; growth, fires and the like don't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OnAdded {
    Apply,
    Skip,
}

impl World<'_> {
    /// Whether individuals of this type get an [`crate::Individual`] (health and age):
    /// plants, animals, Garbage (its health is food, `visitors.md` §8) and the Garbage Dump
    /// (`hazards.md` §3).
    pub fn has_individual(&self, object_type: ObjectType) -> bool {
        object_type == ObjectType::GARBAGE
            || object_type == ObjectType::GARBAGE_DUMP
            || self.record(object_type).is_some_and(|r| r.body.natural().is_some())
    }

    /// Adds a fixed object of `object_type` with its footprint's west corner at `anchor` (a
    /// 1 × 1 object: on `anchor`). The footprint must be on the map and free; nothing is
    /// checked or removed besides (terrain, creatures on the tiles: the caller's rules). It
    /// gets an individual at full health if [`Self::has_individual`], the path joins around it
    /// are refreshed, `Event::Spawned` is emitted, and with [`OnAdded::Apply`] the attraction
    /// rules run. `None` if the footprint isn't free.
    pub fn spawn_fixed(
        &mut self,
        object_type: ObjectType,
        anchor: Tile,
        on_added: OnAdded,
    ) -> Option<ObjectId> {
        let footprint = match self.record(object_type).map(|r| r.body) {
            Some(Body::Structure(s)) => s.side(),
            _ => 1,
        };
        let object =
            PlacedObject { object_type, anchor, footprint, dead: false, joins: 0, in_use: None };
        let tiles: Vec<Tile> = object.tiles().collect();
        let id = self.state.view.insert_object(object).ok()?;
        if self.has_individual(object_type) {
            self.add_individual(id, object_type);
        }
        let mut touched = tiles;
        touched.extend(self.entrance(id));
        self.refresh_joins_around(&touched);
        self.emit(Event::Spawned { id, object_type });
        if on_added == OnAdded::Apply {
            self.on_added(object_type);
        }
        Some(id)
    }

    /// Adds an animal or a visitor ([`ObjectType::VISITOR`]) at the centre of `tile`, as a
    /// new individual: an animal starts walking in its species' random direction (one draw,
    /// `animals.md` §8) at full health and age 0; a visitor draws a direction (one draw) and
    /// then its colour set (`rand(108)`, `visitors.md` §1). Nothing about the tile is
    /// checked. Emits `Event::Spawned`; with [`OnAdded::Apply`] the attraction rules run.
    /// `None` for a type that isn't an animal or the visitor.
    pub fn spawn_creature(
        &mut self,
        object_type: ObjectType,
        tile: Tile,
        on_added: OnAdded,
    ) -> Option<ObjectId> {
        let (motion, colours) = if object_type == ObjectType::VISITOR {
            let dir = Dir::ALL.get(self.state.rng.index(4)).copied().unwrap_or(Dir::Se);
            let colours = ColourSet(u8::try_from(self.state.rng.below(108)).unwrap_or(0));
            (Motion::Walking(dir), Some(colours))
        } else {
            let record = self.record(object_type).filter(|r| r.category.is_animal())?;
            (self.start_motion(record), None)
        };
        let creature = Creature { object_type, tile, progress: PROGRESS_CENTRE, motion, colours };
        let id = self.state.view.insert_creature(creature);
        if self.has_individual(object_type) {
            self.add_individual(id, object_type);
        }
        self.emit(Event::Spawned { id, object_type });
        if on_added == OnAdded::Apply {
            self.on_added(object_type);
        }
        Some(id)
    }

    /// An individual dies (`plants.md` §5, `animals.md` §12). A live plant whose type has a
    /// dead or a winter image becomes a dead plant on its tile (health 0, `Event::PlantDied`);
    /// any other plant, an animal, a visitor or a structure is removed with `cause`. A dead
    /// plant is left as it is.
    pub fn kill(&mut self, id: ObjectId, cause: Removal) {
        if let Some(object) = self.state.view.object(id) {
            if object.dead {
                return;
            }
            let object_type = object.object_type;
            let plant = self.record(object_type).is_some_and(|r| r.category.is_plant());
            let art = self.tables.art(object_type);
            if plant && (art.dead || art.winter) {
                self.state.view.edit_object(id, |s| s.dead = true);
                if let Some(i) = self.state.individuals.get_mut(&id) {
                    i.health = 0;
                }
                self.emit(Event::PlantDied { id, object_type });
            } else {
                self.remove_object(id, cause);
            }
        } else {
            self.remove_creature(id, cause);
        }
    }
}

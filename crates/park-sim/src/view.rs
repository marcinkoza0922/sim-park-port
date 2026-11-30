//! [`ParkView`]: the park's state as the renderer and the shell read it.
//!
//! Scalar state is in public fields. The map, objects and creatures sit behind methods that
//! keep the per-tile indexes consistent. The sim mutates a `ParkView` through the same
//! methods, and tools and tests can build one by hand (e.g. synthetic creatures for the
//! renderer's tests).

use std::collections::{BTreeMap, BTreeSet};

use crate::clock::{Calendar, Climate, Vegetation};
use crate::money::{Budget, Difficulty, Money, RangerClass};
use crate::object::{Creature, InUse, ObjectId, ObjectType, PlacedObject};
use crate::tile::{Level, TILE_COUNT, Terrain, Tile};

/// The view's layer switches: the seven category bits of the object table (trees 1, shrubs
/// 2, flowers and grasses 4, facilities and visitors 8, mammals 16, birds 32, reptiles 64).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Layers(pub u8);

impl Layers {
    pub const ALL: Self = Self(0x7F);
    pub const NONE: Self = Self(0);
    pub const FACILITIES: u8 = 0x08;

    /// Whether something with object-table category byte `category_byte` is shown (the fly
    /// bit is ignored).
    pub fn shows(self, category_byte: u8) -> bool {
        self.0 & category_byte & 0x7F != 0
    }

    /// Visitors have no category; they follow the facilities switch.
    pub fn shows_visitors(self) -> bool {
        self.0 & Self::FACILITIES != 0
    }
}

impl Default for Layers {
    fn default() -> Self {
        Self::ALL
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlaceError {
    #[error("footprint leaves the map")]
    OffMap,
    #[error("tile {0:?} already has a fixed object")]
    Occupied(Tile),
}

/// Everything about the park that's drawn or displayed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParkView {
    pub name: String,
    pub difficulty: Difficulty,
    pub climate: Climate,
    pub calendar: Calendar,
    /// Temperature in °F + 50, from the last weekly climate update.
    pub temperature: i32,
    pub vegetation: Vegetation,
    /// Snow on bare land, 0–3.
    pub cold_level: u8,
    pub money: Money,
    pub budget: Budget,
    pub ranger_class: RangerClass,
    /// Free units per type (gift emails). Session state, as in the original: not saved, and
    /// kept by `NewMap`, `NewPark` and `Sim::open` (`objects.md`, free units).
    pub free_units: BTreeMap<ObjectType, u16>,
    pub layers: Layers,
    /// The BEAUREGARD cheat: every visitor drawn in the same colours.
    pub beauregard: bool,
    pub paused: bool,
    /// The view origin chosen for a new park (`park-rendering.md` §11).
    pub start_origin: (i32, i32),
    terrain: Vec<Terrain>,
    objects: BTreeMap<ObjectId, PlacedObject>,
    creatures: BTreeMap<ObjectId, Creature>,
    /// The fixed object covering each tile.
    occupant: Vec<Option<ObjectId>>,
    /// Creatures per tile, in arrival order.
    on_tile: BTreeMap<Tile, Vec<ObjectId>>,
    /// Fixed objects and creatures per type, in handle order.
    by_type: BTreeMap<ObjectType, BTreeSet<ObjectId>>,
    next_id: u32,
}

impl Default for ParkView {
    fn default() -> Self {
        Self {
            name: String::new(),
            difficulty: Difficulty::default(),
            climate: Climate::default(),
            calendar: Calendar::default(),
            temperature: 0,
            vegetation: Vegetation::default(),
            cold_level: 0,
            money: Money::default(),
            budget: Budget::default(),
            ranger_class: RangerClass::default(),
            free_units: BTreeMap::new(),
            layers: Layers::ALL,
            beauregard: false,
            paused: false,
            start_origin: (60, 60),
            terrain: vec![Terrain::default(); TILE_COUNT],
            objects: BTreeMap::new(),
            creatures: BTreeMap::new(),
            occupant: vec![None; TILE_COUNT],
            on_tile: BTreeMap::new(),
            by_type: BTreeMap::new(),
            next_id: 1,
        }
    }
}

impl ParkView {
    /// An all-land map with nothing on it.
    pub fn new() -> Self {
        Self::default()
    }

    // --- terrain ---

    pub fn terrain(&self, tile: Tile) -> Terrain {
        self.terrain.get(tile.index()).copied().unwrap_or_default()
    }

    /// Stores `terrain` as given: masks aren't recomputed here (that's the sim's terrain-edit
    /// rule).
    pub fn set_terrain(&mut self, tile: Tile, terrain: Terrain) {
        if let Some(slot) = self.terrain.get_mut(tile.index()) {
            *slot = terrain;
        }
    }

    pub fn level(&self, tile: Tile) -> Level {
        self.terrain(tile).level
    }

    // --- fixed objects ---

    /// The fixed object covering `tile`, if any.
    pub fn object_at(&self, tile: Tile) -> Option<ObjectId> {
        self.occupant.get(tile.index()).copied().flatten()
    }

    pub fn object(&self, id: ObjectId) -> Option<&PlacedObject> {
        self.objects.get(&id)
    }

    /// All fixed objects in ID order.
    pub fn objects(&self) -> impl Iterator<Item = (ObjectId, &PlacedObject)> {
        self.objects.iter().map(|(&id, o)| (id, o))
    }

    /// Adds a fixed object; every footprint tile must be on the map and free.
    pub fn insert_object(&mut self, object: PlacedObject) -> Result<ObjectId, PlaceError> {
        let tiles = self.free_footprint(&object)?;
        let id = self.allocate_id();
        self.occupy(id, object, tiles);
        Ok(id)
    }

    fn free_footprint(&self, object: &PlacedObject) -> Result<Vec<Tile>, PlaceError> {
        let n = usize::from(object.footprint.max(1));
        let tiles: Vec<Tile> = object.tiles().collect();
        if tiles.len() != n * n {
            return Err(PlaceError::OffMap);
        }
        if let Some(&taken) = tiles.iter().find(|&&t| self.object_at(t).is_some()) {
            return Err(PlaceError::Occupied(taken));
        }
        Ok(tiles)
    }

    fn occupy(&mut self, id: ObjectId, object: PlacedObject, tiles: Vec<Tile>) {
        for t in tiles {
            if let Some(slot) = self.occupant.get_mut(t.index()) {
                *slot = Some(id);
            }
        }
        self.index(id, object.object_type);
        self.objects.insert(id, object);
    }

    /// Changes the fields that don't move the footprint: `dead`, `joins` and `in_use`.
    /// Returns false if there's no such object.
    pub fn edit_object(&mut self, id: ObjectId, edit: impl FnOnce(&mut ObjectState)) -> bool {
        let Some(o) = self.objects.get_mut(&id) else { return false };
        let mut state = ObjectState { dead: o.dead, joins: o.joins, in_use: o.in_use };
        edit(&mut state);
        (o.dead, o.joins, o.in_use) = (state.dead, state.joins, state.in_use);
        true
    }

    /// Changes a fixed object's type in place (a tree growing to its next stage): same
    /// handle, footprint and state. Returns false if there's no such object.
    pub fn set_object_type(&mut self, id: ObjectId, object_type: ObjectType) -> bool {
        let Some(old) = self.objects.get(&id).map(|o| o.object_type) else { return false };
        self.unindex(id, old);
        self.index(id, object_type);
        if let Some(o) = self.objects.get_mut(&id) {
            o.object_type = object_type;
        }
        true
    }

    pub fn remove_object(&mut self, id: ObjectId) -> Option<PlacedObject> {
        let object = self.objects.remove(&id)?;
        self.unindex(id, object.object_type);
        for t in object.tiles() {
            if let Some(slot) = self.occupant.get_mut(t.index()).filter(|s| **s == Some(id)) {
                *slot = None;
            }
        }
        Some(object)
    }

    /// Occupied land: a land tile inside a structure's footprint (not a ground covering:
    /// Dirt Path, Packed Earth or Garbage, see [`ObjectType::is_ground_covering`]). The
    /// `is_structure` test is the object-table category (People Stuff), which
    /// the sim knows; this helper takes it as a predicate so the view needs no tables.
    pub fn is_occupied(&self, tile: Tile, is_structure: impl Fn(ObjectType) -> bool) -> bool {
        self.level(tile) == Level::Land
            && self
                .object_at(tile)
                .and_then(|id| self.object(id))
                .is_some_and(|o| !o.object_type.is_ground_covering() && is_structure(o.object_type))
    }

    // --- creatures ---

    pub fn creature(&self, id: ObjectId) -> Option<&Creature> {
        self.creatures.get(&id)
    }

    /// All creatures in ID order.
    pub fn creatures(&self) -> impl Iterator<Item = (ObjectId, &Creature)> {
        self.creatures.iter().map(|(&id, c)| (id, c))
    }

    /// The creatures standing on `tile`, in arrival order.
    pub fn creatures_on(&self, tile: Tile) -> &[ObjectId] {
        self.on_tile.get(&tile).map_or(&[], Vec::as_slice)
    }

    pub fn insert_creature(&mut self, creature: Creature) -> ObjectId {
        let id = self.allocate_id();
        self.on_tile.entry(creature.tile).or_default().push(id);
        self.index(id, creature.object_type);
        self.creatures.insert(id, creature);
        id
    }

    /// Replaces a creature's state, moving it between tile lists if its tile changed (it goes
    /// to the end of the new tile's list) and between types if its type changed (an animal
    /// taking its water form).
    pub fn update_creature(&mut self, id: ObjectId, creature: Creature) {
        let Some((old_tile, old_type)) = self.creatures.get(&id).map(|c| (c.tile, c.object_type))
        else {
            return;
        };
        if old_tile != creature.tile {
            self.unlist(id, old_tile);
            self.on_tile.entry(creature.tile).or_default().push(id);
        }
        if old_type != creature.object_type {
            self.unindex(id, old_type);
            self.index(id, creature.object_type);
        }
        self.creatures.insert(id, creature);
    }

    pub fn remove_creature(&mut self, id: ObjectId) -> Option<Creature> {
        let creature = self.creatures.remove(&id)?;
        self.unlist(id, creature.tile);
        self.unindex(id, creature.object_type);
        Some(creature)
    }

    // --- per type ---

    /// The fixed objects and creatures of a type, in handle order (dead plants included).
    pub fn of_type(&self, object_type: ObjectType) -> impl Iterator<Item = ObjectId> + '_ {
        self.by_type.get(&object_type).into_iter().flatten().copied()
    }

    fn is_dead(&self, id: ObjectId) -> bool {
        self.objects.get(&id).is_some_and(|o| o.dead)
    }

    /// The number of live individuals of a type: its fixed objects and creatures, dead plants
    /// excluded (population is live-only in the specs).
    pub fn live_count(&self, object_type: ObjectType) -> usize {
        self.of_type(object_type).filter(|&id| !self.is_dead(id)).count()
    }

    /// Whether a type has at least one live individual.
    pub fn has_live(&self, object_type: ObjectType) -> bool {
        self.of_type(object_type).any(|id| !self.is_dead(id))
    }

    /// The live individuals of a type, in handle order.
    pub fn live_of_type(&self, object_type: ObjectType) -> impl Iterator<Item = ObjectId> + '_ {
        self.of_type(object_type).filter(|&id| !self.is_dead(id))
    }

    fn index(&mut self, id: ObjectId, object_type: ObjectType) {
        self.by_type.entry(object_type).or_default().insert(id);
    }

    fn unindex(&mut self, id: ObjectId, object_type: ObjectType) {
        if let Some(set) = self.by_type.get_mut(&object_type) {
            set.remove(&id);
            if set.is_empty() {
                self.by_type.remove(&object_type);
            }
        }
    }

    fn unlist(&mut self, id: ObjectId, tile: Tile) {
        if let Some(list) = self.on_tile.get_mut(&tile) {
            list.retain(|&c| c != id);
            if list.is_empty() {
                self.on_tile.remove(&tile);
            }
        }
    }

    fn allocate_id(&mut self) -> ObjectId {
        let id = ObjectId(self.next_id);
        self.next_id += 1;
        id
    }

    /// The handle the next insert will get.
    pub fn next_id(&self) -> ObjectId {
        ObjectId(self.next_id)
    }

    /// Every tile with creatures on it, row-major, with its creatures in arrival order.
    pub fn creature_tiles(&self) -> impl Iterator<Item = (Tile, &[ObjectId])> {
        self.on_tile.iter().map(|(&t, ids)| (t, ids.as_slice()))
    }

    // --- restoring a saved park ---

    /// Re-adds a fixed object under its saved handle.
    pub(crate) fn restore_object(
        &mut self,
        id: ObjectId,
        object: PlacedObject,
    ) -> Result<(), PlaceError> {
        let tiles = self.free_footprint(&object)?;
        self.occupy(id, object, tiles);
        Ok(())
    }

    /// Re-adds a creature under its saved handle, at the end of its tile's list.
    pub(crate) fn restore_creature(&mut self, id: ObjectId, creature: Creature) {
        self.on_tile.entry(creature.tile).or_default().push(id);
        self.index(id, creature.object_type);
        self.creatures.insert(id, creature);
    }

    pub(crate) fn set_next_id(&mut self, next: ObjectId) {
        self.next_id = next.0;
    }
}

/// The editable part of a [`PlacedObject`], for [`ParkView::edit_object`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectState {
    pub dead: bool,
    pub joins: u8,
    pub in_use: Option<InUse>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Motion;
    use crate::object::PROGRESS_CENTRE;
    use crate::tile::Dir;

    fn tile(x: i32, y: i32) -> Tile {
        Tile::new(x, y).unwrap()
    }

    fn object(object_type: u16, anchor: Tile, footprint: u8) -> PlacedObject {
        PlacedObject {
            object_type: ObjectType(object_type),
            anchor,
            footprint,
            dead: false,
            joins: 0,
            in_use: None,
        }
    }

    #[test]
    fn footprints_index_every_tile_and_refuse_overlap() {
        let mut view = ParkView::new();
        let id = view.insert_object(object(178, tile(10, 10), 2)).unwrap();
        for t in [tile(10, 10), tile(11, 10), tile(10, 9), tile(11, 9)] {
            assert_eq!(view.object_at(t), Some(id));
        }
        assert_eq!(view.object_at(tile(10, 11)), None);
        assert_eq!(
            view.insert_object(object(1, tile(11, 9), 1)),
            Err(PlaceError::Occupied(tile(11, 9)))
        );
        assert_eq!(view.insert_object(object(178, tile(127, 0), 2)), Err(PlaceError::OffMap));
        assert!(view.is_occupied(tile(10, 9), |_| true));
        assert!(view.edit_object(id, |s| s.dead = true));
        assert!(view.object(id).unwrap().dead);
        view.remove_object(id);
        assert_eq!(view.object_at(tile(10, 10)), None);
    }

    #[test]
    fn creatures_keep_arrival_order_per_tile() {
        let mut view = ParkView::new();
        let c = |x| Creature {
            object_type: ObjectType::VISITOR,
            tile: tile(x, 5),
            progress: PROGRESS_CENTRE,
            motion: Motion::Walking(Dir::Se),
            colours: None,
        };
        let a = view.insert_creature(c(5));
        let b = view.insert_creature(c(6));
        let d = view.insert_creature(c(5));
        assert_eq!(view.creatures_on(tile(5, 5)), [a, d]);
        view.update_creature(b, c(5));
        assert_eq!(view.creatures_on(tile(5, 5)), [a, d, b]);
        assert_eq!(view.creatures_on(tile(6, 5)).len(), 0);
        view.remove_creature(a);
        assert_eq!(view.creatures_on(tile(5, 5)), [d, b]);
        assert!(a < b && b < d, "IDs increase");
    }

    #[test]
    fn layers_ignore_the_fly_bit() {
        assert!(Layers(0x20).shows(0xA0));
        assert!(!Layers(0x10).shows(0xA0));
        assert!(Layers::ALL.shows_visitors());
    }
}

//! Tile food marks (`plants.md` §10, `animals.md` §9), derived on demand.
//!
//! A tile's mark is the union of the food groups of its fixed object (alive or dead) and of
//! every animal on it, plus the garbage bit (14) when the fixed object is Garbage, the Garbage
//! Dump or a fire, so local foragers are drawn to garbage and flee fire.
//!
//! The original keeps the marks incrementally (added on arrival, rebuilt when something
//! leaves); deriving them gives the same marks except for one lag: a tree that has grown
//! keeps its sapling's groups until the tile is next rebuilt. Only the Sycamore stages differ
//! in their groups, so the port doesn't reproduce it.

use crate::object::ObjectType;
use crate::state::World;
use crate::tables::Tables;
use crate::tile::Tile;
use crate::view::ParkView;

/// The garbage food group's bit.
pub const GARBAGE_BIT: u32 = 1 << 14;

/// Whether a fixed object of this type marks its tiles with the garbage bit.
fn marks_garbage(object_type: ObjectType) -> bool {
    object_type == ObjectType::GARBAGE
        || object_type == ObjectType::GARBAGE_DUMP
        || object_type.is_fire()
}

fn groups(tables: &Tables, object_type: ObjectType) -> u32 {
    tables.record(object_type).and_then(|r| r.body.natural()).map_or(0, |n| n.food_groups)
}

/// The food mark of `tile`.
pub fn marks(tables: &Tables, view: &ParkView, tile: Tile) -> u32 {
    let fixed = view.object_at(tile).and_then(|id| view.object(id)).map_or(0, |o| {
        let garbage = if marks_garbage(o.object_type) { GARBAGE_BIT } else { 0 };
        groups(tables, o.object_type) | garbage
    });
    view.creatures_on(tile)
        .iter()
        .filter_map(|&id| view.creature(id))
        .filter(|c| !c.is_visitor())
        .fold(fixed, |m, c| m | groups(tables, c.object_type))
}

impl World<'_> {
    /// The food mark of `tile` (`plants.md` §10).
    pub fn food_marks(&self, tile: Tile) -> u32 {
        marks(self.tables, &self.state.view, tile)
    }
}

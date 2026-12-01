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

/// The food mark of `tile`.
///
/// Per `hazards.md` §3 / `animals.md` §9 (R14), a 5 × 5 Garbage Dump sets [`GARBAGE_BIT`]
/// only on its anchor tile `(x₀, y₀ + 4)`, not on the other 24 footprint tiles.
pub fn marks(tables: &Tables, view: &ParkView, tile: Tile) -> u32 {
    let fixed = view.object_type_at(tile).map_or(0, |t| {
        let garbage = if t == ObjectType::GARBAGE_DUMP {
            view.object_at(tile).and_then(|id| view.object(id)).is_some_and(|o| o.anchor == tile)
        } else {
            t == ObjectType::GARBAGE || t.is_fire()
        };
        tables.food_groups(t) | if garbage { GARBAGE_BIT } else { 0 }
    });
    let creatures = view.creatures_on(tile);
    if creatures.is_empty() {
        return fixed;
    }
    creatures
        .iter()
        .filter_map(|&id| view.creature(id))
        .filter(|c| !c.is_visitor())
        .fold(fixed, |m, c| m | tables.food_groups(c.object_type))
}

impl World<'_> {
    /// The food mark of `tile` (`plants.md` §10).
    pub fn food_marks(&self, tile: Tile) -> u32 {
        marks(self.tables, &self.state.view, tile)
    }
}

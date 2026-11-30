//! Structure entrances and path joins (`objects.md`, Paths and bridges).
//!
//! A path tile joins an edge neighbour that is a path, or a structure whose entrance is the
//! path tile. Joins are recomputed on both sides whenever a path or structure appears or
//! goes, so the stored masks are always what this rule gives. Whether a path is drawn as a
//! bridge follows from the tile's level; the mask doesn't change.

use crate::object::ObjectId;
use crate::object::{ObjectType, PlacedObject};
use crate::state::{World, is_path};
use crate::tables::Tables;
use crate::tile::{Dir, Tile};

/// A structure type's entrance offset from its anchor: the animation definition's
/// `EntryTile` when there is one, else the record's (dx, dy); (0, 0) means none.
pub fn entrance_offset(tables: &Tables, object_type: ObjectType) -> Option<(i32, i32)> {
    if let Some(e) = tables.anim(object_type).and_then(|a| a.entry_tile) {
        return Some((e.x, e.y)).filter(|&o| o != (0, 0));
    }
    let s = tables.record(object_type)?.body.structure()?;
    s.entrance().map(|(dx, dy)| (i32::from(dx), i32::from(dy)))
}

/// The entrance tile of a placed structure, if it has one on the map.
pub fn entrance_of(tables: &Tables, object: &PlacedObject) -> Option<Tile> {
    let (dx, dy) = entrance_offset(tables, object.object_type)?;
    object.anchor.offset(dx, dy)
}

impl World<'_> {
    /// The entrance tile of fixed object `id`.
    pub fn entrance(&self, id: ObjectId) -> Option<Tile> {
        entrance_of(self.tables, self.state.view.object(id)?)
    }

    fn path_at(&self, tile: Tile) -> Option<ObjectId> {
        let id = self.state.view.object_at(tile)?;
        let object = self.state.view.object(id)?;
        is_path(self.tables, object.object_type).then_some(id)
    }

    /// The join mask a path on `tile` should have.
    pub fn joins_for(&self, tile: Tile) -> u8 {
        let view = &self.state.view;
        Dir::ALL
            .into_iter()
            .filter(|&d| {
                let Some(n) = tile.neighbour(d) else { return false };
                let Some(object) = view.object_at(n).and_then(|id| view.object(id)) else {
                    return false;
                };
                is_path(self.tables, object.object_type)
                    || entrance_of(self.tables, object) == Some(tile)
            })
            .fold(0, |m, d| m | d.bit())
    }

    /// Recomputes the joins of the paths on `tiles` and on their edge neighbours.
    pub fn refresh_joins_around(&mut self, tiles: &[Tile]) {
        let mut all: Vec<Tile> = Vec::new();
        for &t in tiles {
            all.push(t);
            all.extend(Dir::ALL.into_iter().filter_map(|d| t.neighbour(d)));
        }
        all.sort_unstable();
        all.dedup();
        for t in all {
            if let Some(id) = self.path_at(t) {
                let joins = self.joins_for(t);
                self.state.view.edit_object(id, |s| s.joins = joins);
            }
        }
    }
}

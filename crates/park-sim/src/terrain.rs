//! Terrain changes by the bulldozer, the Water tool and (later) disasters (`objects.md`,
//! Terrain changes; `park-rendering.md` §3, Terrain edits).

use std::collections::VecDeque;

use crate::command::{Event, Removal};
use crate::mapgen::edge_mask;
use crate::object::ObjectId;
use crate::state::World;
use crate::tile::{Dir, Level, Tile};

/// The neighbour whose kind decides `tile`'s `dir` side of the edge mask. NE and SW are the
/// real neighbours (the *y* edges don't wrap). NW and SE are the previous and next tiles in
/// storage order, as in the map generator: at *x* = 0 the NW side looks at the last tile of
/// the row above, and at *x* = 127 the SE side at the first tile of the row below
/// (`objects.md`, Terrain changes; `park-rendering.md` §3).
pub fn mask_neighbour(tile: Tile, dir: Dir) -> Option<Tile> {
    match dir {
        Dir::Ne | Dir::Sw => tile.neighbour(dir),
        Dir::Nw => tile.index().checked_sub(1).and_then(Tile::from_index),
        Dir::Se => Tile::from_index(tile.index() + 1),
    }
}

/// The edge mask of `tile` with the storage-order neighbours of [`mask_neighbour`], exactly
/// as the generator computes it.
pub fn edit_edges(level_at: impl Fn(Tile) -> Level, tile: Tile) -> u8 {
    edge_mask(level_at(tile), |d| mask_neighbour(tile, d).map(&level_at))
}

impl World<'_> {
    /// Changes `tile` to `level` and applies the consequences:
    /// - the tile becomes moist if it is now water;
    /// - its edge mask is recomputed, and each mask neighbour's facing bit is set or cleared
    ///   (row-wrap neighbours at *x* = 0 and 127, `terrain::mask_neighbour`);
    /// - objects and creatures on it that can't stand on the new level are removed (a
    ///   structure goes with its whole footprint);
    /// - deep water never touches land along an edge: new land turns deep neighbours shallow,
    ///   new deep water turns land neighbours shallow, and each such change cascades. The
    ///   cascade uses the real neighbours only: it never crosses the row wrap.
    ///
    /// `cause` is reported for the tile itself; cascaded changes and removals report
    /// [`Removal::Terrain`].
    pub fn change_level(&mut self, tile: Tile, level: Level, cause: Removal) {
        let mut queue = VecDeque::from([(tile, level, cause)]);
        while let Some((t, new, cause)) = queue.pop_front() {
            let mut terrain = self.state.view.terrain(t);
            if terrain.level == new {
                continue;
            }
            terrain.level = new;
            terrain.moist |= new.is_water();
            self.state.view.set_terrain(t, terrain);
            self.update_masks(t);
            self.emit(Event::TerrainChanged { tile: t, level: new, cause });
            self.remove_unsupported(t);
            for d in Dir::ALL {
                let Some(n) = t.neighbour(d) else { continue };
                let old = self.state.view.level(n);
                if (new == Level::Land && old == Level::Deep)
                    || (new == Level::Deep && old == Level::Land)
                {
                    queue.push_back((n, Level::Shallow, Removal::Terrain));
                }
            }
        }
    }

    /// After `tile`'s level changed: recomputes its own edge mask, and sets or clears the
    /// facing bit of each mask neighbour (the other bits of a neighbour's mask are left as
    /// stored).
    fn update_masks(&mut self, tile: Tile) {
        let view = &self.state.view;
        let mut own = view.terrain(tile);
        own.edges = edit_edges(|x| view.level(x), tile);
        self.state.view.set_terrain(tile, own);
        for d in Dir::ALL {
            let Some(n) = mask_neighbour(tile, d) else { continue };
            let facing = d.opposite();
            let view = &self.state.view;
            let mut nt = view.terrain(n);
            let bit = edge_mask(nt.level, |e| (e == facing).then_some(own.level));
            nt.edges = (nt.edges & !facing.bit()) | bit;
            self.state.view.set_terrain(n, nt);
        }
    }

    /// Removes what stands on `tile` but can't stand on its level.
    fn remove_unsupported(&mut self, tile: Tile) {
        if let Some(id) = self.state.view.object_at(tile) {
            let object_type = self.state.view.object(id).map(|o| o.object_type);
            if object_type.is_some_and(|t| !self.terrain_allows(tile, t)) {
                self.remove_object(id, Removal::Terrain);
            }
        }
        let creatures: Vec<ObjectId> = self.state.view.creatures_on(tile).to_vec();
        for id in creatures {
            let Some(c) = self.state.view.creature(id) else { continue };
            // Visitors aren't in the object table; their built-in type is land only
            // (`visitors.md` §7).
            let allowed = if c.is_visitor() {
                self.state.view.level(tile) == Level::Land
            } else {
                self.terrain_allows(tile, c.object_type)
            };
            if !allowed {
                self.remove_creature(id, Removal::Terrain);
            }
        }
    }
}

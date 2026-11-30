//! Terrain changes by the bulldozer, the Water tool and (later) disasters (`objects.md`,
//! Terrain changes; `park-rendering.md` §3, Terrain edits).

use std::collections::VecDeque;

use crate::command::{Event, Removal};
use crate::mapgen::edge_mask;
use crate::object::ObjectId;
use crate::state::World;
use crate::tile::{Dir, Level, Tile};

/// The edge mask of `tile` from its real edge neighbours (sides off the map never set). The
/// generator's row-wrap quirk applies only to generated maps; edits use true neighbours
/// (`docs/design/sim.md`, Edge masks after edits).
pub fn edit_edges(level_at: impl Fn(Tile) -> Level, tile: Tile) -> u8 {
    edge_mask(level_at(tile), |d| tile.neighbour(d).map(&level_at))
}

impl World<'_> {
    /// Changes `tile` to `level` and applies the consequences:
    /// - the tile becomes moist if it is now water;
    /// - its edge mask and its neighbours' are recomputed;
    /// - objects and creatures on it that can't stand on the new level are removed (a
    ///   structure goes with its whole footprint);
    /// - deep water never touches land along an edge: new land turns deep neighbours shallow,
    ///   new deep water turns land neighbours shallow, and each such change cascades.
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
            for n in std::iter::once(t).chain(Dir::ALL.into_iter().filter_map(|d| t.neighbour(d))) {
                let view = &self.state.view;
                let edges = edit_edges(|x| view.level(x), n);
                let mut nt = view.terrain(n);
                nt.edges = edges;
                self.state.view.set_terrain(n, nt);
            }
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

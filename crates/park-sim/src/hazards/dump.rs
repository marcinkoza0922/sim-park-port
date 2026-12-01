//! The Garbage Dump (`hazards.md` §3): finding a place, clearing it, the heap and its rats,
//! and the dump's weekly regain.
//!
//! The dump can't be bulldozed (core), goes with the Water tool on any of its tiles (core: it
//! is land-only, so the whole structure is removed), burns like any structure, and is removed
//! by an Alien Tile laid on any of its tiles.

use park_formats::object_table::Body;

use crate::command::Removal;
use crate::object::ObjectType;
use crate::session::DisasterKind;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::{Level, MAP_SIZE, Tile};

use super::{RAT, started};

/// Attempts to find a place.
pub const PLACE_TRIES: u32 = 100;
/// Rats: `RATS_MIN + rand(RATS_SPREAD)`.
pub const RATS_MIN: u32 = 20;
pub const RATS_SPREAD: u32 = 20;
/// A rat lands at (*x*₀ + 6 − rand(12), *y*₀ + 10 − rand(12)).
pub const RAT_DX: i32 = 6;
pub const RAT_DY: i32 = 10;
pub const RAT_SQUARE: u32 = 12;
/// Redraws of a rat's position after the first; then the placement stops quietly (the
/// original raises an internal error, `docs/design/sim.md` "Hazards (3E)").
pub const RAT_REDRAWS: u32 = 500;

/// The dump's side: its record's footprint (5 in the data).
fn side(world: &World<'_>) -> i32 {
    match world.record(ObjectType::GARBAGE_DUMP).map(|r| r.body) {
        Some(Body::Structure(s)) => i32::from(s.side()),
        _ => 1,
    }
}

/// The square with its top corner at (`x0`, `y0`), row by row.
pub fn square(x0: i32, y0: i32, n: i32) -> Vec<Tile> {
    (0..n).flat_map(|dy| (0..n).filter_map(move |dx| Tile::new(x0 + dx, y0 + dy))).collect()
}

/// The dump disaster. Returns whether a dump was placed.
pub fn start(world: &mut World<'_>) -> bool {
    let n = side(world);
    let span = u32::try_from(MAP_SIZE - (n - 1)).unwrap_or(1);
    for _ in 0..PLACE_TRIES {
        let x0 = i32::try_from(world.state.rng.below(span)).unwrap_or(0);
        let y0 = i32::try_from(world.state.rng.below(span)).unwrap_or(0);
        let tiles = square(x0, y0, n);
        let free = tiles.len() == usize::try_from(n * n).unwrap_or(0)
            && tiles
                .iter()
                .all(|&t| world.state.view.level(t) == Level::Land && !world.is_occupied(t));
        if free {
            place(world, x0, y0, &tiles);
            return true;
        }
    }
    false
}

/// Clears the square, places the heap, releases the rats.
pub fn place(world: &mut World<'_>, x0: i32, y0: i32, tiles: &[Tile]) {
    for &t in tiles {
        if let Some(id) = world.state.view.object_at(t) {
            world.remove_object(id, Removal::Disaster);
        }
    }
    let n = side(world);
    let Some(anchor) = Tile::new(x0, y0 + n - 1) else { return };
    if world.spawn_fixed(ObjectType::GARBAGE_DUMP, anchor, OnAdded::Skip).is_none() {
        return;
    }
    for &t in tiles {
        for creature in world.state.view.creatures_on(t).to_vec() {
            world.remove_creature(creature, Removal::Disaster);
        }
    }
    rats(world, x0, y0);
    started(world, DisasterKind::GarbageDump);
}

/// The swarm: each rat redraws its position until the tile is land and not occupied, then
/// is a new Rat (its direction draw comes before the next rat's position draws).
fn rats(world: &mut World<'_>, x0: i32, y0: i32) {
    let count = RATS_MIN + world.state.rng.below(RATS_SPREAD);
    for _ in 0..count {
        let Some(tile) = rat_tile(world, x0, y0) else { return };
        world.spawn_creature(RAT, tile, OnAdded::Apply);
    }
}

fn rat_tile(world: &mut World<'_>, x0: i32, y0: i32) -> Option<Tile> {
    let draw = |world: &mut World<'_>, base: i32| {
        let r = i32::try_from(world.state.rng.below(RAT_SQUARE)).unwrap_or(0);
        (base - r).clamp(0, MAP_SIZE - 1)
    };
    for _ in 0..=RAT_REDRAWS {
        let x = draw(world, x0 + RAT_DX);
        let y = draw(world, y0 + RAT_DY);
        let tile = Tile::new(x, y)?;
        if world.state.view.level(tile) == Level::Land && !world.is_occupied(tile) {
            return Some(tile);
        }
    }
    None
}

/// Pass A for the Garbage Dump (visited in random species order alongside animals): each
/// surviving dump regains its vigor in health, up to its max health. It never ages; eating it
/// down to health 0 removes it immediately (`hazards.md` §3, R14).
pub fn regain(world: &mut World<'_>) {
    let Some(common) = world.record(ObjectType::GARBAGE_DUMP).map(|r| r.common) else { return };
    let ids: Vec<_> = world.state.view.live_of_type(ObjectType::GARBAGE_DUMP).collect();
    for id in ids {
        if let Some(i) = world.state.individuals.get_mut(&id) {
            i.health = i.health.saturating_add(common.vigor).min(common.max_health);
        }
    }
}

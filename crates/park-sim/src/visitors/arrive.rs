//! Where visitors come from (`visitors.md` §1): the weekly arrival from the queue (a) and
//! gazebo rentals (b). Visitors coming out of a facility (c) are `facility.rs`'s.

use crate::object::{ObjectId, ObjectType};
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::{Level, MAP_SIZE, Tile};

use super::GAZEBO;
use super::facility::start_rental;

/// Position draws per individual before a rental stops placing (§1b): the first tile and 500
/// redraws.
pub const RENTAL_TRIES: u32 = 501;

/// Whether a new arrival may stand on `tile`: land, not occupied land (paths, Packed Earth
/// and Garbage are fine).
fn arrival_ground(world: &World<'_>, tile: Tile) -> bool {
    world.state.view.level(tile) == Level::Land && !world.is_occupied(tile)
}

/// The weekly arrival of a visitor (§1a): near a random individual of a random structure type
/// that has a visitor draw, else on a random tile; lost unless that tile is free land.
///
/// Draws: one discarded; the type search in R1's pass order with the next position drawn
/// right after each pick (before the picked type is tested); one for the individual; *x*,
/// *y* of the scatter; *x*, *y* of the fallback if needed; the two creation draws.
pub fn from_queue(world: &mut World<'_>) {
    let anchor = draw_structure(world);
    let scattered = anchor.and_then(|a| {
        let x = (a.x() + scatter(world)).clamp(0, MAP_SIZE - 1);
        let y = (a.y() + scatter(world)).clamp(0, MAP_SIZE - 1);
        Tile::new(x, y).filter(|t| (t.x(), t.y()) != (0, 0))
    });
    let tile = scattered.or_else(|| {
        let x = 1 + world.state.rng.below(126);
        let y = 1 + world.state.rng.below(126);
        Tile::new(i32::try_from(x).unwrap_or(0), i32::try_from(y).unwrap_or(0))
    });
    if let Some(tile) = tile.filter(|&t| arrival_ground(world, t)) {
        world.spawn_creature(ObjectType::VISITOR, tile, OnAdded::Apply);
    }
}

/// rand(7) − 3.
fn scatter(world: &mut World<'_>) -> i32 {
    i32::try_from(world.state.rng.below(7)).unwrap_or(3) - 3
}

/// The anchor of a random individual of a random structure type present with a visitor draw.
fn draw_structure(world: &mut World<'_>) -> Option<Tile> {
    let mut remaining: Vec<ObjectType> = world.tables.types().collect();
    world.state.rng.next_u15();
    let mut i = world.state.rng.index(remaining.len());
    let mut found = None;
    while i < remaining.len() {
        let t = remaining.swap_remove(i);
        if !remaining.is_empty() {
            i = world.state.rng.index(remaining.len());
        }
        let draws =
            world.record(t).and_then(|r| r.body.structure()).is_some_and(|s| s.visitor_draw != 0);
        if draws && world.state.view.has_live(t) {
            found = Some(t);
            break;
        }
    }
    let t = found?;
    let ids: Vec<ObjectId> = world.state.view.live_of_type(t).collect();
    let pick = world.state.rng.index(ids.len());
    let id = ids.get(pick)?;
    world.state.view.object(*id).map(|o| o.anchor)
}

/// How a gazebo rental went (§1b, `events.md` §4.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rental {
    /// Everyone was placed and the Gazebo started its animation: pay the fee.
    Placed,
    /// The park has no Gazebo: nothing happened (no draw).
    NoGazebo,
    /// An individual found no tile in [`RENTAL_TRIES`] draws: the rental stopped placing
    /// there (those already placed stay) and finished as usual, the Gazebo arriving: pay the
    /// fee all the same (`events.md` §4.5, as corrected by R13).
    Failed { placed: u32 },
}

/// A gazebo rental's individuals (`visitors.md` §1b): `count` visitors (or, for the Deer
/// Hunter's club, `individual` = Deer) around a random Gazebo, each on (*g<sub>x</sub>* + 5 −
/// rand(10), *g<sub>y</sub>* + 5 − rand(10)) clamped to 1 … 126 and redrawn until the tile
/// is land and not occupied land; then the Gazebo goes straight to arriving with nobody
/// inside. No sound, no money: the caller (3D's mail) queues the rental sound before and pays
/// the fee on [`Rental::Placed`] and [`Rental::Failed`]. When one individual's first tile and
/// 500 redraws are all refused, the rental stops placing (that individual and the rest are not
/// placed) and finishes as usual, the Gazebo arriving: the original catches its own error and
/// nothing is shown (`visitors.md` §1b, corrected by R13). Visitors start like any new
/// visitor, animals like any new animal (with the attraction rules, as any individual added).
///
/// `individual` must be [`ObjectType::VISITOR`] or an animal type; anything else places
/// nobody and fails.
pub fn rent_gazebo(world: &mut World<'_>, individual: ObjectType, count: u32) -> Rental {
    let gazebos: Vec<ObjectId> = world.state.view.live_of_type(GAZEBO).collect();
    if gazebos.is_empty() {
        return Rental::NoGazebo;
    }
    let pick = world.state.rng.index(gazebos.len());
    let Some(&gazebo) = gazebos.get(pick) else { return Rental::NoGazebo };
    let Some(anchor) = world.state.view.object(gazebo).map(|o| o.anchor) else {
        return Rental::NoGazebo;
    };
    let mut outcome = Rental::Placed;
    for placed in 0..count {
        let spawned = rental_tile(world, anchor)
            .and_then(|tile| world.spawn_creature(individual, tile, OnAdded::Apply));
        if spawned.is_none() {
            outcome = Rental::Failed { placed };
            break;
        }
    }
    start_rental(world, gazebo);
    outcome
}

/// A tile for one rental individual, or `None` after [`RENTAL_TRIES`] failed draws.
fn rental_tile(world: &mut World<'_>, anchor: Tile) -> Option<Tile> {
    for _ in 0..RENTAL_TRIES {
        let x = (anchor.x() + 5 - near(world)).clamp(1, MAP_SIZE - 2);
        let y = (anchor.y() + 5 - near(world)).clamp(1, MAP_SIZE - 2);
        if let Some(t) = Tile::new(x, y).filter(|&t| arrival_ground(world, t)) {
            return Some(t);
        }
    }
    None
}

/// rand(10).
fn near(world: &mut World<'_>) -> i32 {
    i32::try_from(world.state.rng.below(10)).unwrap_or(0)
}

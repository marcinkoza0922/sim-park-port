//! One visitor's movement step (`visitors.md` §3) and path following (§4).
//!
//! A visitor is walking or turning. Between tile centres it advances by its speed *p*; at a
//! centre it decides: follow the path it stands on (94/100, if the path has a join), else
//! wander (a 90° turn with chance 1/3, else a step straight on). A step it isn't allowed to
//! take becomes a 90° turn. A turn lasts one tick (visitors have no `Turn` list), the next
//! tick takes the new direction without moving, and the one after decides again.

use crate::motion::{Motion, TurnState};
use crate::object::{ColourSet, Creature, InUse, ObjectId, ObjectType, PROGRESS_CENTRE, UsePhase};
use crate::state::{World, is_path};
use crate::tables::Tables;
use crate::tile::{Dir, Level, Tile};

use super::facility;

/// The visitor's speed when its definition has none: the shipped `Speed` (§6; the original's
/// 2 before the definition is first read is not reproduced).
pub const DEFAULT_SPEED: i32 = 3;
/// Out of 100: a decision on a joined path follows it.
pub const PATH_CHANCE: u32 = 94;

const CENTRE: i32 = PROGRESS_CENTRE as i32;
const MAX: i32 = crate::object::PROGRESS_MAX as i32;

/// The visitor type's movement constants, from animation definition 30000.
#[derive(Debug, Clone, Copy)]
pub struct Walker {
    /// *p*, progress per tick.
    pub speed: i32,
    /// Ticks a turn lasts: max(⌊`Turn` entries / 4⌋, 1), so 1 for the shipped visitor.
    pub turn_ticks: u8,
}

impl Walker {
    pub fn new(tables: &Tables) -> Self {
        let anim = tables.anim(ObjectType::VISITOR);
        let speed = anim
            .and_then(|a| a.speed)
            .and_then(|s| i32::try_from(s).ok())
            .unwrap_or(DEFAULT_SPEED)
            .clamp(1, MAX);
        let turn = anim.and_then(|a| a.turn.as_ref()).map_or(0, |t| t.len() / 4);
        Self { speed, turn_ticks: u8::try_from(turn).unwrap_or(u8::MAX).max(1) }
    }
}

/// The two directions at 90° to `dir`: the −*x*/−*y* side first, then the +*x*/+*y* side.
pub fn sides(dir: Dir) -> [Dir; 2] {
    match dir {
        Dir::Ne | Dir::Sw => [Dir::Nw, Dir::Se],
        Dir::Se | Dir::Nw => [Dir::Ne, Dir::Sw],
    }
}

/// What a step from one tile to the next is allowed as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Free land, or a path, Packed Earth or Garbage on any terrain.
    Open,
    /// Into a free facility from its entrance tile: the facility becomes reserved.
    Into(ObjectId),
}

/// Whether a visitor at the centre of `from` may step in direction `dir` (§3, "Trying to
/// step"), and how.
pub fn allowed(world: &World<'_>, from: Tile, dir: Dir) -> Option<Step> {
    let to = from.neighbour(dir)?;
    let view = &world.state.view;
    if view.level(to) == Level::Land && !world.is_occupied(to) {
        return Some(Step::Open);
    }
    let id = view.object_at(to)?;
    let object = view.object(id)?;
    if object.object_type.is_ground_covering() || is_path(world.tables, object.object_type) {
        return Some(Step::Open);
    }
    let free_facility = object.in_use.is_none() && facility::is_facility(world.tables, object);
    (free_facility && crate::paths::entrance_of(world.tables, object) == Some(from))
        .then_some(Step::Into(id))
}

/// One movement step of visitor `id`.
pub fn step(world: &mut World<'_>, walker: Walker, id: ObjectId) {
    let Some(mut c) = world.state.view.creature(id).cloned() else { return };
    match c.motion {
        Motion::Turning { state, tick } => {
            c.motion = if tick.saturating_add(1) < walker.turn_ticks {
                Motion::Turning { state, tick: tick + 1 }
            } else {
                Motion::Walking(state.to())
            };
            world.state.view.update_creature(id, c);
        }
        Motion::Walking(dir) if i32::from(c.progress) != CENTRE => {
            advance(world, walker, id, c, dir);
        }
        Motion::Walking(dir) => decide(world, walker, id, c, dir),
    }
}

/// Between centres: *v* moves by *p*; −*y* changes tile at 48 and −*x* at 0, both to the new
/// tile's centre. (+*x* and +*y* changed tile when they set off; with a speed dividing 24
/// they stop at the centre. With another speed they run on as the animals' quirk says.)
fn advance(world: &mut World<'_>, walker: Walker, id: ObjectId, mut c: Creature, dir: Dir) {
    let mut v = i32::from(c.progress);
    let mut next = None;
    match dir {
        Dir::Ne | Dir::Se => {
            v += walker.speed;
            if v >= MAX {
                (v, next) = (CENTRE, c.tile.offset(0, -1));
            }
        }
        Dir::Sw | Dir::Nw => {
            v -= walker.speed;
            if v <= 0 {
                (v, next) = (CENTRE, c.tile.offset(-1, 0));
            }
        }
    }
    c.progress = progress(v);
    move_to(world, id, c, next);
}

/// Stores the visitor, on `next` if it changed tile; a tile change onto a structure's
/// footprint takes it inside (§5).
fn move_to(world: &mut World<'_>, id: ObjectId, mut c: Creature, next: Option<Tile>) {
    if let Some(tile) = next {
        c.tile = tile;
    }
    let colours = c.colours;
    world.state.view.update_creature(id, c);
    if let Some(tile) = next {
        facility::stepped_on(world, id, tile, colours);
    }
}

/// The decision at a tile centre.
pub(super) fn decide(world: &mut World<'_>, walker: Walker, id: ObjectId, c: Creature, dir: Dir) {
    if let Some(joins) = path_joins(world, c.tile).filter(|&j| j != 0)
        && world.state.rng.below(100) < PATH_CHANCE
    {
        return follow(world, walker, id, c, dir, joins);
    }
    wander(world, walker, id, c, dir);
}

/// The join mask of the path on `tile`, if it holds one.
fn path_joins(world: &World<'_>, tile: Tile) -> Option<u8> {
    let view = &world.state.view;
    let object = view.object(view.object_at(tile)?)?;
    is_path(world.tables, object.object_type).then_some(object.joins)
}

/// §4: straight on if there's a join ahead and no side join or a coin says so; else toward a
/// side join (either of two with even odds); with neither, wander.
fn follow(world: &mut World<'_>, walker: Walker, id: ObjectId, c: Creature, dir: Dir, joins: u8) {
    let ahead = joins & dir.bit() != 0;
    let open: Vec<Dir> = sides(dir).into_iter().filter(|s| joins & s.bit() != 0).collect();
    if ahead && (open.is_empty() || world.state.rng.below(2) == 0) {
        return try_step(world, walker, id, c, dir);
    }
    let side = match open.as_slice() {
        [] => return wander(world, walker, id, c, dir),
        [only] => *only,
        [first, second] => {
            if world.state.rng.below(2) == 0 {
                *first
            } else {
                *second
            }
        }
        _ => return,
    };
    turn(world, id, c, dir, side);
}

/// §3: a 90° turn with chance 1/3, else a step straight on.
fn wander(world: &mut World<'_>, walker: Walker, id: ObjectId, c: Creature, dir: Dir) {
    if world.state.rng.below(3) == 0 {
        turn_either(world, id, c, dir);
    } else {
        try_step(world, walker, id, c, dir);
    }
}

/// Sets off toward the next tile if allowed, else turns.
pub(super) fn try_step(
    world: &mut World<'_>,
    walker: Walker,
    id: ObjectId,
    mut c: Creature,
    dir: Dir,
) {
    let Some(step) = allowed(world, c.tile, dir) else {
        return turn_either(world, id, c, dir);
    };
    if let Step::Into(facility) = step {
        let colours = c.colours.unwrap_or(ColourSet(0));
        let reserved = InUse { colours, phase: UsePhase::Reserved, frame: 0 };
        world.state.view.edit_object(facility, |s| s.in_use = Some(reserved));
    }
    let p = walker.speed;
    let (v, next) = match dir {
        Dir::Ne => (CENTRE + p, None),
        Dir::Nw => (CENTRE - p, None),
        Dir::Se => (p, c.tile.neighbour(dir)),
        Dir::Sw => (MAX - p, c.tile.neighbour(dir)),
    };
    c.progress = progress(v);
    move_to(world, id, c, next);
}

/// A 90° turn to either side, even odds.
fn turn_either(world: &mut World<'_>, id: ObjectId, c: Creature, dir: Dir) {
    let [minus, plus] = sides(dir);
    let side = if world.state.rng.below(2) == 0 { minus } else { plus };
    turn(world, id, c, dir, side);
}

fn turn(world: &mut World<'_>, id: ObjectId, mut c: Creature, from: Dir, to: Dir) {
    let Some(state) = TurnState::between(from, to) else { return };
    c.motion = Motion::Turning { state, tick: 0 };
    world.state.view.update_creature(id, c);
}

fn progress(v: i32) -> u8 {
    u8::try_from(v.clamp(0, MAX)).unwrap_or(PROGRESS_CENTRE)
}

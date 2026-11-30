//! The creature tick for animals (`animals.md` §1–§5): walking between tile centres, the
//! decision at a centre (turn with chance 1/3, else step if the next tile is passable, else
//! turn), steering towards the target, turning states and their timing, flyers' wrapping and
//! fixed heading, and the jumping fish vanishing.

use std::collections::BTreeMap;

use super::species::Species;
use crate::command::Removal;
use crate::motion::{Motion, TurnState};
use crate::object::{Creature, ObjectId, PROGRESS_CENTRE, PROGRESS_MAX};
use crate::state::{World, is_path};
use crate::tile::{Dir, Level, MAP_SIZE, Tile};

/// One tick of every individual of an animal species, in handle order.
pub fn tick(world: &mut World<'_>, species: &Species, targets: &BTreeMap<ObjectId, Tile>) {
    let ids: Vec<ObjectId> = world.state.view.live_of_type(species.object_type).collect();
    for id in ids {
        let Some(creature) = world.state.view.creature(id).cloned() else { continue };
        match step(world, species, creature, targets.get(&id).copied()) {
            Some(next) => world.state.view.update_creature(id, next),
            None => world.remove_creature(id, Removal::Sim),
        }
    }
}

/// The creature's state after one tick; `None` if it vanishes (a jumping fish).
pub fn step(
    world: &mut World<'_>,
    species: &Species,
    mut creature: Creature,
    target: Option<Tile>,
) -> Option<Creature> {
    match creature.motion {
        Motion::Turning { state, tick } => {
            // max(m, 1) ticks of turning frames, then one tick facing the new way.
            creature.motion = if tick.saturating_add(1) < species.turn_ticks {
                Motion::Turning { state, tick: tick + 1 }
            } else {
                Motion::Walking(state.to())
            };
        }
        Motion::Walking(dir) if creature.progress != PROGRESS_CENTRE => {
            advance(&mut creature, dir, species.speed, species.flyer);
        }
        Motion::Walking(dir) => decide(world, species, &mut creature, dir, target)?,
    }
    Some(creature)
}

/// The tile next to `tile` in `dir`, wrapping round the map edges (flyers).
fn wrapped(tile: Tile, dir: Dir) -> Tile {
    let (dx, dy) = dir.offset();
    let x = (tile.x() + dx).rem_euclid(MAP_SIZE);
    let y = (tile.y() + dy).rem_euclid(MAP_SIZE);
    Tile::new(x, y).unwrap_or(tile)
}

/// Moves to the neighbour in `dir` (flyers wrap; others never leave the map, since the step
/// was checked when it started).
fn move_to(creature: &mut Creature, dir: Dir, flyer: bool) {
    creature.tile = if flyer {
        wrapped(creature.tile, dir)
    } else {
        creature.tile.neighbour(dir).unwrap_or(creature.tile)
    };
}

/// A tick mid-step (`animals.md` §3): NE and SE add *S* (at 48: on to (x, y − 1), centre),
/// SW and NW subtract it (at 0: on to (x − 1, y), centre).
fn advance(creature: &mut Creature, dir: Dir, speed: u8, flyer: bool) {
    let v = i32::from(creature.progress);
    let s = i32::from(speed);
    let v = match dir {
        Dir::Ne | Dir::Se => v + s,
        Dir::Sw | Dir::Nw => v - s,
    };
    settle(creature, v, flyer);
}

/// Stores progress `v`, crossing to the next tile at either end of the track.
fn settle(creature: &mut Creature, v: i32, flyer: bool) {
    let centre = PROGRESS_CENTRE;
    if v >= i32::from(PROGRESS_MAX) {
        move_to(creature, Dir::Ne, flyer);
        creature.progress = centre;
    } else if v <= 0 {
        move_to(creature, Dir::Nw, flyer);
        creature.progress = centre;
    } else {
        creature.progress = u8::try_from(v).unwrap_or(centre);
    }
}

/// Starts a step from the centre (`animals.md` §3): SE and SW change tile at once.
fn start_step(creature: &mut Creature, dir: Dir, speed: u8, flyer: bool) {
    let s = i32::from(speed);
    let centre = i32::from(PROGRESS_CENTRE);
    let v = match dir {
        Dir::Ne => centre + s,
        Dir::Nw => centre - s,
        Dir::Se => {
            move_to(creature, Dir::Se, flyer);
            s
        }
        Dir::Sw => {
            move_to(creature, Dir::Sw, flyer);
            i32::from(PROGRESS_MAX) - s
        }
    };
    settle(creature, v, flyer);
}

/// The next tile if a non-flyer may step onto it (`animals.md` §4, Passability): on the map,
/// its level in the terrain mask, not occupied land, not a bridge.
pub fn passable(world: &World<'_>, species: &Species, from: Tile, dir: Dir) -> Option<Tile> {
    let next = from.neighbour(dir)?;
    let view = &world.state.view;
    let level = view.level(next);
    let bridge = level.is_water()
        && view
            .object_at(next)
            .and_then(|id| view.object(id))
            .is_some_and(|o| is_path(world.tables, o.object_type));
    (species.terrain & level.mask_bit() != 0 && !world.is_occupied(next) && !bridge).then_some(next)
}

/// The direction a quarter turn from `dir` ends in: towards +x or −x when walking NE or SW,
/// towards +y or −y when walking SE or NW.
fn turned(dir: Dir, plus: bool) -> Dir {
    match (dir, plus) {
        (Dir::Ne | Dir::Sw, true) => Dir::Se,
        (Dir::Ne | Dir::Sw, false) => Dir::Nw,
        (Dir::Se | Dir::Nw, true) => Dir::Sw,
        (Dir::Se | Dir::Nw, false) => Dir::Ne,
    }
}

/// Which side a non-flyer turns to (`animals.md` §4): the target's side with chance 90 %
/// (a coin if level with it), else even odds. With no target only the even-odds draw.
fn plus_side(world: &mut World<'_>, at: Tile, dir: Dir, target: Option<Tile>) -> bool {
    let rng = &mut world.state.rng;
    if let Some(t) = target
        && rng.below(100) >= 10
    {
        let (mine, theirs) =
            if matches!(dir, Dir::Ne | Dir::Sw) { (at.x(), t.x()) } else { (at.y(), t.y()) };
        return match theirs.cmp(&mine) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Equal => rng.below(2) == 0,
        };
    }
    rng.below(100) < 50
}

fn start_turn(creature: &mut Creature, from: Dir, to: Dir) {
    if let Some(state) = TurnState::between(from, to) {
        creature.motion = Motion::Turning { state, tick: 0 };
    }
}

/// The decision at a tile centre. `None` if the creature vanishes.
fn decide(
    world: &mut World<'_>,
    species: &Species,
    creature: &mut Creature,
    dir: Dir,
    target: Option<Tile>,
) -> Option<()> {
    let at = creature.tile;
    if species.fish {
        return fish_decide(world, species, creature, dir);
    }
    let turn = world.state.rng.below(3) == 0;
    if species.flyer {
        // A flyer keeps heading up or down the screen and is never blocked.
        if turn {
            let to = match dir {
                Dir::Se => Dir::Sw,
                Dir::Sw => Dir::Se,
                Dir::Ne => Dir::Nw,
                Dir::Nw => Dir::Ne,
            };
            start_turn(creature, dir, to);
        } else {
            start_step(creature, dir, species.speed, true);
        }
        return Some(());
    }
    if !turn && passable(world, species, at, dir).is_some() {
        start_step(creature, dir, species.speed, false);
    } else {
        let plus = plus_side(world, at, dir, target);
        start_turn(creature, dir, turned(dir, plus));
    }
    Some(())
}

/// The jumping fish at a centre (`animals.md` §4): with chance 2/3, heading NE or NW on deep
/// water with no fixed object, it steps (water only) or turns if blocked; otherwise it
/// vanishes.
fn fish_decide(
    world: &mut World<'_>,
    species: &Species,
    creature: &mut Creature,
    dir: Dir,
) -> Option<()> {
    let at = creature.tile;
    let stays = world.state.rng.below(3) != 0;
    let view = &world.state.view;
    if !stays
        || view.level(at) != Level::Deep
        || view.object_at(at).is_some()
        || !matches!(dir, Dir::Ne | Dir::Nw)
    {
        return None;
    }
    let next = passable(world, species, at, dir).filter(|&t| world.state.view.level(t).is_water());
    if next.is_some() {
        start_step(creature, dir, species.speed, false);
    } else {
        let plus = plus_side(world, at, dir, None);
        start_turn(creature, dir, turned(dir, plus));
    }
    Some(())
}

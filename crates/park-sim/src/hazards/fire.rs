//! Fire (`hazards.md` §2): what burns, starting a fire, spreading and burning out on the
//! creature tick, hydrants, and the fire's loop animation.
//!
//! The Water tool puts a fire out through the core's terrain rule (fire types are land-only,
//! so making the tile shallow removes it, with no Charred Ground); the bulldozer refuses fires
//! (core). Rizzo staying away while a fire burns is the core's evaluation pass.

use park_formats::anim_def::DEFAULT_LINGER;
use park_formats::object_table::Category;

use crate::command::Removal;
use crate::object::{ColourSet, InUse, ObjectId, ObjectType, PlacedObject, UsePhase};
use crate::session::DisasterKind;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::{Level, Tile};

use super::{AWARDS, FIRE_HYDRANT, TRASH_CAN, category, random_live, scan_species, started};

/// Tries of a fire start.
pub const START_TRIES: u32 = 300;
/// Each tick a fire acts with chance 1 in this…
pub const ACT_ODDS: u32 = 10;
/// …and then burns out with chance 1 in this, else tries a neighbour.
pub const BURN_OUT_ODDS: u32 = 18;
/// Full hydrant protection.
pub const PROTECTED: u32 = 1000;
/// A hydrant protects fully within this squared distance (12 tiles)…
pub const HYDRANT_FULL_D2: i32 = 144;
/// …and partly within this one (48 tiles), by `⌊HYDRANT_SCALE / d²⌋`.
pub const HYDRANT_REACH_D2: i32 = 2304;
pub const HYDRANT_SCALE: i32 = 144_000;
/// A fire's loop length when its type has no `Loop` list.
pub const DEFAULT_LOOP: usize = 5;

/// Types that never burn, whatever the tile (`hazards.md` §2, What burns).
fn never_burns(t: ObjectType) -> bool {
    t.is_fire()
        || t == ObjectType::CHARRED_GROUND
        || AWARDS.contains(&t)
        || t == TRASH_CAN
        || t == FIRE_HYDRANT
        || t == ObjectType::PATH
        || t == ObjectType::PACKED_EARTH
}

/// A type the fire start may choose (§2, Starting a fire, step 1): a tree, shrub,
/// grass/flower or people-stuff type with a live individual, not Dirt Path, an award, a Fire,
/// Charred Ground, a Trash Can or a Fire Hydrant (Packed Earth may be chosen; it never burns).
fn start_candidate(world: &World<'_>, t: ObjectType) -> bool {
    let burnable_category = matches!(
        category(world, t),
        Some(Category::Tree | Category::Shrub | Category::GrassOrFlower | Category::PeopleStuff)
    );
    let excluded = never_burns(t) && t != ObjectType::PACKED_EARTH;
    burnable_category && !excluded && world.state.view.has_live(t)
}

/// The hydrant protection *P* of `tile`, 0 … 1000.
pub fn protection(world: &World<'_>, tile: Tile) -> u32 {
    let view = &world.state.view;
    let mut p: u32 = 0;
    for id in view.of_type(FIRE_HYDRANT) {
        if p >= PROTECTED {
            break;
        }
        let Some(h) = view.object(id).map(|o| o.anchor) else { continue };
        let (dx, dy) = (h.x() - tile.x(), h.y() - tile.y());
        let d2 = dx * dx + dy * dy;
        if d2 < HYDRANT_FULL_D2 {
            p = PROTECTED;
        } else if d2 < HYDRANT_REACH_D2 {
            p = p.saturating_add(u32::try_from(HYDRANT_SCALE / d2).unwrap_or(0));
        }
    }
    p.min(PROTECTED)
}

/// Tries to set `tile` alight (§2, What burns): a land tile with a fixed object, passing the
/// hydrant draw (`rand(1000)` ≥ *P*, drawn whenever the tile is land with an object), whose
/// object can burn. Returns whether it burnt.
pub fn ignite(world: &mut World<'_>, tile: Tile) -> bool {
    let view = &world.state.view;
    if view.level(tile) != Level::Land {
        return false;
    }
    let Some(id) = view.object_at(tile) else { return false };
    let p = protection(world, tile);
    if world.state.rng.below(PROTECTED) < p {
        return false;
    }
    let Some(object) = world.state.view.object(id).cloned() else { return false };
    if never_burns(object.object_type) {
        return false;
    }
    burn(world, id, &object);
    true
}

/// The fire type an object turns into: shrubs 191, trees 192, anything else 190.
fn fire_type(world: &World<'_>, burnt: ObjectType) -> ObjectType {
    match category(world, burnt) {
        Some(Category::Shrub) => ObjectType::FIRE_SHRUB,
        Some(Category::Tree) => ObjectType::FIRE_TREE,
        _ => ObjectType::FIRE_GROUND,
    }
}

/// A footprint's tiles in the order fire takes them: column by column from the anchor's
/// towards larger *x*, each from its smallest *y* to the anchor's row.
fn burn_order(object: &PlacedObject) -> Vec<Tile> {
    let n = i32::from(object.footprint.max(1));
    let (ax, ay) = (object.anchor.x(), object.anchor.y());
    (0..n).flat_map(|dx| (0..n).rev().filter_map(move |k| Tile::new(ax + dx, ay - k))).collect()
}

/// Burns a fixed object: it is removed (whole footprint), and on every tile it covered the
/// creatures are removed and a fire is placed.
fn burn(world: &mut World<'_>, id: ObjectId, object: &PlacedObject) {
    let fire = fire_type(world, object.object_type);
    world.remove_object(id, Removal::Fire);
    for tile in burn_order(object) {
        for creature in world.state.view.creatures_on(tile).to_vec() {
            world.remove_creature(creature, Removal::Fire);
        }
        spawn(world, fire, tile);
    }
}

/// A new fire on `tile`, at the first entry of its loop. No draw.
pub fn spawn(world: &mut World<'_>, fire: ObjectType, tile: Tile) -> Option<ObjectId> {
    let id = world.spawn_fixed(fire, tile, OnAdded::Skip)?;
    world.state.view.edit_object(id, |s| s.in_use = Some(looping(0)));
    Some(id)
}

fn looping(frame: u8) -> InUse {
    InUse { colours: ColourSet(0), phase: UsePhase::Using, frame }
}

/// The fire disaster (§2, Starting a fire): up to 300 tries of a random qualifying type, a
/// random live individual of it, and its (anchor) tile set alight. The first try that burns
/// starts the disaster. Returns whether it started.
pub fn start(world: &mut World<'_>) -> bool {
    for _ in 0..START_TRIES {
        let Some(t) = scan_species(world, start_candidate) else { continue };
        let Some(id) = random_live(world, t) else { continue };
        let Some(tile) = world.state.view.object(id).map(|o| o.anchor) else { continue };
        if ignite(world, tile) {
            started(world, DisasterKind::Fire);
            return true;
        }
    }
    false
}

/// The creature tick for one fire type (§2, Spreading and burning out): its fires in list
/// (handle) order, each noting the next before it acts, so fires it creates of the same type
/// are visited this tick unless it was the last.
pub fn tick(world: &mut World<'_>, species: ObjectType) {
    let mut current = world.state.view.of_type(species).next();
    while let Some(id) = current {
        let next = world.state.view.of_type(species).find(|&n| n > id);
        act(world, id);
        current = next.and_then(|n| world.state.view.of_type(species).find(|&m| m >= n));
    }
}

/// One fire's tick: rand(10) = 0 acts, then rand(18) = 0 burns out, else a neighbour at
/// (rand(3) − 1, rand(3) − 1) is tried; a fire that doesn't burn out advances its loop.
fn act(world: &mut World<'_>, id: ObjectId) {
    let Some((tile, fire)) = world.state.view.object(id).map(|o| (o.anchor, o.object_type)) else {
        return;
    };
    if world.state.rng.below(ACT_ODDS) == 0 {
        if world.state.rng.below(BURN_OUT_ODDS) == 0 {
            return burn_out(world, id, tile);
        }
        let dx = offset(world);
        let dy = offset(world);
        if let Some(n) = tile.offset(dx, dy) {
            ignite(world, n);
        }
    }
    animate(world, id, fire);
}

fn offset(world: &mut World<'_>) -> i32 {
    i32::try_from(world.state.rng.below(3)).unwrap_or(1) - 1
}

/// The fire is removed and Charred Ground placed on its tile.
fn burn_out(world: &mut World<'_>, id: ObjectId, tile: Tile) {
    world.remove_object(id, Removal::Sim);
    world.spawn_fixed(ObjectType::CHARRED_GROUND, tile, OnAdded::Skip);
}

/// Advances a fire's loop one entry; at the end of each pass, the `LLinger` draw (no effect:
/// fires have no `Away` list).
fn animate(world: &mut World<'_>, id: ObjectId, fire: ObjectType) {
    let def = world.tables.anim(fire);
    let len = def
        .and_then(|d| d.loop_frames.as_ref())
        .map_or(DEFAULT_LOOP, |f| f.iter().count())
        .clamp(1, usize::from(u8::MAX));
    let linger = def.and_then(|d| d.linger).unwrap_or(DEFAULT_LINGER);
    let now = world.state.view.object(id).and_then(|o| o.in_use).map_or(0, |u| u.frame);
    let mut next = usize::from(now) + 1;
    if next >= len {
        next = 0;
        world.state.rng.below(linger);
    }
    let frame = u8::try_from(next).unwrap_or(0);
    world.state.view.edit_object(id, |s| s.in_use = Some(looping(frame)));
}

//! Facilities in use (`visitors.md` §5): reserved, arriving, in use, leaving, free again with a
//! visitor put back on the exit tile.
//!
//! The visitor inside is not a creature while it lasts; the facility keeps its colour set in
//! [`InUse`]. The lists advance one entry per tick in the creature tick (the type's `Speed` is
//! not used), so a list of *n* entries shows for *n* ticks.

use park_formats::object_table::{Body, SpecialKind};

use crate::command::{Event, Removal};
use crate::motion::Motion;
use crate::object::{ColourSet, InUse, ObjectId, ObjectType, PlacedObject, UsePhase};
use crate::paths::entrance_offset;
use crate::spawn::OnAdded;
use crate::state::{World, is_structure};
use crate::tables::Tables;
use crate::tile::{Dir, Tile};

use super::MERRY_GO_ROUND;
use super::walk::Walker;

/// The sound a visitor entering the Merry-Go-Round queues (§5).
pub const MERRY_GO_ROUND_SOUND: u32 = 20_085;

/// A facility: a structure (not a ground covering) whose type has an entrance.
pub fn is_facility(tables: &Tables, object: &PlacedObject) -> bool {
    is_structure(tables, object.object_type)
        && entrance_offset(tables, object.object_type).is_some()
}

/// Whether this subsystem animates the in-use state of `object_type`: the visitors'
/// structures (People Stuff of ordinary or award kind, so facilities and the rented Gazebo),
/// not fires or the other disaster types, whose `InUse` belongs to the hazards.
pub fn animates(tables: &Tables, object_type: ObjectType) -> bool {
    is_structure(tables, object_type)
        && tables
            .record(object_type)
            .is_some_and(|r| matches!(r.special_kind(), SpecialKind::Ordinary | SpecialKind::Award))
}

/// The lengths of a type's `Toward`, `Loop` and `Away` lists and its `LLinger`.
#[derive(Debug, Clone, Copy)]
struct Lists {
    toward: u64,
    using: u64,
    away: u64,
    linger: u32,
}

impl Lists {
    fn of(tables: &Tables, object_type: ObjectType) -> Self {
        let anim = tables.anim(object_type);
        let len = |f: Option<&park_formats::anim_def::Frames>| {
            f.map_or(0, park_formats::anim_def::Frames::len)
        };
        Self {
            toward: len(anim.and_then(|a| a.toward.as_ref())),
            using: len(anim.and_then(|a| a.loop_frames.as_ref())),
            away: len(anim.and_then(|a| a.away.as_ref())),
            linger: anim.map_or(
                park_formats::anim_def::DEFAULT_LINGER,
                park_formats::anim_def::AnimDef::linger_or_default,
            ),
        }
    }
}

/// The structure tick for `object_type`: every individual in use (not merely reserved), in
/// handle order, shows its next list entry or moves on to its next state.
pub fn tick(world: &mut World<'_>, object_type: ObjectType) {
    let lists = Lists::of(world.tables, object_type);
    let ids: Vec<ObjectId> = world.state.view.live_of_type(object_type).collect();
    for id in ids {
        let Some(u) = world.state.view.object(id).and_then(|o| o.in_use) else { continue };
        let next = u64::from(u.frame) + 1;
        let state = match u.phase {
            UsePhase::Reserved => continue,
            UsePhase::Arriving if next < lists.toward => Some(InUse { frame: frame(next), ..u }),
            UsePhase::Arriving => after_arriving(u, lists),
            UsePhase::Using if next < lists.using => Some(InUse { frame: frame(next), ..u }),
            UsePhase::Using => end_of_pass(world, u, lists),
            UsePhase::Leaving if next < lists.away => Some(InUse { frame: frame(next), ..u }),
            UsePhase::Leaving => None,
        };
        world.state.view.edit_object(id, |s| s.in_use = state);
        if state.is_none() {
            come_out(world, id, u.colours);
        }
    }
}

fn frame(n: u64) -> u8 {
    u8::try_from(n).unwrap_or(u8::MAX)
}

/// The end of the `Toward` list: in use, or leaving if the type has no `Loop` list (free at
/// once if it has no `Away` list either).
fn after_arriving(u: InUse, lists: Lists) -> Option<InUse> {
    if lists.using > 0 {
        Some(InUse { phase: UsePhase::Using, frame: 0, ..u })
    } else {
        leaving(u, lists)
    }
}

/// The end of a pass through the `Loop` list: leave with chance 1/`LLinger` if the type has
/// an `Away` list, else another pass.
fn end_of_pass(world: &mut World<'_>, u: InUse, lists: Lists) -> Option<InUse> {
    if lists.away > 0 && world.state.rng.below(lists.linger) == 0 {
        leaving(u, lists)
    } else {
        Some(InUse { phase: UsePhase::Using, frame: 0, ..u })
    }
}

fn leaving(u: InUse, lists: Lists) -> Option<InUse> {
    (lists.away > 0).then_some(InUse { phase: UsePhase::Leaving, frame: 0, ..u })
}

/// A visitor's tile just changed to `tile` (§3, "Changing tile"). If a structure stands there
/// the visitor goes in: a reserved facility (the one it set off into from the entrance)
/// starts arriving in the visitor's colours, with the Merry-Go-Round's sound; anything else
/// keeps its state and the visitor is lost (the rules make that impossible, short of a
/// structure built in the visitor's way while it walked). A reserved facility bulldozed or
/// burnt meanwhile left nothing there, and the visitor walks on.
pub fn stepped_on(world: &mut World<'_>, id: ObjectId, tile: Tile, colours: Option<ColourSet>) {
    let view = &world.state.view;
    let Some(fid) = view.object_at(tile) else { return };
    let Some(object) = view.object(fid) else { return };
    let object_type = object.object_type;
    if !is_structure(world.tables, object_type) {
        return;
    }
    let reserved = object.in_use.is_some_and(|u| u.phase == UsePhase::Reserved);
    world.remove_creature(id, Removal::Sim);
    if !reserved {
        return;
    }
    let colours = colours.unwrap_or(ColourSet(0));
    let arriving = InUse { colours, phase: UsePhase::Arriving, frame: 0 };
    world.state.view.edit_object(fid, |s| s.in_use = Some(arriving));
    if object_type == MERRY_GO_ROUND {
        world.emit(Event::FacilitySound { sound: MERRY_GO_ROUND_SOUND, facility: object_type });
    }
}

/// The exit tile's offset: `ExitTile`, else the entrance.
fn exit_offset(tables: &Tables, object_type: ObjectType) -> Option<(i32, i32)> {
    if let Some(e) = tables.anim(object_type).and_then(|a| a.exit_tile) {
        return Some((e.x, e.y));
    }
    entrance_offset(tables, object_type)
}

/// The direction and progress a visitor coming out at exit offset (*dx*, *dy*) of a facility
/// with footprint side `side` starts with (§5, the first matching row), for speed `p`.
pub fn exit_motion(dx: i32, dy: i32, side: i32, p: i32) -> Option<(Dir, i32)> {
    let max = i32::from(crate::object::PROGRESS_MAX);
    let centre = i32::from(crate::object::PROGRESS_CENTRE);
    if dx == -1 {
        Some((Dir::Nw, centre))
    } else if dx == side {
        Some((Dir::Se, p))
    } else if dy == 1 {
        Some((Dir::Sw, max - p))
    } else if dy == -side {
        Some((Dir::Ne, centre))
    } else {
        None
    }
}

/// The leaving list ended: a visitor is put back on the exit tile in the colours the
/// facility kept, walking away from the footprint. With no exit beside the footprint (the
/// Gazebo has none) or an exit off the map, nobody comes out. The exit tile isn't checked.
fn come_out(world: &mut World<'_>, facility: ObjectId, colours: ColourSet) {
    let Some(object) = world.state.view.object(facility) else { return };
    let (object_type, anchor, side) = (object.object_type, object.anchor, object.footprint);
    let side = match world.record(object_type).map(|r| r.body) {
        Some(Body::Structure(s)) => i32::from(s.side()),
        _ => i32::from(side.max(1)),
    };
    let Some((dx, dy)) = exit_offset(world.tables, object_type) else { return };
    let p = Walker::new(world.tables).speed;
    let Some((dir, v)) = exit_motion(dx, dy, side, p) else { return };
    let Some(tile) = anchor.offset(dx, dy) else { return };
    // Created like any new visitor (both creation draws), then given the facility's colours,
    // direction and progress.
    let Some(id) = world.spawn_creature(ObjectType::VISITOR, tile, OnAdded::Skip) else {
        return;
    };
    let Some(mut c) = world.state.view.creature(id).cloned() else { return };
    c.colours = Some(colours);
    c.motion = Motion::Walking(dir);
    c.progress = u8::try_from(v).unwrap_or(crate::object::PROGRESS_CENTRE);
    world.state.view.update_creature(id, c);
}

/// A rental sets `gazebo` straight to arriving with nobody inside (colour set 0), restarting
/// it if it was still animating (§5, "Gazebo").
pub fn start_rental(world: &mut World<'_>, gazebo: ObjectId) {
    let arriving = InUse { colours: ColourSet(0), phase: UsePhase::Arriving, frame: 0 };
    world.state.view.edit_object(gazebo, |s| s.in_use = Some(arriving));
}

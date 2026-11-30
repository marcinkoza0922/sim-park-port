//! Litter and Garbage (`visitors.md` §8): the visitors' weekly age and litter drop in the first
//! park-wide update, trash cans, and Garbage's weekly regain.

use std::collections::BTreeMap;

use park_formats::object_table::Category;

use crate::command::Removal;
use crate::object::{ObjectId, ObjectType};
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::Tile;

/// The Trash Can.
pub const TRASH_CAN: ObjectType = ObjectType(176);
/// Out of 1000: a visitor tries to drop litter this week.
pub const LITTER_CHANCE: u32 = 20;
/// Full protection.
pub const FULL: u32 = 1000;

/// The first park-wide update's visitor work: every visitor walking the park, in handle order,
/// is a week older, then tries to litter with chance 20/1000. Returns the new ages (visitors
/// that are gone drop out).
pub fn week(world: &mut World<'_>, ages: &BTreeMap<ObjectId, u32>) -> BTreeMap<ObjectId, u32> {
    let visitors: Vec<ObjectId> = world.state.view.live_of_type(ObjectType::VISITOR).collect();
    let cans: Vec<Tile> = world
        .state
        .view
        .of_type(TRASH_CAN)
        .filter_map(|id| world.state.view.object(id))
        .map(|o| o.anchor)
        .collect();
    let mut aged = BTreeMap::new();
    for id in visitors {
        let age = ages.get(&id).copied().unwrap_or(0).saturating_add(1);
        aged.insert(id, age);
        if world.state.rng.below(1000) < LITTER_CHANCE
            && let Some(tile) = world.state.view.creature(id).map(|c| c.tile)
        {
            drop_litter(world, tile, &cans);
        }
    }
    aged
}

/// What a drop on a tile does with what lies there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ground {
    /// Nothing there.
    Bare,
    /// A plant (not a tree stage with an offspring type) or Packed Earth: taken out first.
    Replace(ObjectId),
    /// A tree stage with an offspring type, Garbage, a path or any other structure.
    Refuse,
}

pub(super) fn ground(world: &World<'_>, tile: Tile) -> Ground {
    let view = &world.state.view;
    let Some(id) = view.object_at(tile) else { return Ground::Bare };
    let Some(object) = view.object(id) else { return Ground::Bare };
    if object.object_type == ObjectType::PACKED_EARTH {
        return Ground::Replace(id);
    }
    let Some(record) = world.record(object.object_type) else { return Ground::Refuse };
    if !record.category.is_plant() {
        return Ground::Refuse;
    }
    let seeds = record.body.natural().is_some_and(|n| n.offspring != 0);
    if record.category == Category::Tree && seeds { Ground::Refuse } else { Ground::Replace(id) }
}

/// A litter attempt on `tile` (only what lies there matters, not the terrain): one draw
/// against the trash cans' protection, made whenever the tile allows a drop.
pub(super) fn drop_litter(world: &mut World<'_>, tile: Tile, cans: &[Tile]) {
    let ground = ground(world, tile);
    if ground == Ground::Refuse {
        return;
    }
    if world.state.rng.below(1000) < protection(tile, cans) {
        return;
    }
    if let Ground::Replace(old) = ground {
        // Simply taken out: no death, no dead plant, nothing tallied.
        world.remove_object(old, Removal::Sim);
    }
    world.spawn_fixed(ObjectType::GARBAGE, tile, OnAdded::Apply);
}

/// The trash cans' protection *P* (0–1000) at `tile`: a can closer than 8 tiles (*d*² < 64)
/// gives 1000; one closer than 32 (*d*² < 1024) adds ⌊64 000 / *d*²⌋; the sum stops once it
/// reaches 1000 and is capped there.
pub fn protection(tile: Tile, cans: &[Tile]) -> u32 {
    let mut p = 0u32;
    for can in cans {
        if p >= FULL {
            break;
        }
        let (dx, dy) = (can.x() - tile.x(), can.y() - tile.y());
        let d2 = u32::try_from(dx * dx + dy * dy).unwrap_or(u32::MAX);
        if d2 < 64 {
            p = FULL;
        } else if d2 < 1024 {
            p += 64_000 / d2;
        }
    }
    p.min(FULL)
}

/// Garbage's weekly regain (pass A): each Garbage object gains its vigor (2) in health, up to
/// its max health (15).
pub fn regain(world: &mut World<'_>) {
    let Some(common) = world.record(ObjectType::GARBAGE).map(|r| r.common) else { return };
    let ids: Vec<ObjectId> = world.state.view.live_of_type(ObjectType::GARBAGE).collect();
    for id in ids {
        if let Some(i) = world.state.individuals.get_mut(&id) {
            i.health = i.health.saturating_add(common.vigor).min(common.max_health);
        }
    }
}

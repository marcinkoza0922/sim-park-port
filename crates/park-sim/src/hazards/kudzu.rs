//! Kudzu's start (`hazards.md` §4, `plants.md` §8). Its spread is the plants subsystem's.
//!
//! A species is scanned for as for the fire start: a shrub or grass/flower type with a live
//! individual that is not Dirt Path, Kudzu or Charred Ground (water plants and the hidden
//! `UberGarbage` qualify). One of its live individuals is converted if its tile is land:
//! removed, and a new Kudzo (ground) for a grass or flower, Kudzu (shrub) for a shrub, at
//! full health and age 0.
//! The disaster counts as started (sound, email note) even when the individual stood on water
//! and nothing was converted; with no qualifying species nothing happens.

use park_formats::object_table::{Category, SpecialKind};

use crate::command::Removal;
use crate::object::ObjectType;
use crate::session::DisasterKind;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::Level;

use super::{category, random_live, scan_species, started};

fn candidate(world: &World<'_>, t: ObjectType) -> bool {
    let Some(record) = world.record(t) else { return false };
    matches!(record.category, Category::Shrub | Category::GrassOrFlower)
        && t != ObjectType::PATH
        && t != ObjectType::CHARRED_GROUND
        && record.special_kind() != SpecialKind::Kudzu
        && world.state.view.has_live(t)
}

/// The kudzu disaster. Returns whether it started (a species qualified).
pub fn start(world: &mut World<'_>) -> bool {
    let Some(species) = scan_species(world, candidate) else { return false };
    let Some(id) = random_live(world, species) else { return false };
    let Some(tile) = world.state.view.object(id).map(|o| o.anchor) else { return false };
    if world.state.view.level(tile) == Level::Land {
        let kudzu = if category(world, species) == Some(Category::Shrub) {
            ObjectType::KUDZU_SHRUB
        } else {
            ObjectType::KUDZU_GROUND
        };
        world.remove_object(id, Removal::Sim);
        world.spawn_fixed(kudzu, tile, OnAdded::Apply);
    }
    started(world, DisasterKind::Kudzu);
    true
}

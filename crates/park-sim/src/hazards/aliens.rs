//! The alien invasion (`hazards.md` §5): one of the 26 pictures of `COMPUTER.SPD` sprite group
//! 14000 laid in Alien Tiles over the whole map from tile (0, 0).
//!
//! Every opaque pixel's tile, in row order and left to right, loses its fixed object (a whole
//! structure, a fire or the Garbage Dump included) and gets an Alien Tile, on water too; on
//! land the creatures on it are removed. Nothing happens while any Alien Tile exists (the
//! picture draw has still been made). Alien Tiles do nothing afterwards; the bulldozer, SDI
//! and fire remove them.

use crate::command::Removal;
use crate::object::ObjectType;
use crate::session::DisasterKind;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::Level;

use super::started;

/// Pictures the Disasters menu and the roll choose from: entries 0 … 9.
pub const MENU_PICTURES: u32 = 10;
/// HIALIENS: entries 10 … 25.
pub const CHEAT_FIRST: u32 = 10;
pub const CHEAT_PICTURES: u32 = 16;

/// The menu's and the roll's picture: `rand(10)`.
pub fn menu_picture(world: &mut World<'_>) -> usize {
    world.state.rng.index(usize::try_from(MENU_PICTURES).unwrap_or(1))
}

/// HIALIENS's picture: 10 + `rand(16)`.
pub fn cheat_picture(world: &mut World<'_>) -> usize {
    usize::try_from(CHEAT_FIRST + world.state.rng.below(CHEAT_PICTURES)).unwrap_or(0)
}

/// Whether any Alien Tile is in the park.
pub fn present(world: &World<'_>) -> bool {
    world.state.view.of_type(ObjectType::ALIEN_TILE).next().is_some()
}

/// Lays `picture` unless an Alien Tile exists. Returns whether it was laid (a missing or
/// empty picture lays nothing and starts nothing).
pub fn start(world: &mut World<'_>, picture: usize) -> bool {
    if present(world) {
        return false;
    }
    let Some(tiles) = world.tables.alien_pictures.get(picture).map(|p| p.tiles.clone()) else {
        return false;
    };
    if tiles.is_empty() {
        return false;
    }
    for tile in tiles {
        if let Some(id) = world.state.view.object_at(tile) {
            world.remove_object(id, Removal::Disaster);
        }
        world.spawn_fixed(ObjectType::ALIEN_TILE, tile, OnAdded::Skip);
        if world.state.view.level(tile) == Level::Land {
            for creature in world.state.view.creatures_on(tile).to_vec() {
                world.remove_creature(creature, Removal::Disaster);
            }
        }
    }
    started(world, DisasterKind::Aliens);
    true
}

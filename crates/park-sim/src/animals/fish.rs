//! Jumping fish spawning (`animals.md` §17): in the second park-wide update, before the
//! census, 1–3 attempts at random pixels of the park view; a deep-water tile gets Fish A or
//! Fish B.

use park_formats::object_table::SpecialKind;

use crate::object::ObjectType;
use crate::session::ViewRect;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::{Level, Tile};

/// R2's pixel-to-tile rule (`park-rendering.md` §2): each quotient in 16.16 fixed point,
/// truncated, then summed (or subtracted), plus ½, floored; offset by the view origin.
pub fn pixel_to_tile(origin: (i32, i32), px: u32, py: u32) -> Option<Tile> {
    let a = i64::from(py) * 65_536 / 42;
    let b = i64::from(px) * 65_536 / 80;
    let x = (a + b + 32_768).div_euclid(65_536);
    let y = (a - b + 32_768).div_euclid(65_536);
    let x = i32::try_from(x).ok()?.checked_add(origin.0)?;
    let y = i32::try_from(y).ok()?.checked_add(origin.1)?;
    Tile::new(x, y)
}

/// The jumping fish types, in table order (Fish B 206, Fish A 207 in the data).
fn fish_types(world: &World<'_>) -> Vec<ObjectType> {
    world
        .tables
        .types()
        .filter(|&t| world.record(t).is_some_and(|r| r.special_kind() == SpecialKind::JumpingFish))
        .collect()
}

/// This week's attempts. With no view rectangle (no shell has sent one) nothing is drawn.
pub fn spawn(world: &mut World<'_>) {
    let Some(ViewRect { origin, width, height }) = world.state.session.view_rect else {
        return;
    };
    let fish = fish_types(world);
    if fish.is_empty() {
        return;
    }
    let attempts = world.state.rng.below(3) + 1;
    for _ in 0..attempts {
        let px = world.state.rng.below(width);
        let py = world.state.rng.below(height);
        let Some(tile) = pixel_to_tile(origin, px, py) else { continue };
        if world.state.view.level(tile) != Level::Deep {
            continue;
        }
        let pick = world.state.rng.index(fish.len());
        if let Some(&t) = fish.get(pick) {
            world.spawn_creature(t, tile, OnAdded::Apply);
        }
    }
}

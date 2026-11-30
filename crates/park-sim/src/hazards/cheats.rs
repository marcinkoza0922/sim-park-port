//! The hazard cheat words (`hazards.md` §6): HIALIENS, CATSNDOGS, SDI and PAVEME. Each emits
//! `Event::Cheat` (the shell plays 4003 for CATSNDOGS), costs nothing and isn't recorded.

use crate::command::{Event, Removal};
use crate::object::ObjectType;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tile::{MAP_SIZE, Tile};

use super::aliens;

/// CATSNDOGS: tries…
pub const RAIN_TRIES: u32 = 2500;
/// …of a type `rand(171) + 1` (trees through reptiles; the Snapping Turtle, 172, never falls).
pub const RAIN_TYPES: u32 = 171;

/// A hazard cheat word (upper case). Returns whether it was one.
pub fn cheat(world: &mut World<'_>, word: &str) -> bool {
    match word {
        "HIALIENS" => {
            world.emit(Event::Cheat(word.to_owned()));
            let picture = aliens::cheat_picture(world);
            aliens::start(world, picture);
        }
        "CATSNDOGS" => {
            world.emit(Event::Cheat(word.to_owned()));
            rain(world);
        }
        "SDI" => {
            world.emit(Event::Cheat(word.to_owned()));
            let tiles: Vec<_> = world.state.view.of_type(ObjectType::ALIEN_TILE).collect();
            for id in tiles {
                world.remove_object(id, Removal::Sim);
            }
        }
        "PAVEME" => {
            world.emit(Event::Cheat(word.to_owned()));
            pave(world);
        }
        _ => return false,
    }
    true
}

/// CATSNDOGS: 2,500 tries of a random type 1–171 on a random tile (type, then column, then
/// row). It lands if its terrain mask includes the tile's level, the tile isn't occupied
/// land and, for a plant, has no fixed object. A new individual, free; an animal makes its
/// direction draw at once.
fn rain(world: &mut World<'_>) {
    let side = u32::try_from(MAP_SIZE).unwrap_or(128);
    for _ in 0..RAIN_TRIES {
        let n = world.state.rng.below(RAIN_TYPES) + 1;
        let x = world.state.rng.below(side);
        let y = world.state.rng.below(side);
        let t = ObjectType(u16::try_from(n).unwrap_or(0));
        let Some(record) = world.record(t) else { continue };
        let Some(tile) = Tile::new(i32::try_from(x).unwrap_or(0), i32::try_from(y).unwrap_or(0))
        else {
            continue;
        };
        if !world.terrain_allows(tile, t) || world.is_occupied(tile) {
            continue;
        }
        if record.category.is_plant() {
            if world.state.view.object_at(tile).is_none() {
                world.spawn_fixed(t, tile, OnAdded::Apply);
            }
        } else if record.category.is_animal() {
            world.spawn_creature(t, tile, OnAdded::Apply);
        }
    }
}

/// PAVEME: every plant (live or dead; Kudzu, Charred Ground and `UberGarbage` included) turns
/// into Packed Earth on its tile, on water too.
fn pave(world: &mut World<'_>) {
    let tables = world.tables;
    let plants: Vec<_> = world
        .state
        .view
        .objects()
        .filter(|(_, o)| tables.record(o.object_type).is_some_and(|r| r.category.is_plant()))
        .map(|(id, o)| (id, o.anchor))
        .collect();
    for (id, tile) in plants {
        world.remove_object(id, Removal::Sim);
        world.spawn_fixed(ObjectType::PACKED_EARTH, tile, OnAdded::Skip);
    }
}

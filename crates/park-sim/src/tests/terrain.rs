//! Terrain changes and map generation through the sim (`objects.md`, Terrain changes;
//! `park-rendering.md` §3, §11, §13).

use super::support::*;
use crate::{
    Command, Creature, Dir, Event, Level, Motion, ObjectType, PROGRESS_CENTRE, Removal, Sim, Tile,
};

#[test]
fn deepening_removes_what_cant_stand_and_keeps_deep_off_land() {
    let mut sim = park();
    let swing = placed_id(&place(&mut sim, SWINGSET, tile(11, 10)));
    let deer = placed_id(&place(&mut sim, DEER, tile(12, 10)));
    let duck = placed_id(&place(&mut sim, MALLARD, tile(12, 10)));
    // Water on one footprint tile removes the whole swingset.
    let ev = place(&mut sim, WATER, tile(10, 10));
    assert!(ev.contains(&Event::Removed {
        id: swing,
        object_type: SWINGSET,
        cause: Removal::Terrain
    }));
    assert_eq!(sim.view().object_at(tile(11, 9)), None);
    // Deepening (10, 10) turns its land neighbours shallow. Deepening (11, 10) then turns
    // (12, 10) shallow: the deer (land only) goes, the duck (any level) stays.
    place(&mut sim, WATER, tile(10, 10));
    assert_eq!(sim.view().level(tile(11, 10)), Level::Shallow);
    let ev = place(&mut sim, WATER, tile(11, 10));
    assert!(ev.contains(&Event::TerrainChanged {
        tile: tile(12, 10),
        level: Level::Shallow,
        cause: Removal::Terrain
    }));
    assert!(ev.contains(&Event::Removed { id: deer, object_type: DEER, cause: Removal::Terrain }));
    assert!(sim.view().creature(duck).is_some());
    no_deep_next_to_land(&sim);
}

#[test]
fn water_removes_visitors_as_land_only_creatures() {
    let mut sim = park();
    let visitor = |sim: &mut Sim, t| {
        sim.view_mut().insert_creature(Creature {
            object_type: ObjectType::VISITOR,
            tile: t,
            progress: PROGRESS_CENTRE,
            motion: Motion::Walking(Dir::Ne),
            colours: None,
        })
    };
    let wet = visitor(&mut sim, tile(30, 30));
    let dry = visitor(&mut sim, tile(31, 30));
    let ev = place(&mut sim, WATER, tile(30, 30));
    assert!(ev.contains(&Event::Removed {
        id: wet,
        object_type: ObjectType::VISITOR,
        cause: Removal::Terrain
    }));
    assert!(sim.view().creature(dry).is_some());
}

fn no_deep_next_to_land(sim: &Sim) {
    for a in Tile::all() {
        for d in Dir::ALL {
            let Some(b) = a.neighbour(d) else { continue };
            assert_ne!(
                (sim.view().level(a), sim.view().level(b)),
                (Level::Deep, Level::Land),
                "{a:?} {d:?}"
            );
        }
    }
}

#[test]
fn filling_in_turns_deep_neighbours_shallow_and_updates_masks() {
    let mut sim = park();
    // A 3 × 1 strip: shallow, deep, shallow, with land around.
    for t in [tile(20, 20), tile(21, 20), tile(22, 20)] {
        place(&mut sim, WATER, t);
    }
    // Digging the middle deep turns the strip's land neighbours shallow.
    place(&mut sim, WATER, tile(21, 20));
    assert_eq!(sim.view().level(tile(21, 19)), Level::Shallow);
    let deep = sim.view().terrain(tile(21, 20));
    assert_eq!((deep.level, deep.edges), (Level::Deep, 0x0F), "surrounded by shallow");
    let shallow = sim.view().terrain(tile(20, 20));
    assert_eq!(shallow.edges, Dir::Ne.bit() | Dir::Sw.bit() | Dir::Nw.bit());
    // Bulldozing the shallow tile west of the deep one makes it land: the deep tile next to
    // it becomes shallow, and the masks follow.
    sim.apply(Command::Bulldoze { tile: tile(20, 20), target: None });
    assert_eq!(sim.view().level(tile(20, 20)), Level::Land);
    assert_eq!(sim.view().level(tile(21, 20)), Level::Shallow);
    assert_eq!(sim.view().terrain(tile(20, 20)).edges, 0);
    assert_eq!(sim.view().terrain(tile(21, 20)).edges & Dir::Nw.bit(), Dir::Nw.bit());
    assert!(sim.view().terrain(tile(20, 20)).moist);
    no_deep_next_to_land(&sim);
}

#[test]
fn masks_wrap_between_rows_but_the_knock_on_does_not() {
    let mut sim = park();
    // Digging (0, 5) deep: its real neighbours turn shallow, but its storage-order NW
    // neighbour, the last tile of the row above, stays land.
    place(&mut sim, WATER, tile(0, 5));
    place(&mut sim, WATER, tile(0, 5));
    assert_eq!(sim.view().level(tile(0, 5)), Level::Deep);
    for t in [tile(1, 5), tile(0, 4), tile(0, 6)] {
        assert_eq!(sim.view().level(t), Level::Shallow, "{t:?}");
    }
    assert_eq!(sim.view().level(tile(127, 4)), Level::Land, "no knock-on across the wrap");
    let deep = sim.view().terrain(tile(0, 5));
    assert_eq!(deep.edges, 0x0F, "the NW side judged against (127, 4)");
    // Digging (127, 4) deep: its SE side looks at (0, 5), and (0, 5)'s NW bit is cleared.
    place(&mut sim, WATER, tile(127, 4));
    let shallow = sim.view().terrain(tile(127, 4));
    assert_eq!(shallow.edges & Dir::Se.bit(), 0, "shallow next to deep");
    place(&mut sim, WATER, tile(127, 4));
    let wrapped = sim.view().terrain(tile(127, 4));
    assert_eq!((wrapped.level, wrapped.edges & Dir::Se.bit()), (Level::Deep, 0));
    assert_eq!(sim.view().terrain(tile(0, 5)).edges, 0x0F & !Dir::Nw.bit());
    // The y edges don't wrap, and the map's first and last tiles have no storage neighbour.
    place(&mut sim, WATER, tile(0, 0));
    let first = sim.view().terrain(tile(0, 0)).edges;
    assert_eq!(first, Dir::Se.bit() | Dir::Sw.bit(), "no NW or NE side");
    place(&mut sim, WATER, tile(127, 127));
    let corner = sim.view().terrain(tile(127, 127));
    assert_eq!(corner.edges, Dir::Ne.bit() | Dir::Nw.bit());
}

#[test]
fn bridges_survive_terrain_changes() {
    let mut sim = park();
    let path = placed_id(&place(&mut sim, PATH, tile(5, 5)));
    place(&mut sim, WATER, tile(5, 5));
    place(&mut sim, WATER, tile(5, 5));
    assert_eq!(sim.view().level(tile(5, 5)), Level::Deep);
    assert!(sim.view().object(path).is_some(), "paths stand on every level");
}

#[test]
fn new_map_regenerates_and_new_park_keeps_the_terrain() {
    let mut sim = Sim::new(tables(), 2024);
    assert_eq!(sim.apply(Command::NewMap), [Event::MapGenerated]);
    assert!(!sim.park_open());
    let levels: Vec<Level> = Tile::all().map(|t| sim.view().level(t)).collect();
    assert!(levels.contains(&Level::Land));
    let before = sim.rng_state();
    sim.apply(Command::NewPark {
        name: "P".into(),
        difficulty: crate::Difficulty::Medium,
        climate: crate::Climate::Maritime,
    });
    assert_ne!(sim.rng_state(), before, "the start origin draws");
    assert!(Tile::all().map(|t| sim.view().level(t)).eq(levels.iter().copied()));
    let (ox, oy) = sim.view().start_origin;
    assert!((0..104).contains(&ox) && (12..116).contains(&oy), "{ox}, {oy}");
    assert_eq!(sim.view().money, crate::Money(10_000));
    // Same seed, same map; a second NewMap gives another.
    let mut again = Sim::new(tables(), 2024);
    again.apply(Command::NewMap);
    assert!(Tile::all().all(|t| again.view().level(t) == levels[t.index()]));
    again.apply(Command::NewMap);
    assert!(Tile::all().any(|t| again.view().level(t) != levels[t.index()]));
}

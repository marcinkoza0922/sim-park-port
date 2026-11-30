//! People Stuff, paths and the bulldozer (`objects.md`, People Stuff, Paths and bridges,
//! Removing objects).

use super::support::*;
use crate::{
    Command, Creature, Dir, Event, Level, Money, Motion, ObjectType, PROGRESS_CENTRE, PlacedObject,
    Refusal, Removal,
};

fn joins(sim: &crate::Sim, x: i32, y: i32) -> u8 {
    let id = sim.view().object_at(tile(x, y)).unwrap();
    sim.view().object(id).unwrap().joins
}

#[test]
fn footprint_extends_from_the_cursor_toward_minus_x_and_minus_y() {
    let mut sim = park();
    let ev = place(&mut sim, SWINGSET, tile(10, 10));
    let id = placed_id(&ev);
    let o = sim.view().object(id).unwrap();
    assert_eq!((o.anchor, o.footprint), (tile(9, 10), 2));
    for t in [tile(9, 9), tile(10, 9), tile(9, 10), tile(10, 10)] {
        assert_eq!(sim.view().object_at(t), Some(id));
        assert!(sim.is_occupied(t));
    }
    assert_eq!(sim.view().money, Money(15_000 - 100));
    assert_eq!(sim.view().budget.people_stuff, Money(100));
    // Swingset entrance (0, 1) from the anchor: just outside the footprint.
    assert_eq!(sim.entrance(id), Some(tile(9, 11)));
    // Overlap or leaving the map: refused silently.
    let ev = place(&mut sim, SWINGSET, tile(11, 10));
    assert_eq!(ev, [Event::Refused { object_type: Some(SWINGSET), reason: Refusal::Occupied }]);
    let ev = place(&mut sim, SWINGSET, tile(0, 5));
    assert_eq!(ev, [Event::Refused { object_type: Some(SWINGSET), reason: Refusal::Occupied }]);
    set_levels(&mut sim, &[(tile(20, 19), Level::Shallow)]);
    let ev = place(&mut sim, SWINGSET, tile(20, 20));
    assert_eq!(ev, [Event::Refused { object_type: Some(SWINGSET), reason: Refusal::Terrain }]);
}

#[test]
fn people_stuff_without_money_does_nothing() {
    let mut sim = park();
    sim.view_mut().money = Money(99);
    let ev = place(&mut sim, BENCH, tile(3, 3));
    assert_eq!(ev, [Event::Refused { object_type: Some(BENCH), reason: Refusal::CantAfford }]);
    assert_eq!(sim.view().object_at(tile(3, 3)), None);
}

#[test]
fn structures_clear_creatures_from_their_land_tiles() {
    let mut sim = park();
    let deer = placed_id(&place(&mut sim, DEER, tile(9, 9)));
    let visitor = sim.view_mut().insert_creature(Creature {
        object_type: ObjectType::VISITOR,
        tile: tile(10, 10),
        progress: PROGRESS_CENTRE,
        motion: Motion::Walking(Dir::Nw),
        colours: None,
    });
    let ev = place(&mut sim, SWINGSET, tile(10, 10));
    assert!(ev.contains(&Event::Removed { id: deer, object_type: DEER, cause: Removal::Terrain }));
    assert!(ev.contains(&Event::Removed {
        id: visitor,
        object_type: ObjectType::VISITOR,
        cause: Removal::Terrain
    }));
}

#[test]
fn ground_coverings_develop_land_without_occupying_or_clearing_it() {
    // Garbage has no card (litter places it); give it one to place it here.
    let mut tables = tables();
    tables.art.insert(GARBAGE, crate::Art { card: true, ..crate::Art::default() });
    let mut sim = park_with(tables);
    for (x, covering) in [(30, PATH), (32, PACKED_EARTH), (34, GARBAGE)] {
        let t = tile(x, 30);
        let deer = placed_id(&place(&mut sim, DEER, t));
        let visitor = sim.view_mut().insert_creature(Creature {
            object_type: ObjectType::VISITOR,
            tile: t,
            progress: PROGRESS_CENTRE,
            motion: Motion::Walking(Dir::Se),
            colours: None,
        });
        let ev = place(&mut sim, covering, t);
        let id = placed_id(&ev);
        assert!(!ev.iter().any(|e| matches!(e, Event::Removed { .. })), "{covering:?}: {ev:?}");
        assert!(sim.view().creature(deer).is_some() && sim.view().creature(visitor).is_some());
        assert!(sim.is_developed(t), "{covering:?}");
        assert!(!sim.is_occupied(t), "{covering:?}");
        // Animals may still be placed there; plants may not (a fixed object is there).
        placed_id(&place(&mut sim, DEER, t));
        let ev = place(&mut sim, BLUEBELL, t);
        assert_eq!(ev, [Event::Refused { object_type: Some(BLUEBELL), reason: Refusal::Occupied }]);
        assert_eq!(sim.view().object_at(t), Some(id));
    }
    // Any other structure, even a 1 × 1 one, occupies its tile.
    let t = tile(36, 30);
    placed_id(&place(&mut sim, BENCH, t));
    assert!(sim.is_occupied(t) && sim.is_developed(t));
    let ev = place(&mut sim, DEER, t);
    assert_eq!(ev, [Event::Refused { object_type: Some(DEER), reason: Refusal::Terrain }]);
}

#[test]
fn paths_join_on_both_sides_and_to_entrances() {
    let mut sim = park();
    placed_id(&place(&mut sim, PATH, tile(5, 5)));
    assert_eq!(joins(&sim, 5, 5), 0);
    placed_id(&place(&mut sim, PATH, tile(6, 5)));
    assert_eq!(joins(&sim, 5, 5), Dir::Se.bit());
    assert_eq!(joins(&sim, 6, 5), Dir::Nw.bit());
    placed_id(&place(&mut sim, PATH, tile(5, 4)));
    assert_eq!(joins(&sim, 5, 5), Dir::Se.bit() | Dir::Ne.bit());
    // A bench at (7, 6) has its entrance at (8, 6); a path there joins it, and a path next
    // to the bench elsewhere doesn't.
    placed_id(&place(&mut sim, PATH, tile(8, 6)));
    placed_id(&place(&mut sim, PATH, tile(7, 7)));
    assert_eq!(joins(&sim, 8, 6), 0);
    let bench = placed_id(&place(&mut sim, BENCH, tile(7, 6)));
    assert_eq!(sim.entrance(bench), Some(tile(8, 6)));
    assert_eq!(joins(&sim, 8, 6), Dir::Nw.bit());
    assert_eq!(joins(&sim, 7, 7), 0);
    // Removing things unjoins the neighbours.
    sim.apply(Command::Bulldoze { tile: tile(7, 6), target: None });
    assert_eq!(joins(&sim, 8, 6), 0);
    sim.apply(Command::Bulldoze { tile: tile(6, 5), target: None });
    assert_eq!(joins(&sim, 5, 5), Dir::Ne.bit());
}

#[test]
fn entry_tile_from_the_animation_definition_wins() {
    let mut b = TableBuilder::default();
    b.structure(187, 0, "Bench", LAND, 100, 0, 1, (1, 0), true);
    b.structure(173, 1, "Dirt Path", 7, 50, 0, 0, (0, 0), true);
    b.anim(187, "Building\nBaseID 5187\nEntryTile 0,1\n");
    let mut sim = park_with(b.build());
    let bench = placed_id(&place(&mut sim, BENCH, tile(7, 6)));
    assert_eq!(sim.entrance(bench), Some(tile(7, 7)));
}

#[test]
fn paths_go_on_water_as_bridges() {
    let mut sim = park();
    set_levels(&mut sim, &[(tile(12, 12), Level::Deep), (tile(13, 12), Level::Shallow)]);
    placed_id(&place(&mut sim, PATH, tile(12, 12)));
    placed_id(&place(&mut sim, PATH, tile(13, 12)));
    assert_eq!(joins(&sim, 12, 12), Dir::Se.bit());
    assert!(!sim.is_developed(tile(12, 12)), "water is never developed land");
}

#[test]
fn bulldozer_removes_target_else_tile_object_else_dries() {
    let mut sim = park();
    let swing = placed_id(&place(&mut sim, SWINGSET, tile(10, 10)));
    let elm = placed_id(&place(&mut sim, ELM, tile(20, 20)));
    // The picked target wins over the tile.
    let ev = sim.apply(Command::Bulldoze { tile: tile(20, 20), target: Some(swing) });
    assert_eq!(
        ev,
        [Event::Removed { id: swing, object_type: SWINGSET, cause: Removal::Bulldozer }]
    );
    assert!(!sim.is_occupied(tile(9, 9)));
    // A stale or creature target falls back to the tile's object.
    let ev = sim.apply(Command::Bulldoze { tile: tile(20, 20), target: Some(swing) });
    assert_eq!(
        ev,
        [Event::Removed { id: elm, object_type: ELM_SAPLING, cause: Removal::Bulldozer }]
    );
    assert_eq!(sim.view().budget.plants, Money(50), "no refund");
    // The tile fallback takes the fixed object whatever its layer: a plant hidden behind its
    // marker (no pixel pick) is still bulldozed by clicking its tile (R12).
    let hidden = placed_id(&place(&mut sim, BLUEBELL, tile(21, 20)));
    sim.apply(Command::SetLayers(crate::Layers::NONE));
    let ev = sim.apply(Command::Bulldoze { tile: tile(21, 20), target: None });
    assert_eq!(
        ev,
        [Event::Removed { id: hidden, object_type: BLUEBELL, cause: Removal::Bulldozer }]
    );
    sim.apply(Command::SetLayers(crate::Layers::ALL));
    // Empty land: nothing. Water: dried one level.
    let ev = sim.apply(Command::Bulldoze { tile: tile(20, 20), target: None });
    assert_eq!(ev, Vec::<Event>::new());
    set_levels(&mut sim, &[(tile(40, 40), Level::Deep)]);
    sim.apply(Command::Bulldoze { tile: tile(40, 40), target: None });
    assert_eq!(sim.view().level(tile(40, 40)), Level::Shallow);
    sim.apply(Command::Bulldoze { tile: tile(40, 40), target: None });
    assert_eq!(sim.view().level(tile(40, 40)), Level::Land);
    assert!(sim.view().terrain(tile(40, 40)).moist, "filled water stays moist");
}

#[test]
fn fire_and_the_garbage_dump_resist_the_bulldozer() {
    let mut sim = park();
    for (t, side) in [(FIRE, 1), (DUMP, 5)] {
        let object = PlacedObject {
            object_type: t,
            anchor: tile(50, 50),
            footprint: side,
            dead: false,
            joins: 0,
            in_use: None,
        };
        let id = sim.view_mut().insert_object(object).unwrap();
        let ev = sim.apply(Command::Bulldoze { tile: tile(50, 50), target: None });
        assert_eq!(ev, [Event::Refused { object_type: Some(t), reason: Refusal::NotRemovable }]);
        assert!(sim.view().object(id).is_some());
        sim.view_mut().remove_object(id);
    }
}

#[test]
fn water_tool_deepens_and_charges() {
    let mut sim = park();
    let ev = place(&mut sim, WATER, tile(60, 60));
    assert!(ev.contains(&Event::TerrainChanged {
        tile: tile(60, 60),
        level: Level::Shallow,
        cause: Removal::Terrain
    }));
    assert_eq!(sim.view().budget.people_stuff, Money(100));
    place(&mut sim, WATER, tile(60, 60));
    assert_eq!(sim.view().level(tile(60, 60)), Level::Deep);
    // The land around new deep water turned shallow.
    for d in Dir::ALL {
        assert_eq!(sim.view().level(tile(60, 60).neighbour(d).unwrap()), Level::Shallow);
    }
    assert_eq!(sim.view().level(tile(61, 61)), Level::Land, "diagonals untouched");
    let ev = place(&mut sim, WATER, tile(60, 60));
    assert_eq!(ev, [Event::Refused { object_type: Some(WATER), reason: Refusal::Terrain }]);
    assert_eq!(sim.view().budget.people_stuff, Money(200), "deep water: no charge");
}

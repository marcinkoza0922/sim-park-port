//! The movement step and path following (`visitors.md` §3–§4).

use super::*;
use crate::tests::support::{GARBAGE, PATH, set_levels};
use crate::visitors::walk::{self, Step, Walker, allowed, sides};
use crate::{Level, TurnState, UsePhase};

fn walker(sim: &Sim) -> Walker {
    Walker::new(&sim.tables)
}

fn creature(sim: &Sim, id: ObjectId) -> Creature {
    sim.view().creature(id).unwrap().clone()
}

/// One movement step of `id`.
fn step(sim: &mut Sim, id: ObjectId) {
    let w = walker(sim);
    with_world(sim, |world| walk::step(world, w, id));
}

/// Sets off from the centre (the step must be allowed).
fn set_off(sim: &mut Sim, id: ObjectId, dir: Dir) {
    let w = walker(sim);
    let c = creature(sim, id);
    with_world(sim, |world| walk::try_step(world, w, id, c, dir));
}

fn pos(sim: &Sim, id: ObjectId) -> (i32, i32, u8) {
    let c = creature(sim, id);
    (c.tile.x(), c.tile.y(), c.progress)
}

#[test]
fn the_visitor_definition_gives_speed_3_and_one_tick_turns() {
    let sim = park();
    let w = walker(&sim);
    assert_eq!((w.speed, w.turn_ticks), (3, 1));
    // Without a definition: the shipped speed.
    let bare = Walker::new(&crate::tests::support::tables());
    assert_eq!(bare.speed, walk::DEFAULT_SPEED);
}

#[test]
fn a_tile_takes_eight_ticks_in_every_direction() {
    for (dir, first, last) in [
        // +x and +y change tile when they set off and walk in to the centre.
        (Dir::Se, (11, 10, 3), (11, 10, 24)),
        (Dir::Sw, (10, 11, 45), (10, 11, 24)),
        // −y and −x stay on their tile until 48 or 0, then are at the new tile's centre.
        (Dir::Ne, (10, 10, 27), (10, 9, 24)),
        (Dir::Nw, (10, 10, 21), (9, 10, 24)),
    ] {
        let mut sim = park();
        let id = visitor(&mut sim, tile(10, 10), dir);
        set_off(&mut sim, id, dir);
        assert_eq!(pos(&sim, id), first, "{dir:?} sets off");
        let rng = sim.state.rng;
        for _ in 0..6 {
            step(&mut sim, id);
            assert_ne!(pos(&sim, id).2, PROGRESS_CENTRE, "{dir:?}: not at a centre yet");
        }
        step(&mut sim, id);
        assert_eq!(pos(&sim, id), last, "{dir:?}: the 8th tick reaches the centre");
        assert_eq!(sim.state.rng, rng, "{dir:?}: no draws between centres");
        assert_eq!(creature(&sim, id).motion, Motion::Walking(dir));
    }
}

#[test]
fn a_turn_shows_for_one_tick_then_the_new_direction_without_moving() {
    let mut sim = park();
    let id = visitor(&mut sim, tile(10, 10), Dir::Ne);
    let mut c = creature(&sim, id);
    c.motion = Motion::Turning { state: TurnState::new(1).unwrap(), tick: 0 };
    sim.view_mut().update_creature(id, c);
    let rng = sim.state.rng;
    step(&mut sim, id);
    assert_eq!(creature(&sim, id).motion, Motion::Walking(Dir::Se));
    assert_eq!(pos(&sim, id), (10, 10, 24));
    assert_eq!(sim.state.rng, rng, "the turn's end draws nothing");
    // The tick after decides (and draws).
    step(&mut sim, id);
    assert_ne!(sim.state.rng, rng);
}

#[test]
fn sides_are_the_two_perpendicular_directions() {
    assert_eq!(sides(Dir::Ne), [Dir::Nw, Dir::Se]);
    assert_eq!(sides(Dir::Sw), [Dir::Nw, Dir::Se]);
    assert_eq!(sides(Dir::Se), [Dir::Ne, Dir::Sw]);
    assert_eq!(sides(Dir::Nw), [Dir::Ne, Dir::Sw]);
}

#[test]
fn what_a_visitor_may_step_onto() {
    let mut sim = park();
    set_levels(&mut sim, &[(tile(5, 4), Level::Deep), (tile(6, 5), Level::Shallow)]);
    let bridge = put(&mut sim, PATH, tile(6, 5));
    let from = tile(5, 5);
    with_world(&mut sim, |w| {
        assert_eq!(allowed(w, from, Dir::Ne), None, "deep water");
        assert_eq!(allowed(w, from, Dir::Se), Some(Step::Open), "a bridge");
        assert_eq!(allowed(w, from, Dir::Sw), Some(Step::Open), "free land");
        assert_eq!(allowed(w, tile(0, 3), Dir::Nw), None, "the map edge");
    });
    assert!(sim.view().object(bridge).is_some());
    // Garbage and Packed Earth are walked on; a bench is occupied land.
    put(&mut sim, GARBAGE, tile(4, 5));
    put(&mut sim, crate::tests::support::PACKED_EARTH, tile(5, 6));
    with_world(&mut sim, |w| {
        assert_eq!(allowed(w, from, Dir::Nw), Some(Step::Open));
        assert_eq!(allowed(w, from, Dir::Sw), Some(Step::Open));
    });
    // A swingset (anchor (20, 20), entrance (20, 21)): only from the entrance, only free.
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    with_world(&mut sim, |w| {
        assert_eq!(allowed(w, tile(20, 21), Dir::Ne), Some(Step::Into(swing)));
        assert_eq!(allowed(w, tile(21, 21), Dir::Ne), None, "beside the entrance");
        assert_eq!(allowed(w, tile(19, 20), Dir::Se), None, "from the side");
    });
    sim.view_mut().edit_object(swing, |s| {
        s.in_use = Some(crate::InUse { colours: ColourSet(1), phase: UsePhase::Using, frame: 0 });
    });
    with_world(&mut sim, |w| assert_eq!(allowed(w, tile(20, 21), Dir::Ne), None, "busy"));
    // A structure without an entrance is never entered.
    put(&mut sim, BENCH, tile(30, 30));
    let gazebo = put(&mut sim, GAZEBO, tile(40, 40));
    with_world(&mut sim, |w| {
        assert_eq!(allowed(w, tile(29, 30), Dir::Se), None);
        assert_eq!(allowed(w, tile(40, 41), Dir::Ne), None);
    });
    assert!(sim.view().object(gazebo).is_some());
}

#[test]
fn a_visitor_boxed_in_turns_on_the_spot_by_quarter_turns() {
    let mut sim = park_seeded(11);
    let around: Vec<_> =
        Dir::ALL.iter().map(|&d| (tile(50, 50).neighbour(d).unwrap(), Level::Deep)).collect();
    set_levels(&mut sim, &around);
    let id = visitor(&mut sim, tile(50, 50), Dir::Se);
    let mut heading = Dir::Se;
    let mut turns = 0;
    for _ in 0..400 {
        step(&mut sim, id);
        let c = creature(&sim, id);
        assert_eq!((c.tile, c.progress), (tile(50, 50), PROGRESS_CENTRE));
        match c.motion {
            Motion::Turning { state, tick } => {
                assert_eq!((state.from(), tick), (heading, 0), "a quarter turn from the heading");
                heading = state.to();
                turns += 1;
            }
            Motion::Walking(d) => assert_eq!(d, heading),
        }
    }
    assert_eq!(turns, 200, "turn, then a still tick, and so on");
}

/// A straight path of `len` tiles from `start` toward +x, laid over deep water if `bridge`.
fn lay_path(sim: &mut Sim, start: Tile, len: i32, bridge: bool) -> Vec<Tile> {
    let tiles: Vec<Tile> = (0..len).map(|i| start.offset(i, 0).unwrap()).collect();
    if bridge {
        let mut water = Vec::new();
        for t in &tiles {
            for dy in -1..=1 {
                water.push((t.offset(0, dy).unwrap(), Level::Deep));
            }
        }
        for t in [start.offset(-1, 0).unwrap(), start.offset(len, 0).unwrap()] {
            water.push((t, Level::Deep));
        }
        set_levels(sim, &water);
    }
    for &t in &tiles {
        put(sim, PATH, t);
    }
    tiles
}

#[test]
fn a_visitor_on_a_bridge_walks_it_end_to_end_and_never_falls_off() {
    let mut sim = park_seeded(5);
    let tiles = lay_path(&mut sim, tile(20, 40), 10, true);
    let id = visitor(&mut sim, tile(25, 40), Dir::Se);
    let mut reached = std::collections::BTreeSet::new();
    for _ in 0..4000 {
        step(&mut sim, id);
        let t = creature(&sim, id).tile;
        assert!(tiles.contains(&t), "left the bridge at {t:?}");
        reached.insert(t.x());
    }
    assert_eq!(reached.len(), 10, "both ends reached: {reached:?}");
}

#[test]
fn visitors_keep_to_a_path_on_land() {
    // Long-run share of ticks on a straight land path versus off it.
    let mut on = 0u32;
    let mut total = 0u32;
    for seed in 0..20 {
        let mut sim = park_seeded(seed);
        let tiles = lay_path(&mut sim, tile(10, 60), 100, false);
        let id = visitor(&mut sim, tile(60, 60), if seed % 2 == 0 { Dir::Se } else { Dir::Nw });
        for _ in 0..400 {
            step(&mut sim, id);
            total += 1;
            on += u32::from(tiles.contains(&creature(&sim, id).tile));
        }
    }
    let share = f64::from(on) / f64::from(total);
    assert!(share > 0.85, "on the path {share:.3} of the time");
}

#[test]
fn wanderers_turn_about_once_in_three_decisions() {
    let mut sim = park_seeded(77);
    let id = visitor(&mut sim, tile(64, 64), Dir::Se);
    let (mut decisions, mut turns) = (0u32, 0u32);
    for _ in 0..30_000 {
        let before = creature(&sim, id);
        step(&mut sim, id);
        let after = creature(&sim, id);
        if matches!(before.motion, Motion::Walking(_)) && before.progress == PROGRESS_CENTRE {
            decisions += 1;
            turns += u32::from(matches!(after.motion, Motion::Turning { .. }));
        }
        // Keep it away from the edges: back to the middle when it strays.
        if !(16..112).contains(&after.tile.x()) || !(16..112).contains(&after.tile.y()) {
            let mut c = after;
            c.tile = tile(64, 64);
            c.progress = PROGRESS_CENTRE;
            sim.view_mut().update_creature(id, c);
        }
    }
    let share = f64::from(turns) / f64::from(decisions);
    assert!((0.30..0.37).contains(&share), "turn share {share:.3} of {decisions}");
}

#[test]
fn at_a_junction_the_side_joins_are_taken() {
    // A visitor walking +x at a T (path ahead and toward −y) turns off half the time.
    let (mut straight, mut side) = (0, 0);
    for seed in 0..400 {
        let mut sim = park_seeded(seed);
        lay_path(&mut sim, tile(10, 10), 3, false);
        put(&mut sim, PATH, tile(11, 9));
        let id = visitor(&mut sim, tile(11, 10), Dir::Se);
        step(&mut sim, id);
        match creature(&sim, id).motion {
            Motion::Walking(Dir::Se) => straight += 1,
            Motion::Turning { state, .. } if state.to() == Dir::Ne => side += 1,
            _ => {}
        }
    }
    assert!(straight > 150 && side > 150, "straight {straight}, side {side}");
}

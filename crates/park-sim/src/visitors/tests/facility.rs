//! Facilities in use (`visitors.md` §5).

use super::*;
use crate::tests::support::{FIRE, PATH};
use crate::visitors::facility::{self, exit_motion};
use crate::visitors::walk::{self, Walker};
use crate::{Command, Event, InUse, Removal, UsePhase};

fn in_use(sim: &Sim, id: ObjectId) -> Option<InUse> {
    sim.view().object(id)?.in_use
}

fn set_use(sim: &mut Sim, id: ObjectId, phase: UsePhase, colours: u8) {
    let u = InUse { colours: ColourSet(colours), phase, frame: 0 };
    sim.view_mut().edit_object(id, |s| s.in_use = Some(u));
}

/// One structure tick of `object_type`.
fn tick(sim: &mut Sim, object_type: ObjectType) -> Vec<Event> {
    with_world(sim, |w| {
        facility::tick(w, object_type);
        std::mem::take(&mut w.events)
    })
}

/// Ticks `object_type` until the facility is free; the phases seen, one per tick.
fn run_visit(sim: &mut Sim, id: ObjectId, object_type: ObjectType) -> Vec<(UsePhase, u8)> {
    let mut seen = vec![];
    while let Some(u) = in_use(sim, id) {
        seen.push((u.phase, u.frame));
        tick(sim, object_type);
        assert!(seen.len() < 100_000, "never ends");
    }
    seen
}

fn count(seen: &[(UsePhase, u8)], phase: UsePhase) -> usize {
    seen.iter().filter(|(p, _)| *p == phase).count()
}

/// The test tables with the Swingset leaving after every pass (`LLinger 1`).
fn eager_swing() -> Sim {
    let mut b = builder();
    b.anim(0, "Animal\nBaseID 30000\nSpeed 3\nToward 1..8\nAway 9..16").anim(
        177,
        "Building\nBaseID 38850\nLLinger 1\nToward 1..4\nAway 5..13\nLoop 5..14\nEntryTile 0,1",
    );
    park_with(b.build())
}

#[test]
fn a_visit_plays_toward_loop_and_away_one_entry_per_tick_then_lets_the_visitor_out() {
    let mut sim = eager_swing();
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    set_use(&mut sim, swing, UsePhase::Arriving, 42);
    let seen = run_visit(&mut sim, swing, SWINGSET);
    let frames = |p| seen.iter().filter(|(q, _)| *q == p).map(|(_, f)| *f).collect::<Vec<_>>();
    assert_eq!(frames(UsePhase::Arriving), [0, 1, 2, 3]);
    assert_eq!(frames(UsePhase::Using), (0..10).collect::<Vec<_>>());
    assert_eq!(frames(UsePhase::Leaving), (0..9).collect::<Vec<_>>());
    assert_eq!(seen.len(), 4 + 10 + 9);
    // Out on the exit tile (the entrance, (0, 1) from the anchor), walking +y away from the
    // footprint, in the colours the swing kept.
    let out = visitors(&sim);
    assert_eq!(out.len(), 1);
    let (_, c) = &out[0];
    assert_eq!((c.tile, c.progress, c.motion), (tile(20, 21), 45, Motion::Walking(Dir::Sw)));
    assert_eq!(c.colours, Some(ColourSet(42)));
}

#[test]
fn the_loop_repeats_with_mean_llinger() {
    let mut sim = park_seeded(9);
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    let visits = 3000;
    let mut passes = 0;
    for _ in 0..visits {
        set_use(&mut sim, swing, UsePhase::Arriving, 1);
        let seen = run_visit(&mut sim, swing, SWINGSET);
        assert_eq!(count(&seen, UsePhase::Using) % 10, 0, "whole passes");
        passes += count(&seen, UsePhase::Using) / 10;
    }
    let mean = passes as f64 / f64::from(visits);
    assert!((2.8..3.2).contains(&mean), "mean passes {mean:.3}, LLinger 3 (the default)");
}

#[test]
fn without_a_loop_list_arriving_goes_straight_to_leaving() {
    let mut sim = park();
    let slide = put(&mut sim, SLIDE, tile(30, 30));
    set_use(&mut sim, slide, UsePhase::Arriving, 3);
    let seen = run_visit(&mut sim, slide, SLIDE);
    assert_eq!((count(&seen, UsePhase::Arriving), count(&seen, UsePhase::Leaving)), (12, 12));
    assert_eq!(seen.len(), 24);
    // Exit (1, 1): beside the footprint on the +y side.
    let (_, c) = &visitors(&sim)[0];
    assert_eq!((c.tile, c.motion), (tile(31, 31), Motion::Walking(Dir::Sw)));
}

#[test]
fn without_an_away_list_the_visitor_stays_for_good() {
    let mut b = builder();
    b.anim(177, "Building\nBaseID 38850\nToward 1..4\nLoop 5..14\nEntryTile 0,1");
    let mut sim = park_with(b.build());
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    set_use(&mut sim, swing, UsePhase::Arriving, 3);
    let rng = sim.state.rng;
    for _ in 0..2000 {
        tick(&mut sim, SWINGSET);
    }
    assert_eq!(in_use(&sim, swing).unwrap().phase, UsePhase::Using);
    assert_eq!(sim.state.rng, rng, "no leaving draw without an Away list");
}

#[test]
fn exit_rows_choose_direction_and_progress() {
    let p = 3;
    assert_eq!(exit_motion(-1, 0, 1, p), Some((Dir::Nw, 24)), "Hot Dog Stand");
    assert_eq!(exit_motion(-1, -2, 4, p), Some((Dir::Nw, 24)), "Merry-Go-Round");
    assert_eq!(exit_motion(3, -1, 3, p), Some((Dir::Se, 3)), "Tent");
    assert_eq!(exit_motion(1, 0, 1, p), Some((Dir::Se, 3)), "Bench");
    assert_eq!(exit_motion(0, 1, 2, p), Some((Dir::Sw, 45)), "Swingset");
    assert_eq!(exit_motion(1, -2, 2, p), Some((Dir::Ne, 24)), "the Slide's entrance side");
    assert_eq!(exit_motion(0, 0, 2, p), None, "the Gazebo: nobody comes out");
    assert_eq!(exit_motion(4, 4, 2, p), None, "not beside the footprint");
}

#[test]
fn reserved_waits_and_only_structures_of_the_visitors_animate() {
    let mut sim = park();
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    set_use(&mut sim, swing, UsePhase::Reserved, 5);
    for _ in 0..50 {
        tick(&mut sim, SWINGSET);
    }
    assert_eq!(in_use(&sim, swing).unwrap().phase, UsePhase::Reserved);
    assert!(facility::animates(&sim.tables, SWINGSET));
    assert!(facility::animates(&sim.tables, GAZEBO));
    assert!(!facility::animates(&sim.tables, FIRE), "fires are the hazards'");
    assert!(!facility::animates(&sim.tables, PATH));
    assert!(!facility::animates(&sim.tables, ObjectType::GARBAGE));
}

/// Walks visitor `id` (`steps` movement steps).
fn walk(sim: &mut Sim, id: ObjectId, steps: usize) {
    let w = Walker::new(&sim.tables);
    for _ in 0..steps {
        with_world(sim, |world| walk::step(world, w, id));
    }
}

fn set_off(sim: &mut Sim, id: ObjectId, dir: Dir) -> Vec<Event> {
    let w = Walker::new(&sim.tables);
    let c = sim.view().creature(id).unwrap().clone();
    with_world(sim, |world| {
        walk::try_step(world, w, id, c, dir);
        std::mem::take(&mut world.events)
    })
}

#[test]
fn entering_from_minus_y_reserves_then_goes_in_at_the_footprint() {
    let mut sim = park();
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    let id = visitor_at(&mut sim, tile(20, 21), Dir::Ne, PROGRESS_CENTRE, 33);
    set_off(&mut sim, id, Dir::Ne);
    assert_eq!(
        in_use(&sim, swing),
        Some(InUse { colours: ColourSet(33), phase: UsePhase::Reserved, frame: 0 })
    );
    // Others are kept out meanwhile.
    let other = visitor(&mut sim, tile(20, 21), Dir::Ne);
    with_world(&mut sim, |w| assert_eq!(walk::allowed(w, tile(20, 21), Dir::Ne), None));
    sim.view_mut().remove_creature(other);
    walk(&mut sim, id, 6);
    assert!(sim.view().creature(id).is_some(), "still walking to the footprint");
    walk(&mut sim, id, 1);
    assert!(sim.view().creature(id).is_none(), "inside");
    assert_eq!(in_use(&sim, swing).unwrap().phase, UsePhase::Arriving);
    assert_eq!(in_use(&sim, swing).unwrap().colours, ColourSet(33));
}

#[test]
fn entering_toward_plus_y_goes_in_at_once() {
    let mut sim = park();
    // Slide at anchor (30, 30), footprint 2, entrance (1, −2) = (31, 28).
    let slide = put(&mut sim, SLIDE, tile(30, 30));
    let id = visitor_at(&mut sim, tile(31, 28), Dir::Sw, PROGRESS_CENTRE, 8);
    let events = set_off(&mut sim, id, Dir::Sw);
    assert!(sim.view().creature(id).is_none());
    assert_eq!(
        in_use(&sim, slide).unwrap(),
        InUse { colours: ColourSet(8), phase: UsePhase::Arriving, frame: 0 }
    );
    assert!(events.contains(&Event::Removed {
        id,
        object_type: ObjectType::VISITOR,
        cause: Removal::Sim
    }));
    assert!(!events.iter().any(|e| matches!(e, Event::FacilitySound { .. })));
}

#[test]
fn the_merry_go_round_queues_its_sound() {
    let mut sim = park();
    // Anchor (40, 40), footprint 4, entrance (−1, −2) = (39, 38): entered toward +x.
    put(&mut sim, MERRY, tile(40, 40));
    let id = visitor(&mut sim, tile(39, 38), Dir::Se);
    let events = set_off(&mut sim, id, Dir::Se);
    assert!(events.contains(&Event::FacilitySound { sound: 20_085, facility: MERRY }));
}

#[test]
fn a_reserved_facility_that_vanishes_lets_the_visitor_walk_on() {
    let mut sim = park();
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    let id = visitor(&mut sim, tile(20, 21), Dir::Ne);
    set_off(&mut sim, id, Dir::Ne);
    walk(&mut sim, id, 3);
    sim.apply(Command::Bulldoze { tile: tile(20, 20), target: Some(swing) });
    walk(&mut sim, id, 4);
    let c = sim.view().creature(id).expect("walks on");
    assert_eq!((c.tile, c.progress), (tile(20, 20), PROGRESS_CENTRE));
}

#[test]
fn a_reservation_whose_visitor_vanished_stays_for_good() {
    let mut sim = park();
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    let id = visitor(&mut sim, tile(20, 21), Dir::Ne);
    set_off(&mut sim, id, Dir::Ne);
    // A bench built on the entrance tile takes the walker out.
    sim.apply(Command::Place { object_type: BENCH, tile: tile(20, 21) });
    assert!(sim.view().creature(id).is_none());
    for _ in 0..200 {
        sim.tick();
    }
    assert_eq!(in_use(&sim, swing).unwrap().phase, UsePhase::Reserved);
}

#[test]
fn stepping_onto_another_structure_loses_the_visitor() {
    let mut sim = park();
    let id = visitor(&mut sim, tile(20, 21), Dir::Ne);
    set_off(&mut sim, id, Dir::Ne);
    // A free swing appears on the tile ahead while it walks.
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    walk(&mut sim, id, 7);
    assert!(sim.view().creature(id).is_none());
    assert_eq!(in_use(&sim, swing), None, "left as it was");
}

#[test]
fn a_rented_gazebo_animates_with_nobody_inside_and_nobody_comes_out() {
    let mut sim = park();
    let gazebo = put(&mut sim, GAZEBO, tile(50, 50));
    with_world(&mut sim, |w| facility::start_rental(w, gazebo));
    assert_eq!(in_use(&sim, gazebo).unwrap().colours, ColourSet(0));
    // Halfway through, a second rental restarts it.
    for _ in 0..3 {
        tick(&mut sim, GAZEBO);
    }
    with_world(&mut sim, |w| facility::start_rental(w, gazebo));
    assert_eq!(
        in_use(&sim, gazebo).unwrap(),
        InUse { colours: ColourSet(0), phase: UsePhase::Arriving, frame: 0 }
    );
    let seen = run_visit(&mut sim, gazebo, GAZEBO);
    assert_eq!(count(&seen, UsePhase::Arriving), 4);
    assert_eq!(count(&seen, UsePhase::Leaving), 4);
    assert_eq!(visitors(&sim).len(), 0);
}

#[test]
fn visitors_use_a_swingset_at_the_end_of_a_path_in_the_full_tick() {
    let mut sim = park_seeded(21);
    // Swingset at (60, 60), entrance (60, 61); a path from the entrance toward +y.
    let swing = put(&mut sim, SWINGSET, tile(60, 60));
    for y in 61..70 {
        put(&mut sim, PATH, tile(60, y));
    }
    for i in 0..6 {
        visitor_at(
            &mut sim,
            tile(60, 63 + i),
            Dir::Ne,
            PROGRESS_CENTRE,
            10 + 10 * u8::try_from(i).unwrap(),
        );
    }
    let (mut entered, mut came_out) = (0, 0);
    let mut last = None;
    for _ in 0..4000 {
        sim.tick();
        let now = in_use(&sim, swing).map(|u| u.phase);
        if last == Some(UsePhase::Reserved) && now == Some(UsePhase::Arriving) {
            entered += 1;
        }
        if matches!(last, Some(UsePhase::Leaving)) && now.is_none() {
            came_out += 1;
            let colours = visitors(&sim).last().unwrap().1.colours.unwrap().0;
            assert!(
                colours.is_multiple_of(10) && (10..=60).contains(&colours),
                "kept colours {colours}"
            );
        }
        last = now;
    }
    // How many visits fit in 4000 ticks depends on the draws (the events subsystem draws at
    // its evaluations too); several is the point.
    assert!(entered >= 3 && came_out >= 3, "entered {entered}, came out {came_out}");
}

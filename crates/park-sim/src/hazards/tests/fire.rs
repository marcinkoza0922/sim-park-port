//! Fire: what burns, hydrants, structures' footprints, starting, the tick (spread, burn-out,
//! visiting order, animation), and the Water tool.

use crate::hazards::fire::{ignite, protection, start, tick};
use crate::object::{ObjectType, UsePhase};
use crate::rng::Rng;
use crate::session::DisasterKind;
use crate::tile::Level;
use crate::{Command, Event, Removal};

use super::support::{
    AWARD, BENCH, BLUEBELL, BLUEBERRY, CATTAIL, CHARRED, DEER, ELM, FIRE, FIRE_SHRUB, FIRE_TREE,
    GARBAGE, HYDRANT, KUDZU, PACKED_EARTH, PATH, Park, SWINGSET, TRASH_CAN, WATER, removed,
    rng_giving, rng_where, sim, tile,
};

#[test]
fn what_burns_and_what_doesnt() {
    let mut park = Park::new();
    // Each plant category gives its own fire; litter, kudzu and structures a ground fire.
    for (x, (t, fire)) in [
        (ELM, FIRE_TREE),
        (BLUEBERRY, FIRE_SHRUB),
        (BLUEBELL, FIRE),
        (KUDZU, FIRE),
        (GARBAGE, FIRE),
        (BENCH, FIRE),
    ]
    .into_iter()
    .enumerate()
    {
        let at = tile(i32::try_from(x).unwrap() * 2, 10);
        park.fixed(t, at);
        let (burnt, _) = park.run(|w| ignite(w, at));
        assert!(burnt, "{t:?} burns");
        assert_eq!(park.type_at(at), Some(fire), "{t:?}");
    }
    // Firebreaks: each still costs the hydrant draw.
    for (x, t) in
        [PATH, PACKED_EARTH, TRASH_CAN, HYDRANT, AWARD, CHARRED, FIRE].into_iter().enumerate()
    {
        let at = tile(i32::try_from(x).unwrap() * 2, 20);
        park.fixed(t, at);
        let before = park.state.rng;
        let (burnt, _) = park.run(|w| ignite(w, at));
        assert!(!burnt, "{t:?} never burns");
        let mut expect = before;
        expect.below(1000);
        assert_eq!(park.state.rng, expect, "one draw for {t:?}");
    }
    // Empty land and water: no draw at all.
    let before = park.state.rng;
    assert!(!park.run(|w| ignite(w, tile(50, 50))).0);
    park.set_level(tile(51, 50), Level::Shallow);
    park.fixed(CATTAIL, tile(51, 50));
    assert!(!park.run(|w| ignite(w, tile(51, 50))).0, "water never burns");
    assert_eq!(park.state.rng, before);
}

#[test]
fn a_dead_plant_burns() {
    let mut park = Park::new();
    let id = park.fixed(BLUEBELL, tile(5, 5));
    park.state.view.edit_object(id, |s| s.dead = true);
    assert!(park.run(|w| ignite(w, tile(5, 5))).0);
}

#[test]
fn a_structure_burns_whole_column_by_column_and_creatures_vanish() {
    let mut park = Park::new();
    // A 2 × 2 swingset with its anchor (west corner) at (10, 11): tiles x 10–11, y 10–11.
    let swing = park.fixed(SWINGSET, tile(10, 11));
    let deer = park.creature(DEER, tile(11, 10));
    let visitor = park.creature(ObjectType::VISITOR, tile(10, 11));
    let outside = park.creature(DEER, tile(12, 10));
    let (burnt, events) = park.run(|w| ignite(w, tile(11, 10)));
    assert!(burnt, "lit from any footprint tile");
    assert_eq!(removed(&events, Removal::Fire), [swing, visitor, deer], "column x 10 first");
    let fires: Vec<_> = park
        .state
        .view
        .of_type(FIRE)
        .map(|id| park.state.view.object(id).unwrap().anchor)
        .collect();
    assert_eq!(fires, [tile(10, 10), tile(10, 11), tile(11, 10), tile(11, 11)], "column order");
    assert!(park.state.view.creature(outside).is_some());
    for id in park.state.view.of_type(FIRE) {
        let use_ = park.state.view.object(id).unwrap().in_use.unwrap();
        assert_eq!((use_.phase, use_.frame), (UsePhase::Using, 0));
    }
}

#[test]
fn hydrant_protection() {
    let mut park = Park::new();
    park.fixed(HYDRANT, tile(50, 50));
    let p = |park: &mut Park, x, y| park.run(|w| protection(w, tile(x, y))).0;
    assert_eq!(p(&mut park, 50, 61), 1000, "d² 121");
    assert_eq!(p(&mut park, 50, 62), 1000, "d² 144: ⌊144000 / 144⌋");
    assert_eq!(p(&mut park, 50, 70), 360, "20 tiles: 36 %");
    assert_eq!(p(&mut park, 50, 97), 65, "d² 2209");
    assert_eq!(p(&mut park, 50, 98), 0, "d² 2304: out of reach");
    park.fixed(HYDRANT, tile(50, 90));
    assert_eq!(p(&mut park, 50, 70), 720, "two add up");
    park.fixed(HYDRANT, tile(70, 70));
    assert_eq!(p(&mut park, 50, 70), 1000, "capped");
    // A protected tile never burns.
    park.fixed(ELM, tile(55, 55));
    for _ in 0..200 {
        assert!(!park.run(|w| ignite(w, tile(55, 55))).0);
    }
}

#[test]
fn starting_a_fire() {
    let mut park = Park::new();
    let (ok, events) = park.run(start);
    assert!(!ok && events.is_empty(), "an empty park: nothing");
    // Only water plants and Packed Earth: 300 failed tries.
    park.set_level(tile(3, 3), Level::Shallow);
    park.fixed(CATTAIL, tile(3, 3));
    park.fixed(PACKED_EARTH, tile(5, 5));
    assert!(!park.run(start).0);
    assert_eq!(park.state.session.disaster_note, None);
    // A tree: it catches.
    park.fixed(ELM, tile(20, 20));
    let (ok, events) = park.run(start);
    assert!(ok);
    assert_eq!(park.type_at(tile(20, 20)), Some(FIRE_TREE));
    assert_eq!(events.last(), Some(&Event::DisasterStarted(DisasterKind::Fire)));
    assert_eq!(park.state.session.disaster_note, Some(DisasterKind::Fire));
}

#[test]
fn a_fire_on_a_tile_ringed_by_firebreaks_lives_about_180_ticks() {
    let mut park = Park::new();
    let mut total = 0u32;
    let runs = 400;
    for run in 0..runs {
        park.rng(Rng::new(run));
        park.fixed(FIRE, tile(30, 30));
        let mut ticks = 0;
        while park.count(FIRE) > 0 {
            park.run(|w| tick(w, FIRE));
            ticks += 1;
        }
        assert_eq!(park.type_at(tile(30, 30)), Some(CHARRED));
        let charred = park.state.view.object_at(tile(30, 30)).unwrap();
        park.run(|w| w.remove_object(charred, Removal::Sim));
        total += ticks;
    }
    let mean = f64::from(total) / f64::from(runs);
    assert!((150.0..210.0).contains(&mean), "mean lifetime {mean}");
}

#[test]
fn spreading_to_a_neighbour() {
    let mut park = Park::new();
    let fire = park.fixed(FIRE, tile(30, 30));
    park.fixed(BLUEBELL, tile(31, 29));
    // Acts, doesn't burn out, (+1, −1), the hydrant draw.
    park.rng(rng_giving(&[(10, 0), (18, 5), (3, 2), (3, 0)]));
    park.run(|w| tick(w, FIRE));
    assert_eq!(park.type_at(tile(31, 29)), Some(FIRE));
    // The new fire joined the list after its creator, which was the last: not visited.
    let new = park.state.view.object_at(tile(31, 29)).unwrap();
    assert_eq!(park.state.view.object(new).unwrap().in_use.unwrap().frame, 0);
    assert_eq!(park.state.view.object(fire).unwrap().in_use.unwrap().frame, 1);
}

#[test]
fn a_new_fire_of_the_same_type_is_visited_unless_its_creator_was_last() {
    let mut park = Park::new();
    let first = park.fixed(FIRE, tile(30, 30));
    let second = park.fixed(FIRE, tile(60, 60));
    park.fixed(BLUEBELL, tile(29, 30));
    // The first fire spreads to (−1, 0); the second waits; the new fire waits.
    park.rng(rng_where(&[
        (10, &|d| d == 0),
        (18, &|d| d != 0),
        (3, &|d| d == 0),
        (3, &|d| d == 1),
        (1000, &|_| true),
        (10, &|d| d != 0),
        (10, &|d| d != 0),
    ]));
    park.run(|w| tick(w, FIRE));
    let new = park.state.view.object_at(tile(29, 30)).unwrap();
    for id in [first, second, new] {
        assert_eq!(park.state.view.object(id).unwrap().in_use.unwrap().frame, 1, "{id:?}");
    }
}

#[test]
fn a_tree_fire_started_by_a_ground_fire_burns_the_same_tick() {
    // The core's creature tick reaches type 192 after 190 and judges presence at its turn, so a
    // tree fire lit by a ground fire is visited in the same tick.
    let mut park = Park::new();
    park.fixed(FIRE, tile(30, 30));
    park.fixed(ELM, tile(30, 31));
    // 190: acts, spreads to (0, +1), the hydrant draw; 192: waits.
    park.rng(rng_where(&[
        (10, &|d| d == 0),
        (18, &|d| d != 0),
        (3, &|d| d == 1),
        (3, &|d| d == 2),
        (1000, &|_| true),
        (10, &|d| d != 0),
    ]));
    let mut subsystems: Vec<Box<dyn crate::Subsystem>> =
        vec![Box::new(crate::hazards::Hazards::default())];
    park.run(|w| crate::tick::run(w, &mut subsystems));
    let tree = park.state.view.object_at(tile(30, 31)).unwrap();
    let o = park.state.view.object(tree).unwrap();
    assert_eq!((o.object_type, o.in_use.unwrap().frame), (FIRE_TREE, 1));
}

#[test]
fn the_loop_wraps_after_five_entries_with_a_linger_draw() {
    let mut park = Park::new();
    let id = park.fixed(FIRE, tile(30, 30));
    park.state.view.edit_object(id, |s| s.in_use = None);
    let mut frames = Vec::new();
    let waits: &dyn Fn(u32) -> bool = &|d| d != 0;
    park.rng(rng_where(&[(10, waits); 7]));
    for _ in 0..7 {
        let before = park.state.rng;
        park.run(|w| tick(w, FIRE));
        let frame = park.state.view.object(id).unwrap().in_use.unwrap().frame;
        let mut one = before;
        one.below(10);
        let draws = if park.state.rng == one { 1 } else { 2 };
        frames.push((frame, draws));
    }
    assert_eq!(frames, [(1, 1), (2, 1), (3, 1), (4, 1), (0, 2), (1, 1), (2, 1)]);
}

#[test]
fn the_water_tool_puts_a_fire_out_and_the_bulldozer_cant() {
    let mut s = sim();
    super::support::put(&mut s, FIRE, tile(30, 30));
    s.apply(Command::Bulldoze { tile: tile(30, 30), target: None });
    assert!(s.any_fire(), "the bulldozer does nothing");
    s.apply(Command::Place { object_type: WATER, tile: tile(30, 30) });
    assert!(!s.any_fire());
    assert_eq!(s.view().level(tile(30, 30)), Level::Shallow);
    assert_eq!(s.view().object_at(tile(30, 30)), None, "no Charred Ground");
}

#[test]
fn the_menu_starts_fires_paused_with_no_disasters_and_on_top_of_one() {
    let mut s = sim();
    s.apply(Command::SetPaused(true));
    s.apply(Command::SetNoDisasters(true));
    for x in [10, 40] {
        super::support::put(&mut s, ELM, tile(x, 10));
    }
    let ev = s.apply(Command::StartDisaster(DisasterKind::Fire));
    assert!(ev.contains(&Event::DisasterStarted(DisasterKind::Fire)));
    let ev = s.apply(Command::StartDisaster(DisasterKind::Fire));
    assert!(ev.contains(&Event::DisasterStarted(DisasterKind::Fire)), "a second fire");
    assert_eq!(s.view().of_type(FIRE_TREE).count(), 2);
    assert_eq!(s.disaster_note(), Some(DisasterKind::Fire));
}

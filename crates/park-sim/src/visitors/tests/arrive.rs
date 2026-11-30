//! Arrivals from the queue and gazebo rentals (`visitors.md` §1).

use super::*;
use crate::tests::support::{DEER, set_levels};
use crate::visitors::{Rental, rent_gazebo};
use crate::{Level, UsePhase};

/// Runs the weekly arrival with only the visitor queued; the visitors that appeared.
fn arrive(sim: &mut Sim) -> Vec<(ObjectId, Creature)> {
    let before: Vec<ObjectId> = visitors(sim).into_iter().map(|(id, _)| id).collect();
    sim.state.arrivals = vec![ObjectType::VISITOR];
    let mut subsystems = std::mem::take(&mut sim.subsystems);
    with_world(sim, |w| w.arrival(&mut subsystems));
    sim.subsystems = subsystems;
    assert_eq!(sim.arrival_queue().len(), 0, "taken off the queue");
    visitors(sim).into_iter().filter(|(id, _)| !before.contains(id)).collect()
}

#[test]
fn a_visitor_arrives_within_three_tiles_of_a_facility() {
    for seed in 0..60 {
        let mut sim = park_seeded(seed);
        put(&mut sim, SWINGSET, tile(70, 30));
        let new = arrive(&mut sim);
        // Lost only when the scatter lands on the swing itself.
        let Some((_, c)) = new.first() else {
            continue;
        };
        assert_eq!(new.len(), 1);
        let (dx, dy) = (c.tile.x() - 70, c.tile.y() - 30);
        assert!((-3..=3).contains(&dx) && (-3..=3).contains(&dy), "seed {seed}: {dx}, {dy}");
        assert_eq!((c.progress, c.colours.is_some()), (PROGRESS_CENTRE, true));
        assert!(!sim.is_occupied(c.tile));
    }
}

#[test]
fn the_choice_is_uniform_over_types_then_individuals() {
    // One bench among ten swingsets is as likely as all the swingsets together.
    let (mut near_bench, mut total) = (0, 0);
    for seed in 0..400 {
        let mut sim = park_seeded(seed);
        put(&mut sim, BENCH, tile(10, 100));
        for i in 0..10 {
            put(&mut sim, SWINGSET, tile(40 + 6 * i, 30));
        }
        if let Some((_, c)) = arrive(&mut sim).first() {
            total += 1;
            near_bench += i32::from(c.tile.x() < 20);
        }
    }
    let share = f64::from(near_bench) / f64::from(total);
    assert!((0.4..0.6).contains(&share), "near the bench {share:.2} of {total}");
}

#[test]
fn with_no_facility_a_visitor_arrives_anywhere_inside_the_border() {
    let mut xs = std::collections::BTreeSet::new();
    for seed in 0..200 {
        let mut sim = park_seeded(seed);
        let new = arrive(&mut sim);
        let (_, c) = new.first().expect("all land: always placed");
        assert!((1..=126).contains(&c.tile.x()) && (1..=126).contains(&c.tile.y()));
        xs.insert(c.tile.x() / 32);
    }
    assert_eq!(xs.len(), 4, "spread over the map");
}

#[test]
fn an_arrival_on_water_or_occupied_land_is_lost() {
    let mut sim = park_seeded(4);
    let all: Vec<_> = Tile::all().map(|t| (t, Level::Shallow)).collect();
    set_levels(&mut sim, &all);
    for _ in 0..20 {
        assert_eq!(arrive(&mut sim).len(), 0);
    }
}

#[test]
fn the_scatter_never_lands_on_the_corner_tile() {
    // A bench at (1, 1): the scatter reaches (0, 0) about one time in twelve, and then the
    // visitor arrives anywhere instead.
    let mut far = 0;
    for seed in 0..300 {
        let mut sim = park_seeded(seed);
        put(&mut sim, BENCH, tile(1, 1));
        if let Some((_, c)) = arrive(&mut sim).first() {
            assert_ne!((c.tile.x(), c.tile.y()), (0, 0));
            far += i32::from(c.tile.x() > 4 || c.tile.y() > 4);
        }
    }
    assert!(far > 5, "fallbacks {far}");
}

#[test]
fn arrivals_come_from_the_queue_once_a_week_in_the_full_week() {
    let mut sim = park();
    crate::tests::support::place(&mut sim, BENCH, tile(30, 30));
    assert_eq!(sim.arrival_queue(), [ObjectType::VISITOR]);
    week(&mut sim);
    assert_eq!(sim.arrival_queue().len(), 0);
    assert!(visitors(&sim).len() <= 1);
}

#[test]
fn a_rental_places_its_party_around_a_gazebo_and_starts_it() {
    let mut sim = park_seeded(2);
    assert_eq!(with_world(&mut sim, |w| rent_gazebo(w, ObjectType::VISITOR, 5)), Rental::NoGazebo);
    let gazebo = put(&mut sim, GAZEBO, tile(60, 60));
    let outcome = with_world(&mut sim, |w| rent_gazebo(w, ObjectType::VISITOR, 30));
    assert_eq!(outcome, Rental::Placed);
    let party = visitors(&sim);
    assert_eq!(party.len(), 30);
    for (_, c) in &party {
        let (dx, dy) = (c.tile.x() - 60, c.tile.y() - 60);
        assert!((-4..=5).contains(&dx) && (-4..=5).contains(&dy));
        assert!(!sim.is_occupied(c.tile), "not on the gazebo");
    }
    let u = sim.view().object(gazebo).unwrap().in_use.unwrap();
    assert_eq!((u.phase, u.colours), (UsePhase::Arriving, ColourSet(0)));
}

#[test]
fn the_deer_hunters_bring_deer() {
    let mut sim = park_seeded(2);
    put(&mut sim, GAZEBO, tile(60, 60));
    assert_eq!(with_world(&mut sim, |w| rent_gazebo(w, DEER, 40)), Rental::Placed);
    assert_eq!(sim.population(DEER), 40);
    assert_eq!(visitors(&sim).len(), 0);
}

#[test]
fn a_rental_stops_placing_after_500_redraws_and_still_starts_the_gazebo() {
    let mut sim = park_seeded(2);
    // Land only under the gazebo.
    let all: Vec<_> = Tile::all()
        .filter(|t| !(60..=61).contains(&t.x()) || !(59..=60).contains(&t.y()))
        .map(|t| (t, Level::Shallow))
        .collect();
    set_levels(&mut sim, &all);
    let gazebo = put(&mut sim, GAZEBO, tile(60, 60));
    let rng = sim.state.rng;
    let outcome = with_world(&mut sim, |w| rent_gazebo(w, ObjectType::VISITOR, 20));
    assert_eq!(outcome, Rental::Failed { placed: 0 });
    assert_eq!(visitors(&sim).len(), 0);
    let u = sim.view().object(gazebo).unwrap().in_use.unwrap();
    assert_eq!(u.phase, UsePhase::Arriving, "the rental finishes as usual");
    // One draw for the gazebo, then the first tile and 500 redraws, (x, y) each.
    let mut expected = rng;
    for _ in 0..1003 {
        expected.next_u15();
    }
    assert_eq!(sim.state.rng, expected);
}

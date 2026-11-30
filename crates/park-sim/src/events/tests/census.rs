//! The census (`events.md` §2).

use super::*;
use crate::evaluation::RunningTotals;
use crate::tests::support::{ELM_SAPLING, MALLARD, MALLARD_WATER, PATH};

#[test]
fn counts_live_species_by_category_and_rating() {
    let mut sim = sim();
    let mut totals = RunningTotals::default();
    assert_eq!(census_of(&mut sim, &mut totals), Census::default(), "an empty park");
    duck_ready(&mut sim);
    add(&mut sim, FAIR_FLOWER, 2, (10, 40));
    add(&mut sim, POOR_FLOWER, 1, (10, 41));
    // Many individuals of one type are one species.
    add(&mut sim, OAK, 5, (10, 42));
    let c = census_of(&mut sim, &mut totals);
    assert_eq!(c.species, 20);
    let per_category = (c.trees, c.shrubs, c.flowers, c.mammals, c.birds, c.reptiles);
    assert_eq!(per_category, (3, 3, 5, 3, 3, 3));
    assert_eq!((c.good, c.fair, c.poor), (18, 1, 1));
    assert_eq!(c.thriving, 0, "no history yet");
}

#[test]
fn tree_stages_count_without_a_card_but_water_forms_and_cardless_types_dont() {
    let mut sim = sim();
    let mut totals = RunningTotals::default();
    // A sapling (no card) is a tree: it counts.
    add(&mut sim, ELM_SAPLING, 1, (10, 10));
    // A filler flower has no card: it doesn't.
    add(&mut sim, ObjectType(70), 3, (10, 12));
    // A mallard on water is its water form (no card, not a tree): no counted mallard.
    add(&mut sim, MALLARD_WATER, 2, (10, 14));
    let c = census_of(&mut sim, &mut totals);
    assert_eq!((c.species, c.trees, c.flowers, c.birds), (1, 1, 0, 0));
    add(&mut sim, MALLARD, 1, (10, 16));
    assert_eq!(census_of(&mut sim, &mut totals).birds, 1);
}

#[test]
fn dead_plants_dont_count() {
    let mut sim = sim();
    let mut totals = RunningTotals::default();
    let ids = add(&mut sim, BLUEBERRY, 1, (10, 10));
    assert_eq!(census_of(&mut sim, &mut totals).shrubs, 1);
    sim.view_mut().edit_object(ids[0], |s| s.dead = true);
    assert_eq!(census_of(&mut sim, &mut totals).species, 0);
}

#[test]
fn visitors_and_facilities() {
    let mut sim = sim();
    let mut totals = RunningTotals::default();
    add(&mut sim, ObjectType::VISITOR, 7, (10, 10));
    add(&mut sim, GAZEBO, 2, (10, 20));
    add(&mut sim, TRASH_CAN, 3, (10, 30));
    add(&mut sim, HYDRANT, 4, (10, 32));
    add(&mut sim, PATH, 5, (10, 34));
    let c = census_of(&mut sim, &mut totals);
    assert_eq!((c.visitors, c.gazebos, c.trash_cans, c.hydrants, c.paths), (7, 2, 3, 4, 5));
    assert_eq!(c.facility_total, 0, "X is always 0");
    assert_eq!(c.species, 0, "structures aren't species");
}

/// Records `weeks` weekly samples of `live` for `t`.
fn samples(sim: &mut Sim, t: ObjectType, live: u32, weeks: u32) {
    for _ in 0..weeks {
        sim.state.histories.begin_sample();
        sim.state.histories.record(t, live);
    }
}

#[test]
fn thriving_needs_ten_fifty_year_values_of_two_on_its_own_history() {
    let mut sim = sim();
    let mut totals = RunningTotals::default();
    add(&mut sim, OAK, 1, (10, 10));
    add(&mut sim, BLUEBERRY, 1, (10, 12));
    // About ten years at 2 for the oak, at 1 for the blueberry.
    samples(&mut sim, OAK, 2, 520);
    samples(&mut sim, BLUEBERRY, 1, 520);
    let c = census_of(&mut sim, &mut totals);
    assert_eq!(c.thriving, 1);
    // A park younger than ten years: the older values are 0.
    let mut young = super::sim();
    add(&mut young, OAK, 1, (10, 10));
    samples(&mut young, OAK, 9, 400);
    assert_eq!(census_of(&mut young, &mut totals).thriving, 0);
    // A type with a history but none alive isn't counted.
    let mut gone = super::sim();
    samples(&mut gone, OAK, 9, 600);
    assert_eq!(census_of(&mut gone, &mut totals), Census::default());
}

#[test]
fn collapsed_species_add_to_d_at_every_census() {
    let mut sim = sim();
    let mut totals = RunningTotals { declining: 2, ..RunningTotals::default() };
    add(&mut sim, DEER, 1, (10, 10));
    add(&mut sim, OAK, 1, (10, 12));
    // 100 weeks at 10, then 50 at 0: the newest 50-year value is 0, the one before about 10.
    samples(&mut sim, DEER, 10, 100);
    samples(&mut sim, DEER, 0, 50);
    samples(&mut sim, OAK, 4, 150);
    let v = sim.state.histories.get(DEER).values(crate::GraphYears::Fifty);
    assert!(v[0] == 0 && v[1] > 5, "{:?}", &v[..2]);
    census_of(&mut sim, &mut totals);
    assert_eq!(totals.declining, 3);
    census_of(&mut sim, &mut totals);
    assert_eq!(totals.declining, 4, "every computation adds again");
    assert_eq!((totals.unhealthy, totals.hungry), (0, 0), "Z and H are Rizzo's");
    // Through the evaluation: the census stage runs only after a tick.
    let before = sim.evaluation().totals.declining;
    tick_until_evaluation(&mut sim, 2);
    assert_eq!(sim.evaluation().totals.declining, before + 1);
    sim.apply(Command::Elapsed { ms: 200_000 });
    sim.tick();
    assert_eq!(sim.evaluation().totals.declining, before + 2);
    assert_eq!(sim.evaluation().census.species, 2);
}

#[test]
fn identifications_and_d_are_session_state() {
    let mut sim = sim();
    sim.apply(Command::Identify(OAK));
    sim.state.session.evaluation.totals.declining = 9;
    sim.apply(Command::NewPark {
        name: "Next".into(),
        difficulty: crate::Difficulty::Easy,
        climate: crate::Climate::ContinentalWarm,
    });
    assert_eq!(sim.identification_count(), 1);
    assert_eq!(sim.evaluation().totals.declining, 9);
}

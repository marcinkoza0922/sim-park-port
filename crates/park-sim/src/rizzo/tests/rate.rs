//! Each source's Rizzo rating (`rizzo.md` §5) and the running totals *Z* and *H*.

use super::*;
use crate::rizzo::rate::{self, trampling};
use crate::rizzo::usage::Usage;
use crate::tallies::Tally;
use crate::{GraphYears, RangerClass, Source};

/// Rates once with this census; the evaluation after.
fn rated(sim: &mut Sim, census: Census, usage: &Usage) -> Evaluation {
    let mut eval = eval_with(census);
    rate::rate(&mut world(sim), &mut eval, usage);
    eval
}

fn rating(sim: &mut Sim, census: Census, source: Source) -> i32 {
    rated(sim, census, &Usage::default()).sources.rizzo_rating(source)
}

#[test]
fn jokes_rate_one_in_twenty() {
    let mut sim = sim();
    rng_where(&mut sim, |r| r.below(20) == 0);
    assert_eq!(rating(&mut sim, Census::default(), Source::Jokes), 50_000);
    rng_where(&mut sim, |r| r.below(20) == 7);
    assert_eq!(rating(&mut sim, Census::default(), Source::Jokes), 0);
    let mut on = 0;
    for _ in 0..4_000 {
        if rating(&mut sim, Census::default(), Source::Jokes) > 0 {
            on += 1;
        }
    }
    assert!((140..260).contains(&on), "{on}");
}

#[test]
fn advice_is_quiet_in_a_young_balanced_park_and_loud_otherwise() {
    let mut sim = sim();
    let advice = |sim: &mut Sim, c: Census| rating(sim, c, Source::Advice);
    let empty = Census::default();
    assert_eq!(advice(&mut sim, empty), 0);
    // G/N ≤ 0.7 and (F + P)/N ≤ 0.4: 7 of 10 good, 3 fair.
    let balanced = Census { species: 10, good: 7, fair: 3, ..empty };
    assert_eq!(advice(&mut sim, balanced), 0);
    assert_eq!(advice(&mut sim, Census { good: 8, fair: 2, ..balanced }), 500_000);
    assert_eq!(advice(&mut sim, Census { good: 5, fair: 3, poor: 2, ..balanced }), 500_000);
    // Idle for more than 300 s.
    sim.apply(Command::Elapsed { ms: 300_001 });
    assert_eq!(advice(&mut sim, empty), 500_000);
    // Older than 600 s with five species or fewer; six are enough.
    sim.apply(Command::Elapsed { ms: 300_000 });
    sim.apply(Command::Touch);
    assert_eq!(advice(&mut sim, Census { species: 5, good: 3, fair: 2, ..empty }), 500_000);
    assert_eq!(advice(&mut sim, Census { species: 6, good: 4, fair: 2, ..empty }), 0);
    // A pending terrain hint: terrain mode, the top rating.
    for _ in 0..3 {
        sim.apply(Command::Place { object_type: crate::tests::support::LILY, tile: tile(5, 5) });
    }
    let mut eval = eval_with(empty);
    assert!(rate::rate(&mut world(&mut sim), &mut eval, &Usage::default()));
    assert_eq!(eval.sources.rizzo_rating(Source::Advice), 1_000_000);
}

#[test]
fn the_promotion_rates_top_when_due_and_zero_with_no_species() {
    let mut sim = sim();
    assert_eq!(rating(&mut sim, Census::default(), Source::Promotion), 0, "0 at N = 0 (R13)");
    let duck = Census {
        species: 18,
        good: 18,
        trees: 3,
        shrubs: 3,
        flowers: 3,
        mammals: 3,
        birds: 3,
        reptiles: 3,
        ..Census::default()
    };
    assert_eq!(rating(&mut sim, duck, Source::Promotion), 1_000_000);
    assert_eq!(rating(&mut sim, Census { good: 8, ..duck }, Source::Promotion), 0);
    // Not kept from the last evaluation: due, then N = 0.
    let mut eval = rated(&mut sim, duck, &Usage::default());
    eval.census = Census::default();
    rate::rate(&mut world(&mut sim), &mut eval, &Usage::default());
    assert_eq!(eval.sources.rizzo_rating(Source::Promotion), 0, "not stale");
    sim.view_mut().ranger_class = RangerClass::Elk;
    assert_eq!(rating(&mut sim, duck, Source::Promotion), 0, "no class after Elk");
}

#[test]
fn nature_facts_drop_after_the_food_web_and_boss_reminders_are_always_high() {
    let mut sim = sim();
    let mut usage = Usage::default();
    let eval = rated(&mut sim, Census::default(), &usage);
    assert_eq!(eval.sources.rizzo_rating(Source::NatureFacts), 1_000_000);
    assert_eq!(eval.sources.rizzo_rating(Source::BossReminders), 800_000);
    assert_eq!(eval.sources.rizzo_rating(Source::HydrantReminders), 0);
    assert_eq!(eval.sources.rizzo_rating(Source::TrashReminders), 0);
    assert!(usage.once(7005, true));
    let eval = rated(&mut sim, Census::default(), &usage);
    assert_eq!(eval.sources.rizzo_rating(Source::NatureFacts), 600_000);
}

#[test]
fn getting_started_is_quiet_once_animals_have_come() {
    let mut sim = sim();
    let gs = |sim: &mut Sim, mammals, birds| {
        rating(sim, Census { mammals, birds, ..Census::default() }, Source::GettingStarted)
    };
    assert_eq!(gs(&mut sim, 0, 0), 500_000);
    assert_eq!(gs(&mut sim, 2, 1), 0, "three animal species, a young park");
    assert_eq!(gs(&mut sim, 1, 1), 500_000);
    sim.apply(Command::Elapsed { ms: 150_000 });
    sim.apply(Command::Touch);
    sim.apply(Command::Elapsed { ms: 151_000 });
    assert_eq!(gs(&mut sim, 2, 1), 500_000, "older than 300 s: four are needed");
    assert_eq!(gs(&mut sim, 2, 2), 0);
    sim.apply(Command::Elapsed { ms: 30_000 });
    assert_eq!(gs(&mut sim, 2, 2), 500_000, "idle for more than 180 s");
}

#[test]
fn trampling_grows_with_visitors_per_path() {
    assert_eq!(trampling(0, 0), 0);
    assert_eq!(trampling(0, 1), 170_000);
    assert_eq!(trampling(0, 50), 1_000_000);
    assert_eq!(trampling(1, 40), 550_000);
    assert_eq!(trampling(2, 40), 0);
    assert_eq!(trampling(2, 60), 550_000);
    let mut sim = sim();
    let c = Census { paths: 0, visitors: 3, ..Census::default() };
    assert_eq!(rating(&mut sim, c, Source::Trampling), 210_000);
}

#[test]
fn general_mail_follows_its_mail_rating_one_time_in_three() {
    let mut sim = sim();
    let (mut kept, mut mail, mut zero) = (0, 0, 0);
    for _ in 0..9_000 {
        let mut eval = eval_with(Census::default());
        eval.sources.set_mail_rating(Source::GeneralMail, 800_000);
        eval.sources.set_rizzo_rating(Source::GeneralMail, 7);
        rate::rate(&mut world(&mut sim), &mut eval, &Usage::default());
        match eval.sources.rizzo_rating(Source::GeneralMail) {
            7 => kept += 1,
            800_000 => mail += 1,
            0 => zero += 1,
            r => panic!("{r}"),
        }
    }
    assert!((5_700..6_300).contains(&kept), "{kept}");
    assert!((1_800..2_200).contains(&mail), "{mail}");
    assert!((850..1_150).contains(&zero), "{zero}");
    // During a disaster it is kept, with no draw.
    add(&mut sim, ObjectType::GARBAGE_DUMP, 1, (60, 60));
    let mut eval = eval_with(Census::default());
    eval.sources.set_rizzo_rating(Source::GeneralMail, 7);
    let mut expected = sim.state.rng;
    expected.below(20);
    rate::rate(&mut world(&mut sim), &mut eval, &Usage::default());
    assert_eq!(eval.sources.rizzo_rating(Source::GeneralMail), 7);
    assert_eq!(sim.state.rng, expected, "only the jokes drew");
}

#[test]
fn gazebo_requests_need_a_gazebo_and_rise_after_2500() {
    let mut sim = sim();
    let mut usage = Usage::default();
    let gz = |sim: &mut Sim, c: Census, usage: &Usage| {
        rated(sim, c, usage).sources.rizzo_rating(Source::GazeboRequests)
    };
    assert_eq!(gz(&mut sim, Census::default(), &usage), 1, "kept without a Gazebo");
    let one = Census { gazebos: 1, ..Census::default() };
    assert_eq!(gz(&mut sim, one, &usage), 0, "no visitors");
    assert_eq!(gz(&mut sim, Census { visitors: 1, ..one }, &usage), 500_000);
    usage.once(2500, true);
    assert_eq!(gz(&mut sim, one, &usage), 800_000);
}

#[test]
fn the_census_adds_collapsed_species_to_z_and_hungry_ones_to_h() {
    let mut sim = sim();
    add(&mut sim, OAK, 1, (10, 10));
    add(&mut sim, MOUSE, 2, (20, 20));
    add(&mut sim, OWL, 1, (30, 30));
    // The oak: ten years at 4, then a year at 0.
    for live in std::iter::repeat_n(4, 500).chain(std::iter::repeat_n(0, 50)) {
        sim.state.histories.begin_sample();
        sim.state.histories.record(OAK, live);
    }
    let v = sim.state.histories.get(OAK).values(GraphYears::Fifty);
    assert!(v[0] == 0 && v[1..10].iter().all(|&x| x >= 2), "{:?}", &v[..10]);
    // The mouse is starving; the owl's tally has only predation.
    let starving = Tally { running: [0.0, 0.0, 0.0, 0.0, 3.0], total: 3.0, ..Tally::default() };
    sim.state.tallies.insert(MOUSE, starving);
    let eaten = Tally { running: [0.0, 0.0, 0.0, 2.0, 0.0], total: 2.0, ..Tally::default() };
    sim.state.tallies.insert(OWL, eaten);
    let mut eval = Evaluation::default();
    eval.totals.unhealthy = 5;
    rate::census(&world(&mut sim), &mut eval);
    assert_eq!((eval.totals.unhealthy, eval.totals.hungry), (6, 1));
    rate::census(&world(&mut sim), &mut eval);
    assert_eq!((eval.totals.unhealthy, eval.totals.hungry), (7, 2));
}

#[test]
fn ratings_follow_the_lists_order_and_draw_only_for_jokes_and_general_mail() {
    let mut sim = sim();
    let before = sim.state.rng;
    let mut eval = eval_with(Census::default());
    rate::rate(&mut world(&mut sim), &mut eval, &Usage::default());
    let mut probe = before;
    probe.below(20);
    if probe.below(3) == 0 {
        probe.below(3);
    }
    assert_eq!(sim.state.rng, probe);
}

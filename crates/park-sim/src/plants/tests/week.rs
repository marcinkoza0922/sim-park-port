//! Plants in whole weeks: the registry, the passes' order, multi-year runs, saving.

use super::*;
use crate::{Cause, STEPS_PER_YEAR, TICKS_PER_WEEK};

fn weeks(sim: &mut Sim, n: u32) {
    for _ in 0..n * TICKS_PER_WEEK {
        sim.tick();
    }
}

fn park_in(climate: Climate, seed: u32) -> Sim {
    let mut sim = Sim::new(tables(), seed);
    sim.apply(Command::NewPark { name: "Weeks".into(), difficulty: Difficulty::Easy, climate });
    sim
}

#[test]
fn plants_are_registered_after_visitors_and_before_the_others() {
    let names: Vec<&str> = crate::weekly::registry().iter().map(|s| s.name()).collect();
    assert!(names.contains(&"plants"), "{names:?}");
    for later in ["animals", "hazards", "events", "rizzo"] {
        if let Some(i) = names.iter().position(|n| *n == later) {
            assert!(names.iter().position(|n| *n == "plants").unwrap() < i);
        }
    }
}

#[test]
fn a_sapling_becomes_a_pole_after_its_growth_age() {
    // Continental Warm suits the elm (moderate rain, cold limit 0), and alone it isn't crowded.
    let mut sim = park_in(Climate::ContinentalWarm, 3);
    let id = plant(&mut sim, ELM_SAPLING, tile(40, 40));
    let mut grew_at = None;
    for week in 1..=200 {
        weeks(&mut sim, 1);
        if sim.view().object(id).unwrap().object_type == ELM_POLE {
            grew_at = Some(week);
            break;
        }
    }
    let week = grew_at.expect("grows within 200 weeks");
    // Aged in pass D after pass B: it is 96 at the start of week 97's pass B.
    assert!((97..=160).contains(&week), "{week}");
    assert_eq!(life(&sim, id).age, week);
}

#[test]
fn a_flower_dies_back_in_a_climate_too_cold_for_it() {
    // Ice Plant: cold limit 75 (25 °F); Mountain winters go down to 20 (−30 °F).
    let mut sim = park_in(Climate::Mountain, 4);
    let id = plant(&mut sim, ICE_PLANT, tile(40, 40));
    let mut died = false;
    for _ in 0..STEPS_PER_YEAR {
        weeks(&mut sim, 1);
        if is_dead(&sim, id) || sim.view().object(id).is_none() {
            died = true;
            break;
        }
    }
    assert!(died, "dies before a year is out");
    assert!(sim.tally(ICE_PLANT).running(Cause::Climate) > 0.0);
}

#[test]
fn flowers_spread_over_a_year_and_saving_mid_run_changes_nothing() {
    let mut sim = park_in(Climate::ContinentalWarm, 5);
    for i in 0..4 {
        plant(&mut sim, BLUEBELL, tile(40 + 3 * i, 40));
    }
    weeks(&mut sim, 30);
    let bytes = sim.save();
    let loaded = Sim::load(tables(), &bytes).unwrap();
    assert_eq!(loaded.save(), bytes);
    // Opened in the same session (a load is a new session, whose evaluations, which draw
    // from the generator since the events subsystem, fall on other ticks).
    let mut opened = sim.clone();
    opened.open(&bytes).unwrap();
    weeks(&mut sim, 40);
    weeks(&mut opened, 40);
    assert_eq!(opened.save(), sim.save(), "the park carries on identically");
    let flowers = sim.view().of_type(BLUEBELL).count();
    assert!(flowers > 10, "{flowers} bluebells, alive or dead");
}

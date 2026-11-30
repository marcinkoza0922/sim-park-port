//! Kudzu's spread (`plants.md` §8).

use super::*;
use crate::plants::kudzu::takes;
use crate::{Level, Removal};

#[test]
fn kudzu_takes_land_shrubs_and_flowers_alive_or_dead() {
    let mut sim = park(1);
    let flower = plant(&mut sim, BLUEBELL, tile(1, 1));
    let shrub = plant(&mut sim, BEARBERRY, tile(2, 1));
    let dead = plant(&mut sim, BLUEBELL, tile(3, 1));
    with_world(&mut sim, |w| w.kill(dead, Removal::Died));
    let uber = plant(&mut sim, UBER, tile(4, 1));
    let takes = |sim: &mut Sim, x| with_world(sim, |w| takes(w, tile(x, 1)));
    assert_eq!(takes(&mut sim, 1), Some((flower, KUDZU_GROUND)));
    assert_eq!(takes(&mut sim, 2), Some((shrub, KUDZU_SHRUB)));
    assert_eq!(takes(&mut sim, 3), Some((dead, KUDZU_GROUND)), "dead too");
    assert_eq!(takes(&mut sim, 4), Some((uber, KUDZU_GROUND)), "UberGarbage is a grass");
    // Never: trees, Charred Ground, kudzu, structures, paths, empty tiles, water plants.
    for (x, t) in
        [(5, ELM_SAPLING), (6, ELM), (7, CHARRED), (8, KUDZU_SHRUB), (9, BENCH), (10, PATH)]
    {
        plant(&mut sim, t, tile(x, 1));
        assert_eq!(takes(&mut sim, x), None, "{t:?}");
    }
    assert_eq!(takes(&mut sim, 11), None, "empty");
    set_level(&mut sim, tile(12, 1), Level::Shallow);
    plant(&mut sim, CATTAIL, tile(12, 1));
    assert_eq!(takes(&mut sim, 12), None, "on water");
}

/// A kudzu in the middle of a 9 × 9 bed of bluebells, with two rows of elms two tiles away.
fn kudzu_bed(seed: u32, age: u32) -> (Sim, ObjectId) {
    let mut sim = park(seed);
    let at = tile(60, 60);
    let kudzu = plant(&mut sim, KUDZU_GROUND, at);
    set_life(&mut sim, kudzu, 10, age);
    for dy in -4..=4i32 {
        for dx in -4..=4i32 {
            if (dx, dy) == (0, 0) {
                continue;
            }
            let t = if dx.abs() == 2 && dy.abs() <= 2 { ELM } else { BLUEBELL };
            plant(&mut sim, t, at.offset(dx, dy).unwrap());
        }
    }
    (sim, kudzu)
}

#[test]
fn young_kudzu_does_not_spread() {
    let (mut sim, _) = kudzu_bed(1, 0);
    for _ in 0..3 {
        run_phase(&mut sim, Phase::A, KUDZU_GROUND);
        // Aging alone (pass A doesn't age).
        let id = sim.view().of_type(KUDZU_GROUND).next().unwrap();
        let mut i = life(&sim, id);
        i.age += 1;
        sim.state.individuals.insert(id, i);
    }
    assert_eq!(sim.view().live_count(KUDZU_GROUND), 1, "ages 0, 1 and 2 never spread");
}

#[test]
fn kudzu_spreads_within_two_tiles_and_never_into_trees() {
    let (mut sim, first) = kudzu_bed(2, 3);
    let at = tile(60, 60);
    let mut weeks = 0;
    while sim.view().live_count(KUDZU_GROUND) == 1 {
        run_phase(&mut sim, Phase::A, KUDZU_GROUND);
        weeks += 1;
        assert!(weeks < 200);
    }
    assert_eq!(life(&sim, first).health, 10, "no health update");
    for id in sim.view().of_type(KUDZU_GROUND) {
        let t = sim.view().object(id).unwrap().anchor;
        assert!((t.x() - at.x()).abs() <= 2 && (t.y() - at.y()).abs() <= 2);
        if id != first {
            assert_eq!(life(&sim, id), Individual { health: 10, age: 0 });
        }
    }
    assert_eq!(sim.view().live_count(ELM), 10, "the elms are untouched");
}

#[test]
fn spreading_kudzu_takes_about_half_an_attempt_a_week() {
    // 1/3 · mean(rand(4)) = 0.5 attempts; with all 24 neighbours flowers, each attempt off its
    // own tile (24/25) succeeds the first time.
    let tables = tables();
    let mut taken = 0;
    for seed in 0..300 {
        let mut sim = park_with(tables.clone(), seed);
        let at = tile(60, 60);
        let k = plant(&mut sim, KUDZU_GROUND, at);
        set_life(&mut sim, k, 10, 50);
        for dy in -2..=2 {
            for dx in -2..=2 {
                if (dx, dy) != (0, 0) {
                    plant(&mut sim, BLUEBELL, at.offset(dx, dy).unwrap());
                }
            }
        }
        // Only the old kudzu acts: new kudzu is visited but is age 0.
        run_phase(&mut sim, Phase::A, KUDZU_GROUND);
        taken += sim.view().live_count(KUDZU_GROUND) - 1;
    }
    assert!((100..=190).contains(&taken), "{taken} in 300 weeks");
}

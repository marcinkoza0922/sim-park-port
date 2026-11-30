//! Pass B: tree growth (`plants.md` §3).

use super::*;

/// Runs pass B on a sapling until it grows (at most `weeks` times); the weeks it took.
fn weeks_to_grow(sim: &mut Sim, id: ObjectId, from: ObjectType, weeks: u32) -> Option<u32> {
    (1..=weeks).find(|_| {
        run_phase(sim, Phase::B, from);
        sim.view().object(id).unwrap().object_type != from
    })
}

#[test]
fn a_sapling_grows_once_old_and_healthy_enough_keeping_its_handle_and_age() {
    let mut sim = park(1);
    let id = plant(&mut sim, ELM_SAPLING, tile(10, 10));
    set_life(&mut sim, id, 40, 95);
    for _ in 0..60 {
        run_phase(&mut sim, Phase::B, ELM_SAPLING);
    }
    assert_eq!(type_at(&sim, tile(10, 10)), Some(ELM_SAPLING), "growth age 96");
    set_life(&mut sim, id, 40, 96);
    let weeks = weeks_to_grow(&mut sim, id, ELM_SAPLING, 200).expect("grows");
    assert!(weeks < 60, "1 in 6 a week: {weeks}");
    assert_eq!(type_at(&sim, tile(10, 10)), Some(ELM_POLE));
    assert_eq!(life(&sim, id), Individual { health: 100, age: 96 }, "the pole's max health");
    assert_eq!(sim.view().live_of_type(ELM_POLE).collect::<Vec<_>>(), [id]);
    assert!(sim.arrival_queue().is_empty(), "growing is not an arrival");
}

#[test]
fn growth_needs_health_above_max_minus_a_quarter() {
    let mut sim = park(1);
    let id = plant(&mut sim, ELM_SAPLING, tile(10, 10));
    // Max 40: needs more than 30.
    set_life(&mut sim, id, 30, 500);
    for _ in 0..100 {
        run_phase(&mut sim, Phase::B, ELM_SAPLING);
    }
    assert_eq!(type_at(&sim, tile(10, 10)), Some(ELM_SAPLING));
    assert_eq!(sim.state.rng, park(1).state.rng, "no roll when the conditions fail");
    set_life(&mut sim, id, 31, 500);
    assert!(weeks_to_grow(&mut sim, id, ELM_SAPLING, 200).is_some());
}

#[test]
fn growth_takes_one_in_six_weeks() {
    let mut sim = park(3);
    let ids: Vec<ObjectId> =
        (0..600).map(|i| plant(&mut sim, ELM_SAPLING, tile(i % 100, i / 100 * 3))).collect();
    for &id in &ids {
        set_life(&mut sim, id, 40, 100);
    }
    run_phase(&mut sim, Phase::B, ELM_SAPLING);
    let grown = sim.view().live_count(ELM_POLE);
    assert!((70..=130).contains(&grown), "{grown} of 600");
}

#[test]
fn a_tree_can_grow_twice_in_a_week_and_mature_trees_never_grow() {
    // An old sapling grows to a pole; the pole type drawn later in the same pass may grow on.
    let twice = (0..200).any(|seed| {
        let mut sim = park(seed);
        let id = plant(&mut sim, ELM_SAPLING, tile(10, 10));
        set_life(&mut sim, id, 40, 300);
        run_phase(&mut sim, Phase::B, ELM_SAPLING);
        run_phase(&mut sim, Phase::B, ELM_POLE);
        type_at(&sim, tile(10, 10)) == Some(ELM)
    });
    assert!(twice);
    let mut sim = park(1);
    let id = plant(&mut sim, ELM, tile(10, 10));
    set_life(&mut sim, id, 250, 5000);
    let rng = sim.state.rng;
    run_phase(&mut sim, Phase::B, ELM);
    assert_eq!((type_at(&sim, tile(10, 10)), sim.state.rng), (Some(ELM), rng));
}

#[test]
fn dead_saplings_do_not_grow() {
    let mut sim = park(1);
    let id = plant(&mut sim, ELM_SAPLING, tile(10, 10));
    with_world(&mut sim, |w| w.kill(id, crate::Removal::Died));
    sim.state.individuals.insert(id, Individual { health: 40, age: 500 });
    for _ in 0..100 {
        run_phase(&mut sim, Phase::B, ELM_SAPLING);
    }
    assert_eq!(type_at(&sim, tile(10, 10)), Some(ELM_SAPLING));
}

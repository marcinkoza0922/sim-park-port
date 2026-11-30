//! Pass D: aging and old-age death (`plants.md` §5).

use super::*;
use crate::{Event, Removal};

#[test]
fn live_plants_age_a_week_and_dead_ones_do_not() {
    let mut sim = park(1);
    let live = plant(&mut sim, BLUEBELL, tile(10, 10));
    let dead = plant(&mut sim, BLUEBELL, tile(12, 10));
    set_life(&mut sim, live, 10, 7);
    with_world(&mut sim, |w| w.kill(dead, Removal::Died));
    set_life(&mut sim, dead, 0, 7);
    run_phase(&mut sim, Phase::D, BLUEBELL);
    assert_eq!(life(&sim, live), Individual { health: 10, age: 8 });
    assert_eq!(life(&sim, dead).age, 7);
}

#[test]
fn old_age_kills_one_in_six_weeks_once_past_the_lifespan() {
    let mut sim = park(2);
    // Lifespan 520: at 519 → 520 nobody dies (it must be exceeded).
    let ids: Vec<ObjectId> =
        (0..600).map(|i| plant(&mut sim, BLUEBELL, tile(i % 100, i / 100 * 2))).collect();
    for &id in &ids {
        set_life(&mut sim, id, 10, 519);
    }
    let rng = sim.state.rng;
    run_phase(&mut sim, Phase::D, BLUEBELL);
    assert_eq!(sim.view().live_count(BLUEBELL), 600);
    assert_eq!(sim.state.rng, rng, "no roll until past the lifespan");
    run_phase(&mut sim, Phase::D, BLUEBELL);
    let died = 600 - sim.view().live_count(BLUEBELL);
    assert!((70..=130).contains(&died), "{died}");
    // They stay as dead plants (the bluebell has a dead image), health 0, not tallied.
    let dead: Vec<ObjectId> = ids.iter().copied().filter(|&id| is_dead(&sim, id)).collect();
    assert_eq!(dead.len(), died);
    assert!(dead.iter().all(|&id| life(&sim, id).health == 0));
    assert!(sim.tallies().next().is_none());
}

#[test]
fn kudzu_ages_and_is_removed_by_old_age() {
    let mut sim = park(3);
    let id = plant(&mut sim, KUDZU_GROUND, tile(10, 10));
    set_life(&mut sim, id, 10, 5200);
    let mut events = vec![];
    for _ in 0..100 {
        events.extend(with_world(&mut sim, |w| {
            Plants.species(w, Phase::D, KUDZU_GROUND);
            std::mem::take(&mut w.events)
        }));
        if sim.view().object(id).is_none() {
            break;
        }
    }
    assert!(sim.view().object(id).is_none(), "no dead image: removed");
    assert!(events.contains(&Event::Removed {
        id,
        object_type: KUDZU_GROUND,
        cause: Removal::Died
    }));
}

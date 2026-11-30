//! Dead plants: revival and removal in the first park-wide update (`plants.md` §6).

use super::*;
use crate::plants::dead::revival_range;
use crate::{Event, Removal};

/// `n` dead plants of a type in a fresh park.
fn dead_plants(object_type: ObjectType, n: i32, seed: u32) -> (Sim, Vec<ObjectId>) {
    let mut sim = park(seed);
    let ids: Vec<ObjectId> = (0..n)
        .map(|i| {
            let id = plant(&mut sim, object_type, tile(i % 100, i / 100 * 2));
            set_life(&mut sim, id, 1, 300);
            with_world(&mut sim, |w| w.kill(id, Removal::Died));
            id
        })
        .collect();
    (sim, ids)
}

#[test]
fn revival_odds_are_2_in_6_max_plus_1() {
    assert_eq!(revival_range(10), 61);
    assert_eq!(revival_range(250), 1501);
    // Bluebells (max 10): 2/61 revive a week, and 1/100 of the rest rot.
    let (mut sim, ids) = dead_plants(BLUEBELL, 3000, 4);
    run_park_wide(&mut sim);
    let revived: Vec<ObjectId> =
        ids.iter().copied().filter(|&id| sim.view().object(id).is_some_and(|o| !o.dead)).collect();
    let rotted = ids.iter().filter(|&&id| sim.view().object(id).is_none()).count();
    assert!((60..=140).contains(&revived.len()), "{} revived", revived.len());
    assert!((12..=50).contains(&rotted), "{rotted} rotted");
    // Revived: health ⌊max/2⌋, age 0, live again, not an arrival.
    for &id in &revived {
        assert_eq!(life(&sim, id), Individual { health: 5, age: 0 });
    }
    assert_eq!(sim.population(BLUEBELL), revived.len());
    assert_eq!(sim.arrival_queue(), []);
}

#[test]
fn dead_saplings_and_poles_never_rot() {
    for t in [ELM_SAPLING, ELM_POLE] {
        let (mut sim, ids) = dead_plants(t, 40, 6);
        for _ in 0..300 {
            run_park_wide(&mut sim);
        }
        assert!(ids.iter().all(|&id| sim.view().object(id).is_some()), "{t:?}");
        assert!(ids.iter().any(|&id| !is_dead(&sim, id)), "{t:?}: some revived");
    }
    // Mature trees rot.
    let (mut sim, ids) = dead_plants(ELM, 40, 6);
    for _ in 0..300 {
        run_park_wide(&mut sim);
    }
    assert!(ids.iter().any(|&id| sim.view().object(id).is_none()));
}

#[test]
fn a_plant_killed_by_another_subsystem_becomes_a_dead_plant_that_can_revive() {
    // As when an animal eats a flower to 0 or a fire kills it: the core's kill.
    let mut sim = park(8);
    let id = plant(&mut sim, BEARBERRY, tile(20, 20));
    let events = with_world(&mut sim, |w| {
        w.kill(id, Removal::Eaten);
        std::mem::take(&mut w.events)
    });
    assert_eq!(events, [Event::PlantDied { id, object_type: BEARBERRY }]);
    for _ in 0..2000 {
        run_park_wide(&mut sim);
        if !is_dead(&sim, id) {
            break;
        }
    }
    let o = sim.view().object(id);
    assert!(o.is_none_or(|o| !o.dead), "revived or rotted");
}

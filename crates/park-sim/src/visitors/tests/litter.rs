//! Litter, trash cans and Garbage (`visitors.md` §8).

use super::*;
use crate::tests::support::{BLUEBELL, ELM, ELM_SAPLING, GARBAGE, PACKED_EARTH, PATH, set_levels};
use crate::visitors::litter::{self, Ground, drop_litter, ground, protection};
use crate::{Event, Level, Removal};

fn ground_at(sim: &mut Sim, t: Tile) -> Ground {
    with_world(sim, |w| ground(w, t))
}

#[test]
fn what_lies_on_the_tile_decides_a_drop() {
    let mut sim = park();
    assert_eq!(ground_at(&mut sim, tile(1, 1)), Ground::Bare);
    let packed = put(&mut sim, PACKED_EARTH, tile(2, 1));
    let flower = put(&mut sim, BLUEBELL, tile(3, 1));
    // The elm sapling has no offspring type; the pole and the mature elm do.
    let sapling = put(&mut sim, ELM_SAPLING, tile(4, 1));
    put(&mut sim, ObjectType(2), tile(5, 1));
    put(&mut sim, ELM, tile(6, 1));
    put(&mut sim, GARBAGE, tile(7, 1));
    put(&mut sim, PATH, tile(8, 1));
    put(&mut sim, BENCH, tile(9, 1));
    put(&mut sim, TRASH_CAN, tile(10, 1));
    assert_eq!(ground_at(&mut sim, tile(2, 1)), Ground::Replace(packed));
    assert_eq!(ground_at(&mut sim, tile(3, 1)), Ground::Replace(flower));
    assert_eq!(ground_at(&mut sim, tile(4, 1)), Ground::Replace(sapling));
    for x in 5..=10 {
        assert_eq!(ground_at(&mut sim, tile(x, 1)), Ground::Refuse, "x = {x}");
    }
    // Dead or alive.
    let dead = put(&mut sim, ELM, tile(11, 1));
    sim.view_mut().edit_object(dead, |s| s.dead = true);
    assert_eq!(ground_at(&mut sim, tile(11, 1)), Ground::Refuse);
    let dead_flower = put(&mut sim, BLUEBELL, tile(12, 1));
    sim.view_mut().edit_object(dead_flower, |s| s.dead = true);
    assert_eq!(ground_at(&mut sim, tile(12, 1)), Ground::Replace(dead_flower));
}

#[test]
fn litter_replaces_a_flower_without_a_death() {
    let mut sim = park();
    let flower = put(&mut sim, BLUEBELL, tile(3, 3));
    let tallies = sim.state.tallies.clone();
    let events = with_world(&mut sim, |w| {
        drop_litter(w, tile(3, 3), &[]);
        std::mem::take(&mut w.events)
    });
    assert!(events.contains(&Event::Removed {
        id: flower,
        object_type: BLUEBELL,
        cause: Removal::Sim
    }));
    assert!(!events.iter().any(|e| matches!(e, Event::PlantDied { .. })));
    let garbage = sim.view().object_at(tile(3, 3)).unwrap();
    assert_eq!(sim.view().object(garbage).unwrap().object_type, GARBAGE);
    assert_eq!(sim.population(BLUEBELL), 0);
    assert_eq!(sim.state.tallies, tallies, "nothing recorded");
    assert!(!sim.is_occupied(tile(3, 3)), "a ground covering");
}

#[test]
fn a_refused_tile_makes_no_draw_and_an_allowed_one_draws_once() {
    let mut sim = park();
    put(&mut sim, PATH, tile(3, 3));
    let rng = sim.state.rng;
    with_world(&mut sim, |w| drop_litter(w, tile(3, 3), &[]));
    assert_eq!(sim.state.rng, rng);
    // Fully protected: still one draw, no garbage.
    with_world(&mut sim, |w| drop_litter(w, tile(9, 9), &[tile(10, 10)]));
    let mut once = rng;
    once.next_u15();
    assert_eq!(sim.state.rng, once);
    assert_eq!(sim.view().object_at(tile(9, 9)), None);
}

#[test]
fn trash_can_protection() {
    let at = tile(50, 50);
    assert_eq!(protection(at, &[]), 0);
    assert_eq!(protection(at, &[tile(57, 50)]), 1000, "d² = 49");
    assert_eq!(protection(at, &[tile(50, 50)]), 1000, "on the tile");
    assert_eq!(protection(at, &[tile(58, 50)]), 1000, "d² = 64: 64 000 / 64");
    assert_eq!(protection(at, &[tile(60, 50)]), 640, "d² = 100");
    assert_eq!(protection(at, &[tile(60, 50), tile(40, 50)]), 1000, "640 + 640, capped");
    assert_eq!(protection(at, &[tile(60, 54)]), 551, "d² = 116");
    assert_eq!(protection(at, &[tile(81, 50)]), 66, "d² = 961");
    assert_eq!(protection(at, &[tile(82, 50)]), 0, "d² = 1024: too far");
    assert_eq!(protection(at, &[tile(70, 50), tile(30, 50)]), 320);
}

#[test]
fn visitors_litter_about_twice_in_a_hundred_weeks() {
    let mut sim = park_seeded(13);

    for i in 0..500 {
        visitor(&mut sim, tile(10 + i % 100, 10 + i / 100 * 20), Dir::Se);
    }
    let ages = std::collections::BTreeMap::new();
    let mut garbage = 0;
    for _ in 0..4 {
        let before = sim.view().live_count(GARBAGE);
        let aged = with_world(&mut sim, |w| litter::week(w, &ages));
        assert_eq!(aged.len(), 500);
        garbage += sim.view().live_count(GARBAGE) - before;
    }
    // 2000 visitor-weeks at 2 %: about 40 tries (a few on tiles already littered).
    assert!((20..60).contains(&garbage), "{garbage} drops");
}

#[test]
fn a_can_nearby_keeps_the_park_clean() {
    let mut sim = park_seeded(13);
    put(&mut sim, TRASH_CAN, tile(14, 14));
    for i in 0..30 {
        visitor(&mut sim, tile(10 + i % 6, 10 + i / 6), Dir::Se);
    }
    for _ in 0..200 {
        with_world(&mut sim, |w| litter::week(w, &std::collections::BTreeMap::new()));
    }
    assert_eq!(sim.view().live_count(GARBAGE), 0);
}

#[test]
fn litter_lands_on_water_under_a_visitor_too() {
    let mut sim = park();
    set_levels(&mut sim, &[(tile(5, 5), Level::Shallow)]);
    with_world(&mut sim, |w| drop_litter(w, tile(5, 5), &[]));
    let id = sim.view().object_at(tile(5, 5)).unwrap();
    assert_eq!(sim.view().object(id).unwrap().object_type, GARBAGE);
}

#[test]
fn garbage_regains_its_vigor_weekly_up_to_its_max() {
    let mut sim = park();
    let g = put(&mut sim, GARBAGE, tile(5, 5));
    // The test record: vigor 3, max health 10.
    sim.state.individuals.get_mut(&g).unwrap().health = 1;
    with_world(&mut sim, litter::regain);
    assert_eq!(sim.individual(g).unwrap().health, 4);
    for _ in 0..5 {
        with_world(&mut sim, litter::regain);
    }
    assert_eq!(sim.individual(g).unwrap().health, 10);
    assert_eq!(sim.individual(g).unwrap().age, 0, "Garbage doesn't age");
}

#[test]
fn garbage_regains_in_the_weekly_pass() {
    let mut sim = park();
    let g = put(&mut sim, GARBAGE, tile(5, 5));
    sim.state.individuals.get_mut(&g).unwrap().health = 2;
    week(&mut sim);
    assert_eq!(sim.individual(g).unwrap().health, 5);
}

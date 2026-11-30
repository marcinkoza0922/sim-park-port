//! Pass C: seeding (`plants.md` §4).

use park_formats::object_table::Category;

use super::*;
use crate::plants::seeding::{Landing, landing, radius};
use crate::{Event, Level, Removal};

/// December, week 0: the elms' breeding month.
const DECEMBER: u32 = 44;

/// A park in December; the seeds of `parent`'s type after `weeks` pass-C runs.
fn seeds_around(parent_type: ObjectType, seeds: u32, weeks: u32) -> (Sim, Tile, Vec<Tile>) {
    let mut sim = park(seeds);
    sim.view_mut().calendar.step = DECEMBER;
    let at = tile(60, 60);
    let parent = plant(&mut sim, parent_type, at);
    let max = sim.tables().record(parent_type).unwrap().common.max_health;
    set_life(&mut sim, parent, max, 30);
    for _ in 0..weeks {
        run_phase(&mut sim, Phase::C, parent_type);
    }
    let offspring: Vec<Tile> =
        sim.view().objects().filter(|&(id, _)| id != parent).map(|(_, o)| o.anchor).collect();
    (sim, at, offspring)
}

fn reach(from: Tile, to: Tile) -> i32 {
    (to.x() - from.x()).abs().max((to.y() - from.y()).abs())
}

#[test]
fn seed_radius_by_category() {
    assert_eq!(radius(Category::Tree), 5);
    assert_eq!(radius(Category::Shrub), 7);
    assert_eq!(radius(Category::GrassOrFlower), 3);
}

#[test]
fn shrubs_flowers_and_trees_seed_within_their_radius() {
    for (parent, child, r) in
        [(BEARBERRY, BEARBERRY, 7), (BLUEBELL, BLUEBELL, 3), (ELM, ELM_SAPLING, 5)]
    {
        let (sim, at, seeds) = seeds_around(parent, 11, 1);
        assert!(!seeds.is_empty(), "{parent:?}");
        let far = seeds.iter().map(|&t| reach(at, t)).max().unwrap();
        assert!(far <= r, "{parent:?}: {far}");
        // Seeds of a shrub or flower are visited later in the same pass but are too young.
        let (sim2, ..) = seeds_around(parent, 11, 3);
        for (_, o) in sim2.view().objects() {
            assert!(o.object_type == parent || o.object_type == child);
        }
        for t in seeds {
            let id = sim.view().object_at(t).unwrap();
            assert_eq!(sim.view().object(id).unwrap().object_type, child);
            let max = sim.tables().record(child).unwrap().common.max_health;
            assert_eq!(life(&sim, id), Individual { health: max, age: 0 });
        }
    }
    // Over many weeks the farthest seed reaches the full radius.
    let (_, at, seeds) = seeds_around(BEARBERRY, 3, 30);
    assert_eq!(seeds.iter().map(|&t| reach(at, t)).max(), Some(7));
}

#[test]
fn seeds_count_as_arrivals() {
    let mut sim = park(11);
    sim.view_mut().calendar.step = DECEMBER;
    let elm = plant(&mut sim, ELM, tile(60, 60));
    set_life(&mut sim, elm, 250, 30);
    let events = with_world(&mut sim, |w| {
        for _ in 0..5 {
            Plants.species(w, Phase::C, ELM);
        }
        std::mem::take(&mut w.events)
    });
    assert!(events.iter().any(|e| matches!(e, Event::Spawned { object_type: ELM_SAPLING, .. })));
    assert_eq!(sim.arrival_queue(), [SQUIRREL], "the sapling attracts the squirrel");
}

#[test]
fn young_weak_and_saplings_make_no_seeds() {
    let mut sim = park(1);
    let young = plant(&mut sim, BLUEBELL, tile(10, 10));
    let weak = plant(&mut sim, BEARBERRY, tile(40, 40));
    let sapling = plant(&mut sim, ELM_SAPLING, tile(80, 80));
    set_life(&mut sim, young, 10, 23);
    set_life(&mut sim, weak, 6, 100); // max 30: needs 7
    set_life(&mut sim, sapling, 40, 500);
    for _ in 0..50 {
        for t in [BLUEBELL, BEARBERRY, ELM_SAPLING] {
            run_phase(&mut sim, Phase::C, t);
        }
    }
    assert_eq!(sim.view().objects().count(), 3);
    set_life(&mut sim, young, 10, 24);
    set_life(&mut sim, weak, 7, 100);
    for _ in 0..10 {
        for t in [BLUEBELL, BEARBERRY] {
            run_phase(&mut sim, Phase::C, t);
        }
    }
    assert!(sim.view().live_count(BLUEBELL) > 1 && sim.view().live_count(BEARBERRY) > 1);
}

#[test]
fn alternate_breeding_skips_every_second_individual() {
    // The first individual is too young, the second is skipped: no seeds ever, and no draws.
    let mut sim = park(1);
    let first = plant(&mut sim, BEARBERRY, tile(10, 10));
    let second = plant(&mut sim, BEARBERRY, tile(60, 60));
    set_life(&mut sim, first, 30, 0);
    set_life(&mut sim, second, 30, 100);
    for _ in 0..40 {
        run_phase(&mut sim, Phase::C, BEARBERRY);
    }
    assert_eq!(sim.view().objects().count(), 2);
    // Without alternate breeding the second seeds.
    let mut sim = park(1);
    let first = plant(&mut sim, JUNIPER_SHRUB, tile(10, 10));
    let second = plant(&mut sim, JUNIPER_SHRUB, tile(60, 60));
    set_life(&mut sim, first, 20, 0);
    set_life(&mut sim, second, 20, 100);
    for _ in 0..10 {
        run_phase(&mut sim, Phase::C, JUNIPER_SHRUB);
    }
    assert!(sim.view().objects().count() > 2);
}

/// Seeds from 1600 mature elms (brood 1: 0–2 seeds each, mean 1) in one pass C at `step`.
fn elm_seeds(step: u32) -> usize {
    let mut b = builder();
    let elm = Spec { brood: 1, alternate: 0, offspring: 1, breeding: 0x800, ..Spec::new(TREE) };
    b.natural(3, "American Elm", elm);
    let mut sim = park_with(b.build(), 5);
    sim.view_mut().calendar.step = step;
    // Rows six tiles apart: a seed is lost only on its own row.
    let ids: Vec<ObjectId> =
        (0..1600).map(|i| plant(&mut sim, ELM, tile(i % 80, i / 80 * 6))).collect();
    for &id in &ids {
        set_life(&mut sim, id, 10, 100);
    }
    run_phase(&mut sim, Phase::C, ELM);
    sim.view().objects().count() - ids.len()
}

#[test]
fn breeding_odds_are_7_in_8_in_season_and_1_in_88_out_of_it() {
    // 1600 · 7/8 = 1400 seeding, about 10/11 of their seeds off their own row.
    let born = elm_seeds(DECEMBER);
    assert!((1100..=1450).contains(&born), "{born}");
    // May: 1600 / 88 ≈ 18 seeding.
    let born = elm_seeds(crate::START_STEP);
    assert!((3..=45).contains(&born), "{born}");
}

#[test]
fn landing_rules() {
    let mut sim = park(1);
    let free = tile(1, 1);
    let at = |sim: &mut Sim, t| with_world(sim, |w| landing(w, t));
    assert_eq!(at(&mut sim, free), Landing::Free);
    let charred = plant(&mut sim, CHARRED, tile(2, 1));
    assert_eq!(at(&mut sim, tile(2, 1)), Landing::Replace(charred), "Charred Ground, alive");
    plant(&mut sim, BLUEBELL, tile(3, 1));
    plant(&mut sim, PATH, tile(4, 1));
    plant(&mut sim, KUDZU_GROUND, tile(5, 1));
    for x in [3, 4, 5] {
        assert_eq!(at(&mut sim, tile(x, 1)), Landing::Lost, "live object at x {x}");
    }
    let dead = |sim: &mut Sim, t: ObjectType, x| {
        let id = plant(sim, t, tile(x, 2));
        with_world(sim, |w| w.kill(id, Removal::Died));
        assert!(is_dead(sim, id));
        id
    };
    let flower = dead(&mut sim, BLUEBELL, 1);
    let shrub = dead(&mut sim, BEARBERRY, 2);
    let sapling = dead(&mut sim, ELM_SAPLING, 3);
    dead(&mut sim, PALM_SAPLING, 4);
    dead(&mut sim, ELM_POLE, 5);
    dead(&mut sim, ELM, 6);
    assert_eq!(at(&mut sim, tile(1, 2)), Landing::Replace(flower));
    assert_eq!(at(&mut sim, tile(2, 2)), Landing::Replace(shrub));
    assert_eq!(at(&mut sim, tile(3, 2)), Landing::Replace(sapling), "offspring 0");
    for x in [4, 5, 6] {
        assert_eq!(at(&mut sim, tile(x, 2)), Landing::Lost, "dead tree at x {x}");
    }
}

#[test]
fn seeds_replace_dead_flowers_and_respect_terrain() {
    // A flower ringed by dead flowers: seeds replace them, never the bench's tile.
    let mut sim = park(21);
    let at = tile(60, 60);
    let parent = plant(&mut sim, BLUEBELL, at);
    set_life(&mut sim, parent, 10, 40);
    let mut dead = vec![];
    for dy in -3..=3 {
        for dx in -3..=3 {
            let t = at.offset(dx, dy).unwrap();
            if (dx, dy) == (0, 0) {
                continue;
            }
            if (dx, dy) == (1, 0) {
                plant(&mut sim, BENCH, t);
                continue;
            }
            let id = plant(&mut sim, BLUEBELL, t);
            with_world(&mut sim, |w| w.kill(id, Removal::Died));
            dead.push(id);
        }
    }
    for _ in 0..20 {
        run_phase(&mut sim, Phase::C, BLUEBELL);
    }
    let replaced = dead.iter().filter(|&&id| sim.view().object(id).is_none()).count();
    assert!(replaced > 5, "{replaced}");
    assert_eq!(type_at(&sim, tile(61, 60)), Some(BENCH));
    // A cattail on a shallow strip seeds only onto shallow water.
    let mut sim = park(22);
    for x in 50..=70 {
        set_level(&mut sim, tile(x, 60), Level::Shallow);
    }
    let cattail = plant(&mut sim, CATTAIL, tile(60, 60));
    set_life(&mut sim, cattail, 30, 40);
    for _ in 0..10 {
        run_phase(&mut sim, Phase::C, CATTAIL);
    }
    assert!(sim.view().live_count(CATTAIL) > 1);
    for id in sim.view().of_type(CATTAIL) {
        assert_eq!(sim.view().object(id).unwrap().anchor.y(), 60);
    }
}

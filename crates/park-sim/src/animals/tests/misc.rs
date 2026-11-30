//! Jumping fish spawning, the microphone facts, saving, and whole-sim runs.

use super::support::*;
use crate::animals::census::FoodCensus;
use crate::animals::{Animals, animal_report, fish, food_types_present};
use crate::command::{Command, Event};
use crate::money::Difficulty;
use crate::object::ObjectId;
use crate::save::{Reader, Writer};
use crate::session::ViewRect;
use crate::subsystem::Subsystem;
use crate::tile::{Dir, Level};
use crate::{Climate, Sim};

#[test]
fn pixel_to_tile_follows_r2() {
    let at = |px, py| fish::pixel_to_tile((10, 20), px, py).map(|t| (t.x(), t.y()));
    assert_eq!(at(0, 0), Some((10, 20)), "the origin tile's centre is pixel (0, 0)");
    assert_eq!(at(40, 21), Some((11, 20)));
    assert_eq!(at(0, 42), Some((11, 21)), "straight down");
    assert_eq!(at(80, 0), Some((11, 19)), "right: +x, −y");
    assert_eq!(fish::pixel_to_tile((0, 0), 80, 0), None, "y −1 is off the map");
}

#[test]
fn fish_jump_only_on_deep_water_in_the_view() {
    let mut park = Park::new();
    let before = park.state.rng;
    fish::spawn(&mut park.world());
    assert_eq!(park.state.rng, before, "no view rectangle: no draws");

    for x in 0..30 {
        for y in 0..30 {
            park.set_level(tile(x, y), if y < 5 { Level::Land } else { Level::Deep });
        }
    }
    park.state.session.view_rect = Some(ViewRect { origin: (0, 0), width: 640, height: 480 });
    let mut total = 0;
    for _ in 0..30 {
        let mut world = park.world();
        fish::spawn(&mut world);
        let spawned: Vec<_> = world
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Spawned { id, object_type } => Some((*id, *object_type)),
                _ => None,
            })
            .collect();
        assert!(spawned.len() <= 3);
        for (id, t) in spawned {
            assert!(t == FISH_A || t == FISH_B);
            let c = park.creature(id);
            assert_eq!(park.state.view.level(c.tile), Level::Deep);
            assert!(c.tile.x() < 20 && c.tile.y() < 12, "inside the view: {:?}", c.tile);
            assert!(matches!(c.motion, crate::Motion::Walking(Dir::Ne | Dir::Nw)));
            total += 1;
        }
    }
    assert!(total > 10, "{total}");
}

#[test]
fn microphone_facts() {
    let mut park = Park::new();
    park.animal(DEER, tile(1, 1), Dir::Se);
    park.animal(MOUSE, tile(2, 1), Dir::Se);
    park.animal(BEAR, tile(3, 1), Dir::Se);
    let wolf = park.animal(WOLF, tile(4, 1), Dir::Se);
    // The wolf eats browsing deer and small mammals: deer and mouse, not the bear.
    assert_eq!(food_types_present(&park.tables, &park.state.view, WOLF), 2);
    park.set_health(wolf, 36);
    let report = animal_report(&park.tables, &park.state, wolf).unwrap();
    assert_eq!(report.report_type, WOLF);
    assert!(report.available && report.content);
    assert_eq!(report.food_types, 2);
    assert_eq!(u32::from(report.voice), wolf.0 & 1);
    park.set_health(wolf, 35);
    assert!(!animal_report(&park.tables, &park.state, wolf).unwrap().content);
    // A water form reports as its land form; a jumping fish has no card.
    let duck = park.animal(MALLARD_WATER, tile(5, 1), Dir::Ne);
    assert_eq!(animal_report(&park.tables, &park.state, duck).unwrap().report_type, MALLARD);
    let fish = park.animal(FISH_A, tile(6, 1), Dir::Ne);
    assert!(!animal_report(&park.tables, &park.state, fish).unwrap().available);
    let grass = park.fixed(GRASS, tile(7, 1));
    assert_eq!(animal_report(&park.tables, &park.state, grass), None);
}

#[test]
fn the_section_round_trips_and_refuses_bad_targets() {
    let mut park = Park::new();
    park.fixed(GRASS, tile(3, 3));
    park.animal(DEER, tile(4, 4), Dir::Se);
    let mut animals = Animals::default();
    animals.targets.insert(ObjectId(7), tile(1, 2));
    animals.targets.insert(ObjectId(9), tile(127, 0));
    animals.census = FoodCensus::take(&park.world());
    let mut out = Writer::new();
    animals.save(&mut out);
    let bytes = out.into_bytes();
    let mut back = Animals::default();
    let mut input = Reader::new(&bytes);
    back.load(&mut input).unwrap();
    assert!(input.is_empty());
    assert_eq!(back, animals);

    let mut bad = Writer::new();
    bad.u32(1);
    bad.u32(7);
    bad.u8(200);
    bad.u8(0);
    let bytes = bad.into_bytes();
    assert!(Animals::default().load(&mut Reader::new(&bytes)).is_err());
}

fn sim_park() -> Sim {
    let mut sim = Sim::new(tables(), 3);
    sim.apply(Command::NewPark {
        name: "Zoo".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::ContinentalWarm,
    });
    for x in 30..50 {
        for y in 30..50 {
            if (x + y) % 2 == 0 {
                sim.apply(Command::Place { object_type: GRASS, tile: tile(x, y) });
            }
        }
    }
    for i in 0..6 {
        sim.apply(Command::Place { object_type: DEER, tile: tile(35 + i, 40) });
    }
    sim.apply(Command::Place { object_type: WOLF, tile: tile(45, 45) });
    sim.apply(Command::Place { object_type: HAWK, tile: tile(40, 40) });
    sim
}

#[test]
fn a_park_with_animals_is_deterministic_and_survives_save_and_open() {
    let mut a = sim_park();
    let mut b = sim_park();
    for _ in 0..40 * 30 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.state_hash(), b.state_hash());
    let deer: Vec<_> = a.view().of_type(DEER).filter_map(|id| a.view().creature(id)).collect();
    assert!(deer.iter().any(|c| c.tile.y() != 40), "the deer walked");
    // Park > Open of a save made now continues exactly as the original (the park state; Open
    // restarts the session's idle and park-age stamps).
    let mut c = a.clone();
    c.open(&a.save()).unwrap();
    assert_eq!(c.save(), a.save());
    let mut grazed = false;
    for _ in 0..40 * 30 {
        a.tick();
        c.tick();
        grazed |= a.tally(GRASS).running(crate::Cause::Predation) > 0.0;
    }
    assert_eq!(c.save(), a.save());
    assert!(grazed, "the deer ate grass");
}

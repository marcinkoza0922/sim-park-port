//! The sim's rules over the player's object table. Skipped when no game directory is found
//! (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_formats::object_table::Category;
use park_sim::{
    Climate, Command, Difficulty, Event, Level, Money, ObjectType, RangerClass, Rating, Sim,
    Tables, Terrain, Tile,
};

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

macro_rules! require_data {
    () => {
        match load() {
            Some(tables) => tables,
            None => {
                eprintln!("skipped: no SimPark files found");
                return;
            }
        }
    };
}

#[expect(clippy::panic, reason = "test helper: a missing name is a test failure")]
fn by_name(tables: &Tables, name: &str) -> ObjectType {
    let record = tables.objects.records().iter().find(|r| r.name == name);
    ObjectType(record.unwrap_or_else(|| panic!("no {name}")).id)
}

fn park(tables: Tables, climate: Climate) -> Sim {
    let mut sim = Sim::new(tables, 11);
    sim.apply(Command::NewPark { name: "Data".into(), difficulty: Difficulty::Easy, climate });
    sim
}

#[test]
fn every_category_shows_its_cards() {
    let tables = require_data!();
    let mut sim = park(tables.clone(), Climate::Maritime);
    let counts = |sim: &Sim| Category::ALL.map(|c| sim.cards(c).len());
    // Trees (19 + Sycamore), shrubs, flowers, mammals, birds and reptiles without the water
    // forms; People Stuff without the three gated cards.
    assert_eq!(counts(&sim), [20, 19, 24, 16, 29, 25, 15]);
    sim.view_mut().ranger_class = RangerClass::Elk;
    assert_eq!(counts(&sim)[3], 19);
    let mut shown = 0;
    for category in Category::ALL {
        let cards = sim.cards(category);
        assert!(cards.len() <= 29, "{category:?}");
        for card in &cards {
            assert!(tables.art(card.object_type).card, "{card:?}");
            let record = tables.record(card.object_type).unwrap();
            assert_eq!(record.category, category);
            assert_eq!(card.price, Money(i32::from(record.price())));
        }
        if category != Category::PeopleStuff {
            let names: Vec<&[u8]> = cards
                .iter()
                .map(|c| tables.record(c.object_type).unwrap().name.as_bytes())
                .collect();
            // Sorted except the category's last type in table order, which stays at the end
            // (`objects.md`, Sort quirk).
            let (last, head) = names.split_last().unwrap();
            assert!(head.is_sorted(), "{category:?} {names:?}");
            let expected_last = match category {
                Category::Tree => "Sycamore",
                Category::Shrub => "Winterberry",
                Category::GrassOrFlower => "Violet",
                Category::Mammal => "Wolf",
                Category::Bird => "Woodpecker",
                _ => "Snapping Turtle",
            };
            assert_eq!(*last, expected_last.as_bytes(), "{category:?}");
        }
        shown += cards.len();
    }
    let with_card = tables.art.values().filter(|a| a.card).count();
    assert_eq!(shown, with_card, "every card picture is a card at Elk class");
}

#[test]
fn tropical_ratings_follow_r4_formula() {
    let tables = require_data!();
    let sim = park(tables.clone(), Climate::Tropical);
    assert_eq!(sim.rating(by_name(&tables, "Iguana")), Some(Rating::Good));
    // Black Spruce (cold limit 0, wet rainfall): p = 510, and there is no upper bound, so it
    // is good (R12 corrected R4's verify item 11; seen green in the running game), and fair
    // in Semi-Arid (moderate rainfall, which a wet plant tolerates only on moist ground).
    assert_eq!(sim.rating(by_name(&tables, "Black Spruce")), Some(Rating::Good));
    let semi_arid = park(tables.clone(), Climate::SemiArid);
    assert_eq!(semi_arid.rating(by_name(&tables, "Black Spruce")), Some(Rating::Fair));
    let cards = sim.cards(Category::ReptileOrAmphibian);
    let iguana = cards.iter().find(|c| c.object_type == by_name(&tables, "Iguana")).unwrap();
    assert_eq!(iguana.rating, Rating::Good);
}

/// A map with land (y < 40), shallow (40 ≤ y < 80) and deep water (y ≥ 80) bands.
fn banded(sim: &mut Sim) {
    for t in Tile::all() {
        let level = match t.y() {
            ..40 => Level::Land,
            40..80 => Level::Shallow,
            _ => Level::Deep,
        };
        sim.view_mut()
            .set_terrain(t, Terrain { level, moist: level.is_water(), ..Terrain::default() });
    }
}

#[test]
fn every_buyable_card_can_be_placed_somewhere() {
    let tables = require_data!();
    let mut sim = park(tables.clone(), Climate::Maritime);
    sim.view_mut().ranger_class = RangerClass::Elk;
    sim.apply(Command::Cheat("WARBUCKS".into()));
    banded(&mut sim);
    // Spread placements 5 tiles apart so footprints never overlap.
    let mut next = [(4, 4), (4, 44), (4, 84)];
    let water = by_name(&tables, "Water");
    for category in Category::ALL {
        for card in sim.cards(category) {
            if card.object_type == water {
                continue;
            }
            let record = tables.record(card.object_type).unwrap();
            let band = [Level::Land, Level::Shallow, Level::Deep]
                .iter()
                .position(|l| record.accepts_terrain(l.mask_bit()))
                .or_else(|| {
                    // Water-form species: the card's own mask may miss, the water form's not.
                    let n = record.body.natural()?.offspring;
                    let form = tables.objects.resolve(n)?;
                    [Level::Land, Level::Shallow, Level::Deep]
                        .iter()
                        .position(|l| form.accepts_terrain(l.mask_bit()))
                })
                .unwrap_or_else(|| panic!("{} fits nowhere", record.name));
            let (x, y) = next[band];
            next[band] = if x + 5 < 124 { (x + 5, y) } else { (4, y + 5) };
            let tile = Tile::new(x, y).unwrap();
            let events = sim.apply(Command::Place { object_type: card.object_type, tile });
            assert!(
                events.iter().any(|e| matches!(e, Event::Placed { .. })),
                "{}: {events:?}",
                record.name
            );
        }
    }
}

#[test]
fn real_types_place_as_r4_describes() {
    let tables = require_data!();
    let mut sim = park(tables.clone(), Climate::ContinentalWarm);
    banded(&mut sim);
    let name_of = |events: &[Event]| {
        events.iter().find_map(|e| match e {
            Event::Placed { object_type, .. } => {
                Some(tables.record(*object_type).unwrap().name.clone())
            }
            _ => None,
        })
    };
    let at = |x, y| Tile::new(x, y).unwrap();
    let elm = by_name(&tables, "American Elm");
    let ev = sim.apply(Command::Place { object_type: elm, tile: at(10, 10) });
    assert_eq!(name_of(&ev).as_deref(), Some("Am Elm (sap)"));
    assert_eq!(sim.view().money, Money(15_000 - 50));
    assert_eq!(sim.arrival_queue(), [by_name(&tables, "Tree Squirrel")]);
    let ev = sim.apply(Command::Place { object_type: elm, tile: at(10, 50) });
    assert!(ev.iter().any(|e| matches!(e, Event::Refused { .. })), "{ev:?}");
    let duck = by_name(&tables, "Mallard Duck");
    let ev = sim.apply(Command::Place { object_type: duck, tile: at(10, 90) });
    assert_eq!(name_of(&ev).as_deref(), Some("Mallard (water)"));
    let ev = sim.apply(Command::Place { object_type: duck, tile: at(12, 10) });
    assert_eq!(name_of(&ev).as_deref(), Some("Mallard Duck"));
    // Swingset: 2 × 2 with its entrance just outside; a path there joins it.
    let swing = by_name(&tables, "Swingset");
    let ev = sim.apply(Command::Place { object_type: swing, tile: at(20, 20) });
    let Some(Event::Placed { id, .. }) = ev.first() else { panic!("{ev:?}") };
    let entrance = sim.entrance(*id).unwrap();
    let path = by_name(&tables, "Dirt Path");
    let ev = sim.apply(Command::Place { object_type: path, tile: entrance });
    let Some(Event::Placed { id: path_id, .. }) = ev.first() else { panic!("{ev:?}") };
    assert_ne!(sim.view().object(*path_id).unwrap().joins, 0);
}

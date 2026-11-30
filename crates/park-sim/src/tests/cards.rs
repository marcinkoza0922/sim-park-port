//! Card availability, order, price and rating; the cheats (`objects.md`, `interface.md`).

use park_formats::object_table::Category;

use super::support::*;
use crate::{
    CHEAT_MONEY, Climate, Command, Event, MERRY_GO_ROUND, Money, ObjectType, RANGER_AWARD,
    RIZZO_AWARD, RangerClass, Rating,
};

fn types(cards: &[crate::Card]) -> Vec<ObjectType> {
    cards.iter().map(|c| c.object_type).collect()
}

#[test]
fn natural_cards_sort_by_name_people_stuff_keeps_table_order() {
    let sim = park();
    assert_eq!(types(&sim.cards(Category::GrassOrFlower)), [BLUEBELL, CATTAIL, LILY]);
    assert_eq!(types(&sim.cards(Category::Mammal)), [DEER, SQUIRREL]);
    assert_eq!(types(&sim.cards(Category::Tree)), [ELM], "stages without a card are absent");
    assert_eq!(types(&sim.cards(Category::Bird)), [MALLARD], "no card for water forms");
    // Skink class: no awards, no Merry-Go-Round.
    assert_eq!(
        types(&sim.cards(Category::PeopleStuff)),
        [PATH, PACKED_EARTH, WATER, SWINGSET, BENCH]
    );
    let bench = sim.cards(Category::PeopleStuff)[4].clone();
    assert_eq!(
        (bench.price, bench.rating, bench.category),
        (Money(100), Rating::Good, Category::PeopleStuff)
    );
}

#[test]
fn the_sort_leaves_the_last_type_at_the_end() {
    // Table order: Sycamore's record comes last, so it stays after White Pine (`objects.md`,
    // Sort quirk). Types without a card aren't in the list, so they never take its place.
    let mut b = TableBuilder::default();
    let tree = || Natural::new(TREE, LAND, 50);
    b.natural(10, "White Pine", tree(), true)
        .natural(11, "American Elm", tree(), true)
        .natural(12, "Magnolia", tree(), true)
        .natural(13, "Sycamore", tree(), true)
        .natural(14, "Cardless", tree(), false)
        .structure(20, 0, "Swingset", LAND, 100, 2, 1, (0, 1), true)
        .structure(21, 0, "Bench", LAND, 100, 0, 1, (1, 0), true);
    let sim = park_with(b.build());
    let names = |category| {
        sim.cards(category)
            .iter()
            .map(|c| sim.tables().record(c.object_type).unwrap().name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(Category::Tree), ["American Elm", "Magnolia", "White Pine", "Sycamore"]);
    assert_eq!(names(Category::PeopleStuff), ["Swingset", "Bench"], "table order");
}

#[test]
fn merrymerry_lasts_until_the_next_park_unless_wolf() {
    let mut sim = park();
    sim.apply(Command::Cheat("MERRYMERRY".into()));
    assert!(sim.is_available(MERRY_GO_ROUND));
    let new_park = |sim: &mut crate::Sim| {
        sim.apply(Command::NewPark {
            name: "Next".into(),
            difficulty: crate::Difficulty::Easy,
            climate: Climate::Maritime,
        });
    };
    new_park(&mut sim);
    assert!(!sim.merry_cheat() && !sim.is_available(MERRY_GO_ROUND), "Park > New");
    // Opening a park loses it too; the saved class decides.
    sim.apply(Command::Cheat("MERRYMERRY".into()));
    let skink = sim.save();
    sim.view_mut().ranger_class = RangerClass::Wolf;
    let wolf = sim.save();
    sim.open(&skink).unwrap();
    assert!(!sim.is_available(MERRY_GO_ROUND), "Open, Skink");
    sim.apply(Command::Cheat("MERRYMERRY".into()));
    sim.open(&wolf).unwrap();
    assert!(!sim.merry_cheat() && sim.is_available(MERRY_GO_ROUND), "Open, Wolf");
    assert_eq!(sim.view().ranger_class, RangerClass::Wolf, "the class is saved");
    // Park > New starts at Skink again.
    new_park(&mut sim);
    assert_eq!(sim.view().ranger_class, RangerClass::Skink);
}

#[test]
fn ranger_class_unlocks_the_gated_cards() {
    let mut sim = park();
    let unlocked =
        |sim: &crate::Sim| [RIZZO_AWARD, RANGER_AWARD, MERRY_GO_ROUND].map(|t| sim.is_available(t));
    assert_eq!(unlocked(&sim), [false, false, false]);
    for (class, expected) in [
        (RangerClass::Duck, [true, false, false]),
        (RangerClass::Owl, [true, true, false]),
        (RangerClass::Wolf, [true, true, true]),
        (RangerClass::Elk, [true, true, true]),
    ] {
        sim.view_mut().ranger_class = class;
        assert_eq!(unlocked(&sim), expected, "{class:?}");
    }
    let people = types(&sim.cards(Category::PeopleStuff));
    assert_eq!(
        people,
        [PATH, PACKED_EARTH, WATER, SWINGSET, MERRY_GO_ROUND, BENCH, RANGER_AWARD, RIZZO_AWARD]
    );
}

#[test]
fn cheats() {
    let mut sim = park();
    let ev = sim.apply(Command::Cheat("merrymerry".into()));
    assert_eq!(ev, [Event::Cheat("MERRYMERRY".into())]);
    assert!(sim.is_available(MERRY_GO_ROUND) && sim.merry_cheat());
    assert_eq!(sim.price(MERRY_GO_ROUND), Money(200));
    placed_id(&place(&mut sim, MERRY_GO_ROUND, tile(20, 20)));
    let ev = sim.apply(Command::Cheat("WARBUCKS".into()));
    assert_eq!(ev, [Event::Cheat("WARBUCKS".into()), Event::MoneyChanged(CHEAT_MONEY)]);
    assert_eq!(sim.view().budget.people_stuff, Money(200), "lines untouched");
    // From above 100,000 too: set, not added.
    sim.view_mut().money = Money(250_000);
    sim.apply(Command::Cheat("WARBUCKS".into()));
    assert_eq!(sim.view().money, CHEAT_MONEY);
    assert!(!sim.view().beauregard);
    sim.apply(Command::Cheat("BEAUREGARD".into()));
    assert!(sim.view().beauregard);
    sim.apply(Command::Cheat("BEAUREGARD".into()));
    assert!(!sim.view().beauregard);
    assert!(sim.apply(Command::Cheat("XYZZY".into())).is_empty(), "not a cheat word");
}

#[test]
fn ratings_follow_the_cold_limit_and_rainfall() {
    // Tropical: L 115, H 143, wet. p = ⌊100 (143 − c) / 28⌋.
    let mut b = TableBuilder::default();
    let n = |category, cold, rain| Natural { cold, rain, ..Natural::new(category, LAND, 15) };
    b.natural(1, "Hot lizard", n(REPTILE, 110, 1), true) // p = 117, animal: rain ignored
        .natural(2, "Cold lizard", n(REPTILE, 130, 1), true) // p = 46
        .natural(3, "Mid lizard", n(REPTILE, 125, 1), true) // p = 64
        .natural(4, "Wet flower", n(FLOWER, 0, 4), true) // tolerates wet, p > 95
        .natural(5, "Damp flower", n(FLOWER, 0, 2), true) // never wet: classes >> 1 miss
        .natural(6, "Moderate flower", n(FLOWER, 0, 2), true)
        .natural(7, "Cold moderate flower", n(FLOWER, 120, 2), true)
        .natural(8, "Very cold", n(MAMMAL, 200, 7), true); // c above H: p < 0
    let mut sim = park_with(b.build());
    sim.view_mut().climate = Climate::Tropical;
    let rating = |n| sim.rating(ObjectType(n)).unwrap();
    assert_eq!(rating(1), Rating::Good);
    assert_eq!(rating(2), Rating::Poor);
    assert_eq!(rating(3), Rating::Fair);
    assert_eq!(rating(4), Rating::Good);
    assert_eq!(rating(5), Rating::Poor);
    assert_eq!(rating(8), Rating::Poor);
    // Arid (L 60, H 145, dry): a moderate plant tolerates dry only on moist ground, so it
    // is at best fair; a wet-only plant (one step drier is moderate) is poor.
    sim.view_mut().climate = Climate::Arid;
    let rating = |n| sim.rating(ObjectType(n)).unwrap();
    assert_eq!(rating(6), Rating::Fair);
    assert_eq!(rating(7), Rating::Poor, "p = 29");
    assert_eq!(rating(4), Rating::Poor);
}

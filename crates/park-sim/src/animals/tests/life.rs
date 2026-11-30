//! Breeding (pass C), aging and old age (pass D), and the food census with its pools.

use super::support::*;
use crate::animals::census::{FoodCensus, Pool};
use crate::animals::{Animals, breeding};
use crate::command::{Event, Removal};
use crate::object::{ObjectId, ObjectType};
use crate::tile::{Dir, Level};

fn breed(park: &mut Park, animals: &Animals, t: ObjectType) -> Vec<Event> {
    let sp = species(&park.tables, t);
    let mut world = park.world();
    breeding::breed(&mut world, &sp, &animals.census);
    world.events
}

fn spawned(events: &[Event]) -> Vec<(ObjectId, ObjectType)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Spawned { id, object_type } => Some((*id, *object_type)),
            _ => None,
        })
        .collect()
}

#[test]
fn healthy_adults_breed_next_to_themselves() {
    let mut park = Park::new();
    let animals = Animals::default();
    let parents: Vec<ObjectId> = (0..40)
        .map(|i| park.animal(DEER, tile(10 + 2 * (i % 20), 10 + 10 * (i / 20)), Dir::Se))
        .collect();
    for &p in &parents {
        park.set_age(p, 30);
    }
    // Too young, and not healthy enough (needs > 80 − 20).
    park.set_age(parents[0], 23);
    park.set_health(parents[1], 60);
    let events = breed(&mut park, &animals, DEER);
    let born = spawned(&events);
    // In season (7/8), up to 2 each: about 40 · 7/8 · 1 young.
    assert!(born.len() > 15, "{}", born.len());
    for &(id, t) in &born {
        assert_eq!(t, DEER);
        let c = park.creature(id);
        let near = parents[2..].iter().any(|&p| {
            let pt = park.creature(p).tile;
            (pt.x() - c.tile.x()).abs() <= 1 && (pt.y() - c.tile.y()).abs() <= 1
        });
        assert!(near, "offspring at {:?}", c.tile);
        assert!((40..=80).contains(&park.health(id)), "less rand(⌊80/2⌋ + 1)");
        assert_eq!(park.state.individuals[&id].age, 0);
    }
    // The newborns (age 0) are visited by the same pass, only using up a season roll.
    assert!(born.iter().all(|&(id, _)| id > parents[39]));
}

#[test]
fn offspring_take_the_form_the_tile_accepts() {
    let mut park = Park::new();
    let animals = Animals::default();
    // A lake: the left half deep water. Mallards (radius 64, flying) land on land as the
    // land form, on deep water as the water form (both forms: a coin).
    for x in 0..64 {
        for y in 0..128 {
            park.set_level(tile(x, y), Level::Deep);
        }
    }
    for i in 0..30 {
        let d = park.animal(MALLARD, tile(64, 4 * i), Dir::Se);
        park.set_age(d, 40);
    }
    let born = spawned(&breed(&mut park, &animals, MALLARD));
    assert_ne!(born.len(), 0);
    for (id, t) in born {
        let level = park.state.view.level(park.creature(id).tile);
        // The land form's terrain is 7 (any level), the water form's deep only.
        assert!(t == MALLARD || (t == MALLARD_WATER && level == Level::Deep), "{t:?} on {level:?}");
    }
}

#[test]
fn a_lone_animal_short_of_food_may_halve_its_brood() {
    // The census balance of its diet is negative (demand, no supply) and it is alone.
    let mut park = Park::new();
    let mut animals = Animals::default();
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    park.set_age(deer, 30);
    animals.census = FoodCensus::take(&park.world());
    assert!(animals.census.balance(species(&park.tables, DEER).diet) < 0);
    assert!(animals.census.short_of_food(species(&park.tables, DEER).diet, 1));
    // Season roll, rand(3) young = 2, then the halving coin (heads: ⌈2/2⌉ = 1; R13's order).
    park.state.rng = rng_where(&[(8, &|d| d < 7), (3, &|d| d == 2), (2, &|d| d == 0)]);
    let born = spawned(&breed(&mut park, &animals, DEER));
    assert_eq!(born.len(), 1);
    // Tails keeps the drawn brood.
    let mut park = Park::new();
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    park.set_age(deer, 30);
    park.state.rng = rng_where(&[(8, &|d| d < 7), (3, &|d| d == 2), (2, &|d| d == 1)]);
    assert_eq!(spawned(&breed(&mut park, &animals, DEER)).len(), 2);
    // The coin is drawn even when n = 0: the season roll, rand(3) = 0 and the coin.
    let mut park = Park::new();
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    park.set_age(deer, 30);
    park.state.rng = rng_where(&[(8, &|d| d < 7), (3, &|d| d == 0)]);
    let mut after = park.state.rng;
    for n in [8, 3, 2] {
        after.below(n);
    }
    assert_eq!(spawned(&breed(&mut park, &animals, DEER)).len(), 0);
    assert_eq!(park.state.rng, after);
}

#[test]
fn the_shortage_quotient_is_unsigned_then_read_as_signed() {
    let mut park = Park::new();
    park.animal(DEER, tile(20, 20), Dir::Se);
    park.animal(DEER, tile(21, 20), Dir::Se);
    let census = FoodCensus::take(&park.world());
    let diet = 1 << 4;
    assert!(census.balance(diet) < 0);
    assert!(census.short_of_food(diet, 1), "alone: negative");
    assert!(!census.short_of_food(diet, 2), "two: the unsigned quotient is positive");
    assert!(!census.short_of_food(diet, 0));
    assert!(!census.short_of_food(0, 1), "no diet: balance 0");
}

#[test]
fn aging_and_old_age() {
    let mut park = Park::new();
    let sp = species(&park.tables, DEER);
    let old: Vec<ObjectId> = (0..60).map(|i| park.animal(DEER, tile(i, 3), Dir::Se)).collect();
    let young = park.animal(DEER, tile(5, 5), Dir::Se);
    for &d in &old {
        park.set_age(d, 520); // the lifespan: past it after this week's birthday
    }
    let mut world = park.world();
    breeding::age(&mut world, &sp);
    let died = world
        .events
        .iter()
        .filter(|e| matches!(e, Event::Removed { cause: Removal::Died, .. }))
        .count();
    assert!((3..=20).contains(&died), "about 1 in 6: {died}");
    assert_eq!(park.state.individuals[&young].age, 1);
    assert!(park.alive(young));
}

#[test]
fn the_census_counts_populations_supply_demand_and_pools() {
    let mut park = Park::new();
    for x in 0..4 {
        for y in 0..4 {
            park.set_level(tile(x, y), Level::Shallow);
        }
    }
    park.set_level(tile(4, 0), Level::Deep);
    for x in 8..13 {
        park.fixed(GRASS, tile(x, 0));
    }
    park.animal(DEER, tile(20, 20), Dir::Se);
    park.animal(DEER, tile(21, 20), Dir::Se);
    let census = FoodCensus::take(&park.world());
    assert_eq!(census.population(DEER), 2);
    assert_eq!(census.population(GRASS), 5);
    // Foliage (4): 5 grass of vigor 3 supply, 2 deer of appetite 10 demand.
    assert_eq!((census.supply(4), census.demand(4)), (15, 20));
    assert_eq!((census.supply(2), census.supply(5)), (18, 18), "deer are prey too");
    assert_eq!(census.balance(1 << 4), -5);
    // Cells: (0, 0) all water: 16 / 4 = 4 fish; (1, 0) one deep tile: 0.
    assert_eq!(census.cell(tile(0, 0)), (2, 4));
    assert_eq!(census.cell(tile(4, 0)).1, 0);
    // Grass at x 8–12: cell (2, 0) has 4 habitat tiles, cell (3, 0) one; deer tiles too.
    assert_eq!(census.cell(tile(8, 0)).0, 4);
    assert_eq!(census.cell(tile(12, 0)).0, 2);
    assert_eq!(census.cell(tile(20, 20)).0, 3);
    // Totals: 17 water tiles; 7 habitat tiles / 8 = 0.
    assert_eq!(census.park_pools(), (0, 17));
}

#[test]
fn cell_draws_go_own_up_down_left_right_and_wrap_by_number() {
    let mut park = Park::new();
    let mut census = FoodCensus::take(&park.world());
    // Every insect cell holds 2. Cell 32 (x 0, second row): own, up (0), down (64), left
    // (31: the last cell of the row above), right (33).
    assert_eq!(census.take_cells(Pool::Insects, tile(0, 4), 9), 9);
    assert_eq!(census.cell(tile(0, 4)).0, 0);
    assert_eq!(census.cell(tile(0, 0)).0, 0);
    assert_eq!(census.cell(tile(0, 8)).0, 0);
    assert_eq!(census.cell(tile(124, 0)).0, 0, "left wraps to the row above");
    assert_eq!(census.cell(tile(4, 4)).0, 1);
    // The top-left cell has no up and no left: 2 + 2 + 2 at most.
    let mut census = FoodCensus::take(&park.world());
    assert_eq!(census.take_cells(Pool::Insects, tile(0, 0), 10), 6);
    // No fish anywhere.
    assert_eq!(census.take_cells(Pool::Fish, tile(50, 50), 4), 0);
}

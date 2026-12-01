//! Pass A (`animals.md` §9, `objects.md` Health): the health cases, fights, local foraging,
//! fleeing, and flyers' feeding.

use super::support::*;
use crate::animals::census::FoodCensus;
use crate::animals::{Animals, health};
use crate::command::{Event, Removal};
use crate::object::{ObjectId, ObjectType};
use crate::tallies::Cause;
use crate::tile::{Dir, Level};

fn pass_a(park: &mut Park, animals: &mut Animals, t: ObjectType) -> Vec<Event> {
    let sp = species(&park.tables, t);
    let mut world = park.world();
    health::pass_a(&mut world, sp, &mut animals.targets, &mut animals.census);
    world.events
}

fn take_census(park: &mut Park, animals: &mut Animals) {
    animals.census = FoodCensus::take(&park.world());
}

fn weekly(park: &Park, t: ObjectType, cause: Cause) -> u32 {
    park.tally(t).weekly(cause)
}

#[test]
fn weak_animals_lose_half_their_vigor_unrecorded() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    park.set_health(deer, 19); // below ⌊80 / 4⌋
    let rng = park.state.rng;
    pass_a(&mut park, &mut animals, DEER);
    assert_eq!(park.health(deer), 15);
    assert_eq!(park.state.rng, rng, "no draws");
    assert_eq!(park.tally(DEER), crate::Tally::default());
}

#[test]
fn overpopulation_uses_the_recorded_population() {
    let mut animals = Animals::default();
    // P = 2Q: certain; P = 1.5Q: rand(100) < 50; P = Q: no draw.
    for (p, draw, loses) in [(200, None, true), (150, Some(49), true), (150, Some(50), false)] {
        let mut park = Park::new();
        let deer = park.animal(DEER, tile(10, 10), Dir::Se);
        park.state.histories.begin_sample();
        park.state.histories.record(DEER, p);
        if let Some(d) = draw {
            park.state.rng = rng_where(&[(100, &move |x| x == d)]);
        }
        pass_a(&mut park, &mut animals, DEER);
        // Otherwise it forages and finds nothing: −9, starvation.
        let expected = if loses { 76 } else { 71 };
        assert_eq!(park.health(deer), expected, "P {p}, draw {draw:?}");
        assert_eq!(weekly(&park, DEER, Cause::Starvation), if loses { 0 } else { 9 });
    }
    let mut park = Park::new();
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    park.state.histories.begin_sample();
    park.state.histories.record(DEER, 100);
    park.set_health(deer, 50);
    pass_a(&mut park, &mut animals, DEER);
    assert_eq!(park.health(deer), 41, "at the cap: no overpopulation");
}

#[test]
fn cold_costs_vigor_times_stress_as_climate() {
    let mut animals = Animals::default();
    // (T, health after, climate loss): cold whenever T < c (20), even when ⌊g · k⌋ is 0.
    for (temperature, after, loss) in [(10, 75, 5), (0, 71, 9), (-30, 71, 9), (19, 80, 0)] {
        let mut park = Park::new();
        park.state.view.temperature = temperature;
        let deer = park.animal(DEER, tile(10, 10), Dir::Se);
        pass_a(&mut park, &mut animals, DEER);
        assert_eq!(park.health(deer), after, "T {temperature}");
        assert_eq!(weekly(&park, DEER, Cause::Climate), loss);
        assert_eq!(weekly(&park, DEER, Cause::Starvation), 0, "no feeding when cold");
    }
    let mut park = Park::new();
    park.state.view.temperature = 20;
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    pass_a(&mut park, &mut animals, DEER);
    assert_eq!(park.health(deer), 71, "warm enough: it forages (and starves)");
}

#[test]
fn disturbance_then_foraging_on_developed_land() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    park.fixed(PATH, tile(10, 10));
    let chipmunk = park.animal(CHIPMUNK, tile(10, 10), Dir::Se);
    pass_a(&mut park, &mut animals, CHIPMUNK);
    // 10 − ⌊3/2⌋ = 9, then trunc((0 − 1) · 3) = −3.
    assert_eq!(park.health(chipmunk), 6);
    assert_eq!(weekly(&park, CHIPMUNK, Cause::Disturbance), 1);
    assert_eq!(weekly(&park, CHIPMUNK, Cause::Starvation), 3);
    assert_eq!(animals.target(chipmunk), None);
}

#[test]
fn foraging_eats_plants_and_sets_the_target() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let grass = [tile(11, 10), tile(9, 10), tile(10, 11)];
    let plants: Vec<ObjectId> = grass.iter().map(|&t| park.fixed(GRASS, t)).collect();
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    park.set_health(deer, 50);
    pass_a(&mut park, &mut animals, DEER);
    // Appetite 10 from one grass (20 health): fully fed, +9.
    assert_eq!(park.health(deer), 59);
    let eaten: Vec<usize> = (0..3).filter(|&i| park.health(plants[i]) == 10).collect();
    assert_eq!(eaten.len(), 1, "one plant gave all");
    assert_eq!(animals.target(deer), Some(grass[eaten[0]]));
    assert_eq!(weekly(&park, GRASS, Cause::Predation), 10);
    // A plant eaten to 0 dies (a dead plant).
    park.set_health(deer, 50);
    for &p in &plants {
        park.set_health(p, 2);
    }
    pass_a(&mut park, &mut animals, DEER);
    let died = plants.iter().filter(|&&p| park.state.view.object(p).unwrap().dead).count();
    assert!(died >= 1);
    let e = 2 * i32::try_from(died).unwrap();
    assert_eq!(park.health(deer), 50 + (2 * e - 10) * 9 / 10);
    // Dead plants are no food, but their marks still lure: the target is one of them.
    for &p in &plants {
        park.world().kill(p, Removal::Died);
    }
    let before = park.health(deer);
    pass_a(&mut park, &mut animals, DEER);
    assert_eq!(park.health(deer), before - 9);
    assert!(grass.contains(&animals.target(deer).unwrap()));
}

#[test]
fn garbage_eaters_eat_litter_which_is_removed_at_zero() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let litter: Vec<ObjectId> =
        [tile(11, 10), tile(9, 10), tile(10, 11)].iter().map(|&t| park.fixed(GARBAGE, t)).collect();
    for &l in &litter {
        park.set_health(l, 1);
    }
    let bear = park.animal(BEAR, tile(10, 10), Dir::Se);
    park.set_health(bear, 5);
    pass_a(&mut park, &mut animals, BEAR);
    let left: i32 = litter.iter().map(|&l| park.health(l).max(0)).sum();
    assert!(left < 3, "some litter eaten");
    assert!(
        litter.iter().all(|&l| (park.health(l) > 0) == park.state.view.object(l).is_some()),
        "litter eaten to 0 is removed immediately (R14)"
    );
    // e = 3 − left of appetite 4.
    let e = 3 - left;
    assert_eq!(park.health(bear), 5 + (2 * e - 4) * 3 / 4);
}

#[test]
fn creatures_on_a_tile_are_eaten_first_and_die_at_zero() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let mice: Vec<ObjectId> = [tile(11, 10), tile(9, 10), tile(10, 11)]
        .iter()
        .map(|&t| park.animal(MOUSE, t, Dir::Se))
        .collect();
    for &m in &mice {
        park.set_health(m, 3);
    }
    let wolf = park.animal(WOLF, tile(10, 10), Dir::Se);
    let events = pass_a(&mut park, &mut animals, WOLF);
    let eaten: Vec<ObjectId> = events
        .iter()
        .filter_map(|e| match e {
            Event::Removed { id, cause: Removal::Eaten, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_ne!(eaten.len(), 0);
    assert!(eaten.iter().all(|id| mice.contains(id) && !park.alive(*id)));
    let lost: i32 = mice.iter().map(|&m| 3 - park.health(m).max(0)).sum();
    assert_eq!(weekly(&park, MOUSE, Cause::Predation), u32::try_from(lost).unwrap());
    // Fully fed (8) needs three mice; e = lost.
    assert_eq!(park.health(wolf), 60.min(60 + (2 * lost - 8) * 8 / 8));
}

#[test]
fn a_fire_in_the_near_search_makes_the_animal_flee_without_health_change() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let fires = [tile(11, 10), tile(9, 10), tile(10, 11)];
    for &f in &fires {
        park.fixed(FIRE, f);
    }
    let deer = park.animal(DEER, tile(10, 10), Dir::Se);
    park.set_health(deer, 50);
    pass_a(&mut park, &mut animals, DEER);
    assert_eq!(park.health(deer), 50, "health frozen this week");
    let away = [tile(7, 10), tile(13, 10), tile(10, 7)];
    assert!(away.contains(&animals.target(deer).unwrap()), "{:?}", animals.target(deer));
}

#[test]
fn fights_hurt_both_and_replace_foraging() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let a = park.animal(WOLF, tile(10, 10), Dir::Se);
    let b = park.animal(WOLF, tile(10, 10), Dir::Ne);
    animals.targets.insert(a, tile(50, 50));
    pass_a(&mut park, &mut animals, WOLF);
    // Each attacks the other once: d = 8 + rand(9) each time.
    let (ha, hb) = (park.health(a), park.health(b));
    assert_eq!(ha, hb);
    assert!((60 - 32..=60 - 16).contains(&ha), "{ha}");
    let lost = u32::try_from(2 * (60 - ha)).unwrap();
    assert_eq!(weekly(&park, WOLF, Cause::Starvation), lost);
    assert_eq!(animals.target(a), Some(tile(50, 50)), "no foraging: target kept");
    assert_eq!(animals.target(b), None);

    // Against health 1 the damage is 0: no fight, the attacker forages.
    let mut park = Park::new();
    let a = park.animal(DEER, tile(10, 10), Dir::Se);
    let b = park.animal(DEER, tile(10, 10), Dir::Se);
    park.set_health(b, 1);
    pass_a(&mut park, &mut animals, DEER);
    assert_eq!(park.health(a), 71, "foraged and starved");
    assert!(!park.alive(b), "the weak one lost ⌊9/2⌋ and died");
}

#[test]
fn flyers_eat_census_prey_then_fish_then_insects() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let mouse = park.animal(MOUSE, tile(60, 60), Dir::Se);
    let hawk = park.animal(HAWK, tile(10, 10), Dir::Se);
    park.set_health(hawk, 20);
    take_census(&mut park, &mut animals);
    pass_a(&mut park, &mut animals, HAWK);
    assert_eq!(park.health(mouse), 7);
    assert_eq!(park.health(hawk), 25, "fully fed: +5");
    assert_eq!(weekly(&park, MOUSE, Cause::Predation), 3);

    // No prey: fish while any are left, then insects.
    let mut park = Park::new();
    park.set_level(tile(1, 1), Level::Shallow);
    park.set_level(tile(2, 1), Level::Deep);
    for x in 0..16 {
        park.fixed(GRASS, tile(x, 20));
    }
    let gulls: Vec<ObjectId> =
        (0..3).map(|i| park.animal(GULL, tile(40 + i, 40), Dir::Se)).collect();
    for &g in &gulls {
        park.set_health(g, 20);
    }
    take_census(&mut park, &mut animals);
    assert_eq!(animals.census().park_pools(), (2, 2));
    pass_a(&mut park, &mut animals, GULL);
    let healths: Vec<i32> = gulls.iter().map(|&g| park.health(g)).collect();
    // 2 fish (trunc(1/3 · 5) = 1), 2 insects (+1), nothing (−5).
    assert_eq!(healths, [21, 21, 15]);
    assert_eq!(animals.census().park_pools(), (0, 0));
}

#[test]
fn foragers_take_from_the_cell_pools_and_steer_back_to_their_tile() {
    let mut park = Park::new();
    let mut animals = Animals::default();
    let mouse = park.animal(MOUSE, tile(40, 40), Dir::Se);
    park.set_health(mouse, 5);
    take_census(&mut park, &mut animals);
    // Insect cells hold 2 each with no habitat: the own cell gives 2, "up" 2.
    pass_a(&mut park, &mut animals, MOUSE);
    assert_eq!(park.health(mouse), 8, "fully fed: +3");
    assert_eq!(animals.target(mouse), Some(tile(40, 40)));
    assert_eq!(animals.census().cell(tile(40, 40)).0, 0);
    assert_eq!(animals.census().cell(tile(40, 36)).0, 0);
    assert_eq!(animals.census().cell(tile(40, 44)).0, 2);
}

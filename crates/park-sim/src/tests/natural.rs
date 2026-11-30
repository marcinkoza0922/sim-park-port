//! Buying plants and animals (`objects.md`, Natural species).

use super::support::*;
use std::collections::BTreeSet;

use park_formats::anim_def::AnimDef;

use crate::{
    Command, Dir, Event, Individual, Level, Money, Motion, ObjectType, PROGRESS_CENTRE, Refusal,
    Removal, Sim,
};

#[test]
fn buying_a_tree_plants_its_sapling_and_charges_plants() {
    let mut sim = park();
    let events = place(&mut sim, ELM, tile(10, 10));
    let id = placed_id(&events);
    assert_eq!(events[0], Event::Placed { id, object_type: ELM_SAPLING });
    assert!(events.contains(&Event::MoneyChanged(Money(15_000 - 50))));
    assert_eq!(sim.view().budget.plants, Money(50));
    assert_eq!(sim.view().object_at(tile(10, 10)), Some(id));
    assert_eq!(sim.individual(id), Some(Individual { health: 40, age: 0 }));
    // A second plant can't share the tile, silently (no hint count).
    let events = place(&mut sim, BLUEBELL, tile(10, 10));
    assert_eq!(events, [Event::Refused { object_type: Some(BLUEBELL), reason: Refusal::Occupied }]);
    // Adjacent tiles are fine: no spacing rule.
    placed_id(&place(&mut sim, BLUEBELL, tile(11, 10)));
}

#[test]
fn animals_become_creatures_and_share_tiles() {
    let mut sim = park();
    placed_id(&place(&mut sim, ELM, tile(5, 5)));
    let a = placed_id(&place(&mut sim, DEER, tile(5, 5)));
    let b = placed_id(&place(&mut sim, DEER, tile(5, 5)));
    assert_eq!(sim.view().creatures_on(tile(5, 5)), [a, b]);
    assert_eq!(sim.view().budget.animals, Money(200));
    let c = sim.view().creature(a).unwrap();
    assert_eq!(c.object_type, DEER);
    assert_eq!(c.progress, PROGRESS_CENTRE);
    assert!(matches!(c.motion, Motion::Walking(_)), "animals never stand");
}

/// The directions new animals of `species` start walking in, over many placements.
fn start_directions(sim: &mut Sim, species: ObjectType) -> BTreeSet<Dir> {
    (0..64)
        .map(|i| {
            let id = placed_id(&place(sim, species, tile(i, 40)));
            match sim.view().creature(id).unwrap().motion {
                Motion::Walking(d) => d,
                m @ Motion::Turning { .. } => panic!("{m:?}"),
            }
        })
        .collect()
}

#[test]
fn new_animals_start_walking_from_the_centre_in_a_random_direction() {
    let mut t = tables();
    // A bird with `Away` art goes up the screen; one with only `Toward` art down it.
    t.anims.insert(MALLARD, AnimDef::parse_str("Animal\nBaseID 1\nToward 1\nAway 2\n").unwrap());
    let mut sim = park_with(t);
    sim.view_mut().money = Money(1_000_000);
    assert_eq!(start_directions(&mut sim, DEER), Dir::ALL.into_iter().collect());
    assert_eq!(start_directions(&mut sim, MALLARD), [Dir::Ne, Dir::Nw].into_iter().collect());
    let mut t = tables();
    t.anims.insert(MALLARD, AnimDef::parse_str("Animal\nBaseID 1\nToward 1\n").unwrap());
    let mut sim = park_with(t);
    sim.view_mut().money = Money(1_000_000);
    assert_eq!(start_directions(&mut sim, MALLARD), [Dir::Se, Dir::Sw].into_iter().collect());
}

#[test]
fn water_forms_follow_the_terrain() {
    let mut sim = park();
    set_levels(&mut sim, &[(tile(20, 20), Level::Deep), (tile(21, 20), Level::Shallow)]);
    // Mallard (flies everywhere): deep → water form, land → land form.
    let ev = place(&mut sim, MALLARD, tile(20, 20));
    assert!(ev.contains(&Event::Placed { id: placed_id(&ev), object_type: MALLARD_WATER }));
    let ev = place(&mut sim, MALLARD, tile(30, 30));
    assert!(ev.contains(&Event::Placed { id: placed_id(&ev), object_type: MALLARD }));
    // On shallow water the water form (deep only) doesn't fit, the land form does.
    let ev = place(&mut sim, MALLARD, tile(21, 20));
    assert!(ev.contains(&Event::Placed { id: placed_id(&ev), object_type: MALLARD }));
    // Snapping Turtle: land only, but its water form makes the card work on deep water.
    let ev = place(&mut sim, SNAPPER, tile(20, 20));
    assert!(ev.contains(&Event::Placed { id: placed_id(&ev), object_type: SNAPPER_WATER }));
    let ev = place(&mut sim, SNAPPER, tile(21, 20));
    assert_eq!(ev, [Event::Refused { object_type: Some(SNAPPER), reason: Refusal::Terrain }]);
}

#[test]
fn cant_afford_and_free_units() {
    let mut sim = park();
    sim.view_mut().money = Money(40);
    let ev = place(&mut sim, ELM, tile(1, 1));
    assert_eq!(ev, [Event::Refused { object_type: Some(ELM), reason: Refusal::CantAfford }]);
    // Free units: a click uses one before validity, so an invalid click wastes it.
    sim.view_mut().free_units.insert(ELM, 2);
    set_levels(&mut sim, &[(tile(2, 2), Level::Shallow)]);
    let ev = place(&mut sim, ELM, tile(2, 2));
    assert_eq!(ev, [Event::Refused { object_type: Some(ELM), reason: Refusal::Terrain }]);
    assert_eq!(sim.view().free_units.get(&ELM), Some(&1));
    let ev = place(&mut sim, ELM, tile(1, 1));
    placed_id(&ev);
    assert!(!ev.iter().any(|e| matches!(e, Event::MoneyChanged(_))), "free: {ev:?}");
    assert_eq!(sim.view().money, Money(40));
    assert_eq!(sim.view().budget.plants, Money(0));
    assert!(sim.view().free_units.is_empty(), "used up entries are dropped");
    // Money can reach exactly 0.
    sim.view_mut().money = Money(15);
    placed_id(&place(&mut sim, BLUEBELL, tile(3, 3)));
    assert_eq!(sim.view().money, Money(0));
}

#[test]
fn cards_shown_use_one_unit_each() {
    let mut sim = park();
    sim.view_mut().free_units.insert(ELM, 3);
    sim.view_mut().free_units.insert(DEER, 1);
    sim.apply(Command::CardsShown(vec![ELM, DEER, BLUEBELL]));
    assert_eq!(sim.view().free_units.get(&ELM), Some(&2));
    assert_eq!(sim.view().free_units.get(&DEER), None);
    assert_eq!(sim.cards(park_formats::object_table::Category::Tree)[0].price, Money(0));
}

#[test]
fn terrain_hint_on_the_third_same_state_attempt() {
    let mut sim = park();
    let hints = |ev: &[Event]| ev.iter().filter(|e| matches!(e, Event::TerrainHint { .. })).count();
    placed_id(&place(&mut sim, BLUEBELL, tile(40, 40)));
    // Lily (deep only) on land, three times on tiles with the same state.
    assert_eq!(hints(&place(&mut sim, LILY, tile(1, 1))), 0);
    assert_eq!(hints(&place(&mut sim, CATTAIL, tile(2, 1))), 0, "any species counts");
    let ev = place(&mut sim, LILY, tile(3, 1));
    assert!(ev.contains(&Event::TerrainHint { species: LILY }));
    // The count goes on past 3, and every further attempt raises the hint again.
    let ev = place(&mut sim, CATTAIL, tile(4, 1));
    assert!(ev.contains(&Event::TerrainHint { species: CATTAIL }), "the species last tried");
    assert_eq!(sim.terrain_hint_count(), 4);
    // A different state restarts the count at 1.
    sim.view_mut().set_terrain(tile(9, 9), crate::Terrain { moist: true, ..Default::default() });
    assert_eq!(hints(&place(&mut sim, LILY, tile(9, 9))), 0);
    assert_eq!(hints(&place(&mut sim, LILY, tile(1, 1))), 0);
    assert_eq!(hints(&place(&mut sim, LILY, tile(1, 1))), 0);
    // A fixed object on an accepting tile fails silently and leaves the count alone.
    let ev = place(&mut sim, ELM, tile(40, 40));
    assert_eq!(ev, [Event::Refused { object_type: Some(ELM), reason: Refusal::Occupied }]);
    assert_eq!(hints(&place(&mut sim, LILY, tile(1, 1))), 1);
    // A natural-species success resets the count.
    placed_id(&place(&mut sim, BLUEBELL, tile(6, 6)));
    assert_eq!(sim.terrain_hint_count(), 0);
    assert_eq!(hints(&place(&mut sim, LILY, tile(1, 1))), 0);
    assert_eq!(hints(&place(&mut sim, LILY, tile(1, 1))), 0);
    assert_eq!(hints(&place(&mut sim, LILY, tile(1, 1))), 1);
}

#[test]
fn only_natural_successes_and_rizzo_reset_the_hint_count() {
    let mut sim = park();
    let hinted = |ev: &[Event]| ev.iter().any(|e| matches!(e, Event::TerrainHint { .. }));
    place(&mut sim, LILY, tile(1, 1));
    // Refusals on water neither count nor forget the remembered land state: land, water,
    // land counts 1, 2.
    set_levels(&mut sim, &[(tile(50, 50), Level::Shallow)]);
    for _ in 0..3 {
        assert!(!hinted(&place(&mut sim, LILY, tile(50, 50))));
    }
    assert_eq!(sim.terrain_hint_count(), 1);
    place(&mut sim, LILY, tile(1, 1));
    assert_eq!(sim.terrain_hint_count(), 2);
    // People Stuff, the Water tool, the bulldozer and a refusal for money leave it alone.
    placed_id(&place(&mut sim, BENCH, tile(20, 20)));
    place(&mut sim, WATER, tile(30, 30));
    sim.apply(Command::Bulldoze { tile: tile(20, 20), target: None });
    let money = sim.view().money;
    sim.view_mut().money = Money(0);
    place(&mut sim, DEER, tile(1, 1));
    sim.view_mut().money = money;
    assert_eq!(sim.terrain_hint_count(), 2);
    assert!(hinted(&place(&mut sim, LILY, tile(1, 1))));
    // Rizzo acting on the hint zeroes the count; the next matching attempt counts 1.
    crate::state::World::new(&sim.tables, &mut sim.state).clear_terrain_hint();
    assert_eq!(sim.terrain_hint_count(), 0);
    assert!(!hinted(&place(&mut sim, LILY, tile(1, 1))));
    assert_eq!(sim.terrain_hint_count(), 1);
}

#[test]
fn occupied_land_is_a_terrain_refusal_for_plants_and_animals() {
    let mut sim = park();
    placed_id(&place(&mut sim, SWINGSET, tile(10, 10)));
    assert!(sim.is_occupied(tile(9, 9)) && sim.is_developed(tile(9, 9)));
    // The tile doesn't accept them: sound 20065 (the shell's), no charge, and the hint count.
    let hint = Event::TerrainHint { species: DEER };
    for (t, hinted) in [(ELM, false), (DEER, false), (DEER, true)] {
        let ev = place(&mut sim, t, tile(9, 9));
        assert_eq!(ev[0], Event::Refused { object_type: Some(t), reason: Refusal::Terrain });
        assert_eq!(ev.contains(&hint), hinted, "{ev:?}");
    }
    assert_eq!(sim.view().money, Money(15_000 - sim.price(SWINGSET).0));
    // A bench (1 × 1) occupies its tile too.
    placed_id(&place(&mut sim, BENCH, tile(30, 30)));
    let ev = place(&mut sim, ELM, tile(30, 30));
    assert_eq!(ev[0], Event::Refused { object_type: Some(ELM), reason: Refusal::Terrain });
    // The same tile state, and placing the bench didn't reset the count: a fourth hint.
    assert!(ev.contains(&Event::TerrainHint { species: ELM }), "{ev:?}");
    // A path is developed but not occupied: animals may stand on it; plants may not, and
    // are refused silently (a fixed object on an accepting tile).
    placed_id(&place(&mut sim, PATH, tile(20, 20)));
    assert!(!sim.is_occupied(tile(20, 20)) && sim.is_developed(tile(20, 20)));
    placed_id(&place(&mut sim, DEER, tile(20, 20)));
    let ev = place(&mut sim, BLUEBELL, tile(20, 20));
    assert_eq!(ev, [Event::Refused { object_type: Some(BLUEBELL), reason: Refusal::Occupied }]);
}

#[test]
fn attracts_queue_a_missing_species_once() {
    let mut sim = park();
    placed_id(&place(&mut sim, ELM, tile(1, 1)));
    placed_id(&place(&mut sim, ELM, tile(2, 1)));
    assert_eq!(sim.arrival_queue(), [SQUIRREL]);
    // The rule reads the population sampled at the end of the previous week: a squirrel
    // placed this week doesn't count yet …
    let mut sim = park();
    let squirrel = placed_id(&place(&mut sim, SQUIRREL, tile(9, 9)));
    placed_id(&place(&mut sim, ELM, tile(1, 1)));
    assert_eq!(sim.arrival_queue(), [SQUIRREL]);
    // … but once the week's final pass has sampled it, nothing more is queued, even after the
    // squirrel has gone.
    sim.state.arrivals.clear();
    for _ in 0..crate::TICKS_PER_WEEK {
        sim.tick();
    }
    assert_eq!(sim.population_lookup(SQUIRREL), 1);
    sim.apply(Command::Net { target: squirrel });
    placed_id(&place(&mut sim, ELM, tile(3, 1)));
    assert_eq!(sim.arrival_queue(), Vec::<ObjectType>::new());
    // Structures with a visitor draw queue a visitor.
    placed_id(&place(&mut sim, BENCH, tile(5, 5)));
    placed_id(&place(&mut sim, BENCH, tile(7, 5)));
    assert_eq!(sim.arrival_queue(), [ObjectType::VISITOR]);
}

#[test]
fn nothing_works_before_a_park_or_for_unbuyable_types() {
    let mut sim = Sim::new(tables(), 1);
    let ev = place(&mut sim, ELM, tile(1, 1));
    assert_eq!(ev, [Event::Refused { object_type: Some(ELM), reason: Refusal::NotAllowed }]);
    let mut sim = park();
    for t in [ELM_SAPLING, MALLARD_WATER, FIRE, ObjectType(0), ObjectType(999)] {
        let ev = place(&mut sim, t, tile(1, 1));
        assert_eq!(ev, [Event::Refused { object_type: Some(t), reason: Refusal::NotAllowed }]);
    }
}

#[test]
fn the_net_takes_animals_only() {
    let mut sim = park();
    let deer = placed_id(&place(&mut sim, DEER, tile(4, 4)));
    let elm = placed_id(&place(&mut sim, ELM, tile(4, 4)));
    assert_eq!(sim.apply(Command::Net { target: elm }), Vec::<Event>::new());
    let ev = sim.apply(Command::Net { target: deer });
    assert_eq!(ev, [Event::Removed { id: deer, object_type: DEER, cause: Removal::Net }]);
    assert_eq!(sim.view().creatures_on(tile(4, 4)), Vec::<crate::ObjectId>::new());
    assert_eq!(sim.individual(deer), None);
    assert_eq!(sim.view().budget.animals, Money(100), "no refund");
}

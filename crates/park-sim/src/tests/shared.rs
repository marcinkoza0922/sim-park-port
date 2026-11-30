//! The shared wave 3 state the core keeps: population histories and lookups, cause tallies,
//! food marks, spawning and killing, live presence in the species passes.

use std::collections::BTreeSet;

use super::probe::{Probe, Script, probed, take};
use super::support::*;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::{
    Cause, Command, Event, GARBAGE_BIT, GraphYears, Level, ObjectType, Removal, Sim, TICKS_PER_WEEK,
};

fn week(sim: &mut Sim) -> Vec<Event> {
    (0..TICKS_PER_WEEK).flat_map(|_| sim.tick()).collect()
}

fn world(sim: &mut Sim) -> World<'_> {
    World::new(&sim.tables, &mut sim.state)
}

#[test]
fn the_final_pass_samples_live_populations_with_stage_and_form_sums() {
    let mut sim = bare_park();
    set_levels(&mut sim, &[(tile(30, 30), Level::Deep), (tile(31, 30), Level::Deep)]);
    for x in 0..3 {
        place(&mut sim, ELM, tile(x, 0)); // saplings
    }
    place(&mut sim, MALLARD, tile(30, 30)); // its water form on deep water
    place(&mut sim, MALLARD, tile(5, 5));
    let bell = placed_id(&place(&mut sim, BLUEBELL, tile(7, 7)));
    let sapling = ObjectType(1);
    // Nothing is sampled until the week's final pass.
    assert_eq!(sim.graph_population(ELM), 0);
    assert_eq!(sim.population(sapling), 3);
    // A dead plant isn't population.
    world(&mut sim).kill(bell, Removal::Died);
    assert!(sim.view().object(bell).unwrap().dead);
    assert_eq!(sim.population(BLUEBELL), 0);
    sim.state.arrivals.clear();
    week(&mut sim);
    assert_eq!(sim.histories().samples, 1);
    assert_eq!(sim.history(sapling).latest(), 3);
    assert_eq!(sim.history(BLUEBELL).latest(), 0);
    // The PDA reads a tree on its mature type (all stages), a sapling as 0, a land form with
    // its water form.
    assert_eq!(sim.graph_population(ELM), 3);
    assert_eq!(sim.graph_population(sapling), 0);
    assert_eq!(sim.graph_population(MALLARD), 2);
    assert_eq!(sim.graph_values(ELM, GraphYears::One)[0], 3);
    // The lookup: plants their own sample, animals with the water form, cardless animals 0.
    assert_eq!(sim.population_lookup(sapling), 3);
    assert_eq!(sim.population_lookup(ELM), 0);
    assert_eq!(sim.population_lookup(MALLARD), 2);
    assert_eq!(sim.population_lookup(MALLARD_WATER), 0);
}

#[test]
fn losses_are_tallied_on_the_report_type_and_decay_weekly() {
    let mut sim = park();
    let sapling = ObjectType(1);
    {
        let mut w = world(&mut sim);
        w.record_loss(sapling, Cause::Climate, 4);
        w.record_loss(ELM, Cause::Climate, 2);
        w.record_loss(MALLARD_WATER, Cause::Predation, 5);
        w.record_loss(ObjectType(50), Cause::Water, 9); // a filler without a card
    }
    assert_eq!(sim.tally(ELM).weekly(Cause::Climate), 6);
    assert_eq!(sim.tally(sapling).weekly(Cause::Climate), 0);
    assert_eq!(sim.tally(MALLARD).weekly(Cause::Predation), 5);
    assert_eq!(sim.tallies().count(), 2);
    week(&mut sim);
    let elm = sim.tally(ELM);
    assert_eq!(elm.weekly(Cause::Climate), 0);
    assert_eq!(elm.running(Cause::Climate).to_bits(), 6.0f32.to_bits());
    assert_eq!(elm.total.to_bits(), 6.0f32.to_bits());
    week(&mut sim);
    assert_eq!(sim.tally(ELM).running(Cause::Climate).to_bits(), 3.0f32.to_bits());
}

#[test]
fn the_running_total_is_not_saved() {
    // `animals.md` §13 (R13): a load or an open keeps the cause values and this week's sums,
    // but *U* is 0 until the next final pass.
    let mut sim = park();
    world(&mut sim).record_loss(ELM, Cause::Climate, 6);
    week(&mut sim);
    world(&mut sim).record_loss(ELM, Cause::Water, 2);
    let before = sim.tally(ELM);
    assert_eq!(before.total.to_bits(), 6.0f32.to_bits());
    let bytes = sim.save();
    let mut opened = sim.clone();
    opened.open(&bytes).unwrap();
    for loaded in [Sim::load(sim.tables().clone(), &bytes).unwrap(), opened] {
        let mut loaded = loaded;
        let t = loaded.tally(ELM);
        assert_eq!(t.total.to_bits(), 0, "U starts at 0");
        assert_eq!(t.running, before.running);
        assert_eq!(t.weekly, before.weekly);
        week(&mut loaded);
        // The next final pass folds this week in: 2 + 0 / 2.
        assert_eq!(loaded.tally(ELM).total.to_bits(), 2.0f32.to_bits());
    }
    // The total is still part of the state hash.
    let mut other = sim.clone();
    other.state.tallies.clear_totals();
    assert_ne!(other.state_hash(), sim.state_hash());
}

#[test]
fn food_marks_follow_the_tile() {
    let mut sim = park();
    let t = tile(8, 8);
    assert_eq!(sim.food_marks(t), 0);
    let bell = placed_id(&place(&mut sim, BLUEBELL, t));
    assert_eq!(sim.food_marks(t), BERRIES);
    place(&mut sim, DEER, t);
    assert_eq!(sim.food_marks(t), BERRIES | VENISON);
    world(&mut sim).kill(bell, Removal::Died);
    assert_eq!(sim.food_marks(t), BERRIES | VENISON, "a dead plant keeps its mark");
    let g = tile(20, 20);
    world(&mut sim).spawn_fixed(GARBAGE, g, OnAdded::Skip).unwrap();
    assert_eq!(sim.food_marks(g), GARBAGE_BIT);
    let f = tile(22, 20);
    world(&mut sim).spawn_fixed(FIRE, f, OnAdded::Skip).unwrap();
    assert_eq!(sim.food_marks(f), GARBAGE_BIT);
}

#[test]
fn spawning_and_killing() {
    let mut sim = park();
    // Garbage and the dump get an individual (their health is food); structures don't.
    let mut w = world(&mut sim);
    let litter = w.spawn_fixed(GARBAGE, tile(1, 1), OnAdded::Skip).unwrap();
    let dump = w.spawn_fixed(DUMP, tile(10, 14), OnAdded::Skip).unwrap();
    let bench = w.spawn_fixed(BENCH, tile(30, 30), OnAdded::Apply).unwrap();
    assert!(w.spawn_fixed(BLUEBELL, tile(12, 12), OnAdded::Skip).is_none(), "under the dump");
    let events = std::mem::take(&mut w.events);
    assert_eq!(events.len(), 3);
    assert!(matches!(events[0], Event::Spawned { object_type: GARBAGE, .. }));
    assert!(sim.individual(litter).is_some());
    assert!(sim.individual(dump).is_some());
    assert!(sim.individual(bench).is_none());
    assert_eq!(sim.view().object(dump).unwrap().footprint, 5);
    assert_eq!(sim.arrival_queue(), [ObjectType::VISITOR], "OnAdded::Apply");
    // Creatures: a visitor makes two draws (direction, colours), an animal one.
    let rng = sim.rng_state();
    let mut w = world(&mut sim);
    let visitor = w.spawn_creature(ObjectType::VISITOR, tile(2, 2), OnAdded::Skip).unwrap();
    let mut r = crate::Rng::new(rng);
    r.next_u15();
    let colours = u8::try_from(r.below(108)).unwrap();
    assert_eq!(sim.view().creature(visitor).unwrap().colours, Some(crate::ColourSet(colours)));
    assert!(sim.individual(visitor).is_none());
    let deer = world(&mut sim).spawn_creature(DEER, tile(3, 3), OnAdded::Skip).unwrap();
    assert_eq!(sim.individual(deer).unwrap().age, 0);
    assert!(world(&mut sim).spawn_creature(BLUEBELL, tile(3, 3), OnAdded::Skip).is_none());
    // Killing: a plant with a dead or winter image stays dead; others go.
    let sapling = placed_id(&place(&mut sim, ELM, tile(40, 40))); // winter image
    let mut w = world(&mut sim);
    w.kill(sapling, Removal::Died);
    w.kill(deer, Removal::Eaten);
    w.kill(litter, Removal::Fire);
    let events = std::mem::take(&mut w.events);
    assert!(matches!(events[0], Event::PlantDied { .. }));
    assert!(matches!(events[1], Event::Removed { cause: Removal::Eaten, .. }));
    assert!(matches!(events[2], Event::Removed { cause: Removal::Fire, .. }));
    assert!(sim.view().object(sapling).unwrap().dead);
    assert_eq!(sim.individual(sapling).unwrap().health, 0);
    world(&mut sim).kill(sapling, Removal::Died);
    assert!(sim.view().object(sapling).is_some(), "killing a dead plant does nothing");
    // A plant without either image is removed.
    let mut b = builder();
    b.images(77, false, false);
    let mut sim = park_with(b.build());
    let bell = placed_id(&place(&mut sim, BLUEBELL, tile(4, 4)));
    world(&mut sim).kill(bell, Removal::Died);
    assert!(sim.view().object(bell).is_none());
}

#[test]
fn passes_a_to_d_test_live_presence_when_a_type_is_drawn() {
    // On its first pass A call the probe kills every squirrel and plants a bluebell. The
    // squirrels are then never visited (unless they came first), and the bluebell is visited
    // when the pass draws it after the swap: in some weeks yes, in others no.
    let mut bluebell_seen = BTreeSet::new();
    for seed in 1..40 {
        let probe = Probe {
            script: std::sync::Arc::new(std::sync::Mutex::new(Script {
                swap_in_pass_a: Some((SQUIRREL, BLUEBELL, tile(50, 50))),
                ..Script::default()
            })),
            ..Probe::default()
        };
        let mut sim = probed(&probe, seed);
        place(&mut sim, DEER, tile(1, 1));
        place(&mut sim, SQUIRREL, tile(2, 2));
        take(&probe.log);
        week(&mut sim);
        let a: Vec<String> = take(&probe.log).into_iter().filter(|l| l.starts_with("A ")).collect();
        if a.contains(&"A 127".to_owned()) {
            assert_eq!(a[0], "A 127", "seed {seed}: emptied before its draw, yet visited");
        }
        bluebell_seen.insert(a.contains(&"A 77".to_owned()));
    }
    assert_eq!(bluebell_seen.len(), 2, "the new species is visited when drawn after it appeared");
}

#[test]
fn the_weekly_arrival_places_natural_types_on_a_random_tile() {
    let mut sim = bare_park();
    sim.state.arrivals = vec![DEER, ObjectType::VISITOR];
    let events = week(&mut sim);
    assert_eq!(sim.arrival_queue(), [ObjectType::VISITOR], "one a week");
    // All land and nothing on it: the deer always finds its tile.
    assert!(events.iter().any(|e| matches!(e, Event::Spawned { object_type: DEER, .. })));
    assert_eq!(sim.population(DEER), 1);
    // A visitor nobody takes is lost.
    week(&mut sim);
    assert_eq!(sim.arrival_queue(), Vec::<ObjectType>::new());
    assert_eq!(sim.view().creatures().filter(|(_, c)| c.is_visitor()).count(), 0);
}

#[test]
fn the_per_type_index_follows_every_change() {
    let mut sim = park();
    let a = placed_id(&place(&mut sim, BLUEBELL, tile(1, 1)));
    let deer = placed_id(&place(&mut sim, DEER, tile(2, 2)));
    assert_eq!(sim.view().of_type(BLUEBELL).collect::<Vec<_>>(), [a]);
    assert!(sim.view_mut().set_object_type(a, CATTAIL));
    assert_eq!(sim.view().of_type(BLUEBELL).count(), 0);
    assert_eq!(sim.view().live_of_type(CATTAIL).collect::<Vec<_>>(), [a]);
    let mut c = sim.view().creature(deer).unwrap().clone();
    c.object_type = SQUIRREL;
    sim.view_mut().update_creature(deer, c);
    assert!(!sim.view().has_live(DEER));
    assert!(sim.view().has_live(SQUIRREL));
    sim.apply(Command::Net { target: deer });
    assert!(!sim.view().has_live(SQUIRREL));
    let loaded = Sim::load(sim.tables().clone(), &sim.save()).unwrap();
    assert_eq!(loaded.view(), sim.view(), "the index is rebuilt on loading");
}

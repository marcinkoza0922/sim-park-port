//! The wave 3 contract: the tick order, the evaluation clock and its stages, command and cheat
//! routing, and session state across a new park, Park > Open and a restart (with a probe).

use super::probe::{Probe, Script, counters, probed, take};
use super::support::*;
use crate::evaluation::RizzoTry;
use crate::{
    Command, DisasterKind, EVALUATION_MS, Event, MailAction, ObjectType, Screen, TICK_MS,
    TICKS_PER_WEEK, ViewRect,
};

fn script(s: Script) -> Probe {
    Probe { script: std::sync::Arc::new(std::sync::Mutex::new(s)), ..Probe::default() }
}

fn position(log: &[String], what: &str) -> usize {
    log.iter().position(|l| l == what).unwrap_or_else(|| panic!("no {what:?} in {log:?}"))
}

#[test]
fn a_tick_runs_creatures_in_table_order_then_visitors_then_the_evaluation() {
    // The deer's turn starts a fire: the fire's type comes later in the table, so it is
    // visited in the same tick (`hazards.md` §2).
    let probe =
        script(Script { spawn_on_tick: Some((DEER, FIRE, tile(20, 20))), ..Script::default() });
    let mut sim = probed(&probe, 1);
    place(&mut sim, BENCH, tile(5, 5));
    place(&mut sim, DEER, tile(9, 9));
    place(&mut sim, BLUEBELL, tile(3, 3));
    take(&probe.log);
    sim.tick();
    let log = take(&probe.log);
    assert_eq!(
        log,
        [
            "tick 77", "tick 111", "tick 187", "tick 190", "visitors", "Census", "Rate",
            "Schedule", "Mail", "Pass"
        ]
    );
    // The first evaluation came on the first running tick; the next is 120 s later.
    assert_eq!(sim.evaluation().count, 1);
    assert_eq!(sim.evaluation().next_ms, u64::from(TICK_MS) + EVALUATION_MS);
    sim.tick();
    assert_eq!(
        take(&probe.log),
        ["tick 77", "tick 111", "tick 187", "tick 190", "visitors", "Pass"]
    );
    // A fire burning holds Rizzo's try idle and stops the disaster roll.
    assert!(sim.any_fire());
    assert!(sim.disaster_in_progress(DisasterKind::Fire));
}

#[test]
fn the_week_then_the_disaster_roll_then_the_evaluation_test() {
    let probe = Probe::default();
    let mut sim = probed(&probe, 1);
    for _ in 0..TICKS_PER_WEEK {
        sim.tick();
    }
    let log = take(&probe.log);
    let roll = position(&log, "roll");
    assert!(position(&log, "ParkWide2") < roll);
    assert_eq!(log.last().map(String::as_str), Some("Pass"));
    assert_eq!(log.iter().filter(|l| *l == "roll").count(), 1, "once per 40 ticks");
    // No Disasters stops the roll; so does a disaster in progress.
    sim.apply(Command::SetNoDisasters(true));
    assert!(sim.no_disasters());
    for _ in 0..TICKS_PER_WEEK {
        sim.tick();
    }
    assert!(!take(&probe.log).contains(&"roll".to_owned()));
    sim.apply(Command::SetNoDisasters(false));
    sim.view_mut()
        .insert_object(crate::PlacedObject {
            object_type: DUMP,
            anchor: tile(40, 44),
            footprint: 5,
            dead: false,
            joins: 0,
            in_use: None,
        })
        .unwrap();
    for _ in 0..TICKS_PER_WEEK {
        sim.tick();
    }
    assert!(!take(&probe.log).contains(&"roll".to_owned()));
    assert!(sim.disaster_in_progress(DisasterKind::GarbageDump));
}

#[test]
fn a_pause_still_makes_an_evaluation_on_resume() {
    let probe = Probe::default();
    let mut sim = probed(&probe, 1);
    sim.tick();
    assert_eq!(sim.evaluation().count, 1);
    sim.apply(Command::SetPaused(true));
    // Three minutes paused: the shell reports the wall time; nothing is tested meanwhile.
    sim.apply(Command::Elapsed { ms: 180_000 });
    assert_eq!(sim.tick(), Vec::<Event>::new());
    assert_eq!(sim.evaluation().count, 1);
    assert_eq!(sim.session().ms, u64::from(TICK_MS) + 180_000);
    sim.apply(Command::SetPaused(false));
    take(&probe.log);
    sim.tick();
    assert_eq!(sim.evaluation().count, 2, "on the first running tick after the pause");
    assert!(take(&probe.log).contains(&"Mail".to_owned()));
    // Without the pause the clock needs 960 ticks (120 s) for the next one.
    for _ in 0..(EVALUATION_MS / u64::from(TICK_MS)) - 1 {
        sim.tick();
    }
    assert_eq!(sim.evaluation().count, 2);
    sim.tick();
    assert_eq!(sim.evaluation().count, 3);
}

#[test]
fn the_census_is_lazy_and_a_try_under_way_skips_the_mail() {
    let probe = script(Script { cheat: Some("RIZME".into()), ..Script::default() });
    let mut sim = probed(&probe, 1);
    // The first tick's evaluation computes the census; the second tick makes it stale.
    sim.tick();
    sim.tick();
    take(&probe.log);
    // RIZME re-rates at once; the census only if a tick ran since the last one.
    sim.apply(Command::Cheat("rizme".into()));
    assert_eq!(take(&probe.log), ["cheat RIZME", "Census", "Rate", "Rerated"]);
    sim.apply(Command::Cheat("RIZME".into()));
    assert_eq!(take(&probe.log), ["cheat RIZME", "Rate", "Rerated"]);
    // A try under way when an evaluation comes: no mail step. The first evaluation that
    // starts it still mails.
    probe.script.lock().unwrap().start_try = true;
    sim.apply(Command::Elapsed { ms: 200_000 });
    sim.tick();
    let log = take(&probe.log);
    assert!(log.contains(&"Mail".to_owned()), "the try started at this evaluation");
    assert_eq!(sim.evaluation().rizzo.try_state, RizzoTry::Peeking);
    sim.apply(Command::Elapsed { ms: 200_000 });
    sim.tick();
    let log = take(&probe.log);
    assert!(log.contains(&"Schedule".to_owned()));
    assert!(!log.contains(&"Mail".to_owned()), "a try was under way");
    // Rizzo Off forces the try idle, and the mail step runs again.
    sim.apply(Command::SetRizzo(false));
    assert_eq!(sim.evaluation().rizzo.try_state, RizzoTry::Idle);
    probe.script.lock().unwrap().start_try = false;
    sim.apply(Command::Elapsed { ms: 200_000 });
    sim.tick();
    assert!(take(&probe.log).contains(&"Mail".to_owned()));
}

#[test]
fn a_pending_terrain_hint_forces_evaluations_while_rizzo_is_on() {
    let probe = Probe::default();
    let mut sim = probed(&probe, 1);
    sim.tick();
    for _ in 0..3 {
        place(&mut sim, CATTAIL, tile(4, 4));
    }
    assert_eq!(sim.terrain_hint_count(), 3);
    assert_eq!(sim.terrain_hint_species(), Some(CATTAIL));
    let before = sim.evaluation().count;
    for _ in 0..5 {
        sim.tick();
    }
    assert_eq!(sim.evaluation().count, before + 5, "one per running tick");
    sim.apply(Command::SetRizzo(false));
    sim.tick();
    assert_eq!(sim.evaluation().count, before + 5);
    // Rizzo acting on it clears the count but keeps the species.
    crate::state::World::new(&sim.tables, &mut sim.state).clear_terrain_hint();
    assert_eq!(sim.terrain_hint_species(), Some(CATTAIL));
}

#[test]
fn commands_and_cheats_reach_the_subsystems() {
    let probe = script(Script { take_arrivals: true, ..Script::default() });
    let mut sim = probed(&probe, 1);
    // Core cheats stay in the core; unknown words go to the subsystems.
    sim.apply(Command::Cheat("warbucks".into()));
    sim.apply(Command::Cheat("hialiens".into()));
    assert_eq!(take(&probe.log), ["cheat HIALIENS"]);
    sim.apply(Command::StartDisaster(DisasterKind::Kudzu));
    sim.apply(Command::Microphone { tile: tile(1, 1), target: None });
    sim.apply(Command::RizzoDone);
    let log = take(&probe.log);
    assert_eq!(log.len(), 3);
    assert!(log[0].starts_with("command StartDisaster"));
    // The core keeps the session values.
    sim.apply(Command::SetScreen(Screen::Pda));
    let rect = ViewRect { origin: (60, 60), width: 640, height: 480 };
    sim.apply(Command::SetViewRect(rect));
    sim.apply(Command::Elapsed { ms: 5_000 });
    sim.apply(Command::Touch);
    assert_eq!(sim.session().screen, Screen::Pda);
    assert_eq!(sim.session().view_rect, Some(rect));
    assert_eq!(sim.session().idle_ms(), 0);
    assert_eq!(sim.session().park_age_ms(), 5_000);
    // Mail: without a taker the core marks read, answers, deletes.
    let date = sim.view().calendar;
    let a = sim.state.mailbox.deliver(30, date);
    let b = sim.state.mailbox.deliver(36, date);
    sim.apply(Command::Mail { id: a, action: MailAction::Back });
    sim.apply(Command::Mail { id: b, action: MailAction::Yes });
    assert!(sim.mailbox().get(a).unwrap().read);
    assert!(sim.mailbox().get(b).unwrap().answered);
    probe.script.lock().unwrap().take_mail = true;
    sim.apply(Command::Mail { id: a, action: MailAction::Delete });
    assert!(sim.mailbox().get(a).is_some(), "the subsystem took it");
    // The weekly arrival goes to the subsystems first.
    place(&mut sim, BENCH, tile(10, 10));
    take(&probe.log);
    for _ in 0..TICKS_PER_WEEK {
        sim.tick();
    }
    assert!(take(&probe.log).contains(&"arrival 0".to_owned()));
    assert_eq!(sim.arrival_queue(), Vec::<ObjectType>::new());
}

#[test]
fn identify_climate_and_graph_slots() {
    let mut sim = park();
    sim.apply(Command::Identify(DEER));
    sim.apply(Command::Identify(DEER));
    assert!(sim.is_identified(DEER));
    assert_eq!(sim.identified().collect::<Vec<_>>(), [DEER]);
    assert_eq!(sim.identification_count(), 2, "every correct identification counts");
    sim.apply(Command::SetClimate(crate::Climate::Tropical));
    assert_eq!(sim.view().climate, crate::Climate::Tropical);
    let slots = [Some(DEER), None, Some(ELM), None, None];
    sim.apply(Command::SetGraphSlots(slots));
    assert_eq!(sim.graph_slots(), slots);
}

#[test]
fn session_state_survives_a_new_park_and_open_but_not_a_restart() {
    let probe = Probe::default();
    let mut sim = probed(&probe, 1);
    sim.apply(Command::Identify(DEER));
    for _ in 0..10 {
        sim.tick();
    }
    assert_eq!(counters(&sim), (10, 10));
    let saved = sim.save();
    // Park > New: the park state is reset, the session kept; the hook runs.
    take(&probe.log);
    sim.apply(Command::NewPark {
        name: "Next".into(),
        difficulty: crate::Difficulty::Hard,
        climate: crate::Climate::Arid,
    });
    assert!(take(&probe.log).contains(&"new park".to_owned()));
    assert_eq!(counters(&sim), (0, 10));
    assert_eq!(sim.identification_count(), 1);
    assert!(!sim.is_identified(DEER), "identified marks belong to the park");
    assert_eq!(sim.session().park_age_ms(), 0);
    sim.tick();
    assert_eq!(counters(&sim), (1, 11));
    // Park > Open: the saved park state, the session kept, I + the park's identified.
    sim.open(&saved).unwrap();
    assert_eq!(counters(&sim), (10, 11));
    assert_eq!(sim.identification_count(), 2);
    assert!(sim.is_identified(DEER));
    assert_eq!(sim.session().ms, 11 * u64::from(TICK_MS));
    assert!(sim.evaluation().census_stale, "a loaded park starts with the census out of date");
    // The hash covers the subsystems' session state.
    let mut other = sim.clone();
    other.subsystems = vec![Box::new(Probe { session_ticks: 99, park_ticks: 10, ..probe })];
    assert_ne!(sim.state_hash(), other.state_hash());
    // A restart: a fresh session (I = the park's identified species).
    let restarted = sim.reload(&saved).unwrap();
    assert_eq!(counters(&restarted), (10, 0));
    assert_eq!(restarted.identification_count(), 1);
    assert_eq!(restarted.session().ms, 0);
    assert_eq!(restarted.evaluation().count, 0);
}

#[test]
fn events_and_removals_have_their_new_variants() {
    // A compile-time check that the shell-facing variants exist with their payloads.
    let events = [
        Event::DisasterStarted(DisasterKind::Fire),
        Event::FacilitySound { sound: 20085, facility: ObjectType(181) },
        Event::RizzoPeek { video: 1, call: 1003 },
        Event::MicReport(vec![28111, 2900]),
        Event::Remark(5000),
        Event::MicKudzu,
    ];
    assert_eq!(events.len(), 6);
    for cause in [crate::Removal::Fire, crate::Removal::Eaten, crate::Removal::Died] {
        assert_ne!(cause, crate::Removal::Disaster);
    }
}

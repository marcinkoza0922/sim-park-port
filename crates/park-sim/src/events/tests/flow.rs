//! Whole evaluations through the registry: mail on the evaluation clock, promotions, the
//! terrain-hint transient, saving.

use super::*;
use crate::tests::support::LILY;
use crate::{EVALUATION_MS, RangerClass, TICKS_PER_WEEK};

#[test]
fn mail_arrives_only_at_evaluations() {
    let mut sim = sim();
    // The first evaluation is on the first tick; then every 120 s of session time (960 ticks).
    let events = sim.tick();
    assert!(arrivals(&sim, &events).iter().all(|&e| (36..=102).contains(&e)));
    assert_eq!(sim.evaluation().count, 1);
    let mut later = 0;
    for _ in 0..959 {
        let events = sim.tick();
        later += arrivals(&sim, &events).len();
    }
    assert_eq!(later, 0, "nothing between evaluations");
    assert_eq!(sim.evaluation().count, 1);
    sim.tick();
    assert_eq!(sim.evaluation().count, 2);
    // Over many evaluations of an empty park, about a third bring general mail (and the boss
    // reminders nothing: D = 0, N = 0). One tick per evaluation would leave Rizzo's tries
    // waiting across evaluations (they take 33 s, not 120 s), skipping the mail step: Rizzo
    // Off keeps them idle (3G).
    sim.apply(Command::SetRizzo(false));
    let mut arrived = 0;
    for _ in 0..300 {
        sim.apply(Command::Elapsed { ms: u32::try_from(EVALUATION_MS).unwrap() });
        let events = sim.tick();
        let entries = arrivals(&sim, &events);
        assert!(entries.iter().all(|&e| (36..=102).contains(&e)), "{entries:?}");
        arrived += entries.len();
    }
    assert!((75..130).contains(&arrived), "{arrived} in 300");
}

#[test]
fn a_qualifying_park_is_promoted_at_the_next_evaluation() {
    let mut sim = sim();
    duck_ready(&mut sim);
    let events = tick_until_evaluation(&mut sim, 2);
    assert_eq!(sim.view().ranger_class, RangerClass::Duck);
    assert!(events.contains(&Event::Promoted(RangerClass::Duck)));
    let entries = arrivals(&sim, &events);
    assert!(matches!(entries.first(), Some(26 | 27)), "the promotion is visited first");
    // The Duck unlock is at once: the Rizzo Award is available.
    assert!(sim.is_available(crate::RIZZO_AWARD));
    // Duck → Owl needs more: no second promotion.
    sim.apply(Command::Elapsed { ms: 200_000 });
    let events = tick_until_evaluation(&mut sim, 2);
    assert!(!events.iter().any(|e| matches!(e, Event::Promoted(_))));
    // Reading the promotion pays $2,500.
    let id = sim.mailbox().messages().iter().find(|m| matches!(m.entry, 26 | 27)).unwrap().id;
    let before = sim.view().money.0;
    mail(&mut sim, id, crate::MailAction::Back);
    assert_eq!(sim.view().money.0, before + 2_500);
    // The class is saved with the park.
    let loaded = Sim::load(table(), &sim.save()).unwrap();
    assert_eq!(loaded.view().ranger_class, RangerClass::Duck);
}

#[test]
fn a_pending_terrain_hint_gets_one_mail_step_per_two_minutes_until_rizzo_clears_it() {
    // Known transient (docs/design/sim.md): without the Rizzo subsystem nothing clears the
    // hint, so the core makes an evaluation on every tick. The mail step runs on the first,
    // then waits 120 s. Since 3G the registry has Rizzo, which clears the hint when the
    // forced evaluation starts an appearance, so the guard is tested without it.
    let mut sim = Sim::with_subsystems(table(), 7, || {
        crate::weekly::registry().into_iter().filter(|s| s.name() != "rizzo").collect()
    });
    sim.apply(Command::NewPark {
        name: "Test".into(),
        difficulty: crate::Difficulty::Easy,
        climate: crate::Climate::ContinentalWarm,
    });
    sim.tick();
    for _ in 0..3 {
        sim.apply(Command::Place { object_type: LILY, tile: at(30, 30) });
    }
    assert!(sim.terrain_hint_count() >= crate::HINT_AFTER);
    add(&mut sim, ObjectType::GARBAGE_DUMP, 1, (90, 90));
    let count = sim.evaluation().count;
    let mut steps = vec![];
    for tick in 0..2000u32 {
        // Force mail at every mail step: a disaster in progress rates general mail every
        // time, and a fresh note makes it pick.
        sim.state.session.disaster_note = Some(crate::DisasterKind::GarbageDump);
        let events = sim.tick();
        if !arrivals(&sim, &events).is_empty() {
            steps.push(tick);
        }
    }
    assert_eq!(sim.evaluation().count, count + 2000, "an evaluation every tick");
    assert_eq!(steps, [0, 960, 1920], "the first at once, then one per 120 s");
    // Once the hint is cleared (Rizzo would), the clock is back to every 120 s.
    sim.state.hint.count = 0;
    let count = sim.evaluation().count;
    for _ in 0..960 {
        sim.tick();
    }
    assert_eq!(sim.evaluation().count, count + 1);
    // With Rizzo, the forced evaluation starts a try and clears the hint: one evaluation.
    let mut sim = super::sim();
    sim.tick();
    for _ in 0..3 {
        sim.apply(Command::Place { object_type: LILY, tile: at(30, 30) });
    }
    let count = sim.evaluation().count;
    for _ in 0..100 {
        sim.tick();
    }
    assert_eq!(sim.evaluation().count, count + 1);
    assert_eq!(sim.terrain_hint_count(), 0);
}

#[test]
fn the_guard_is_session_state_and_does_nothing_with_rizzo_off() {
    let mut sim = sim();
    sim.apply(Command::SetRizzo(false));
    for _ in 0..3 {
        sim.apply(Command::Place { object_type: LILY, tile: at(30, 30) });
    }
    let count = sim.evaluation().count;
    for _ in 0..10 {
        sim.tick();
    }
    assert_eq!(sim.evaluation().count, count + 1, "no forced evaluations with Rizzo off");
    // Session state survives a new park and an open, not a load.
    sim.apply(Command::SetRizzo(true));
    sim.tick();
    let hash = |s: &Sim| crate::subsystem::session_bytes(&s.subsystems);
    let carried = hash(&sim);
    sim.apply(Command::NewPark {
        name: "Next".into(),
        difficulty: crate::Difficulty::Easy,
        climate: crate::Climate::ContinentalWarm,
    });
    assert_eq!(hash(&sim), carried);
    let loaded = Sim::load(table(), &sim.save()).unwrap();
    assert_ne!(hash(&loaded), carried);
}

#[test]
fn a_saved_mailbox_and_a_mid_run_open_carry_on_identically() {
    let mut sim = sim();
    duck_ready(&mut sim);
    for _ in 0..TICKS_PER_WEEK * 60 {
        sim.tick();
    }
    assert!(!sim.mailbox().is_empty());
    let bytes = sim.save();
    let mut opened = sim.clone();
    opened.open(&bytes).unwrap();
    for _ in 0..TICKS_PER_WEEK * 60 {
        assert_eq!(sim.tick(), opened.tick());
    }
    assert_eq!(sim.save(), opened.save());
}

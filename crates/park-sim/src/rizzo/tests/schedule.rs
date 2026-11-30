//! The scheduler (`rizzo.md` §1–2, §11): when tries start, peeks and their retries, clicks,
//! fire, Rizzo Off, other screens, the terrain hint, RIZME.

use super::*;
use crate::tests::support::LILY;
use crate::{AppearanceSide, RizzoTry, Screen};

/// Ticks `n` times; the peeks seen, with the tick index they came on.
fn run(sim: &mut Sim, n: u32) -> Vec<(u32, (u8, u32))> {
    let mut out = vec![];
    for i in 0..n {
        out.extend(peeks(&sim.tick()).into_iter().map(|p| (i, p)));
    }
    out
}

const EVAL_TICKS: u32 = 960;

#[test]
fn the_first_try_starts_at_the_third_evaluation_with_six_peeks_six_seconds_apart() {
    let mut sim = sim();
    let seen = run(&mut sim, 2 * EVAL_TICKS + 400);
    let ticks: Vec<u32> = seen.iter().map(|&(i, _)| i).collect();
    // Evaluations at ticks 0, 960 and 1920; a peek is shown on the third one's tick, then one
    // each time the session clock is past the retry time (6 s after the previous pass).
    assert_eq!(ticks, [1920, 1969, 2018, 2067, 2116, 2165]);
    for &(_, (video, call)) in &seen {
        assert!(video < 3 && (1000..=1004).contains(&call), "{video} {call}");
    }
    let r = sim.evaluation().rizzo;
    assert_eq!((r.interval, r.try_state, r.counter), (4, RizzoTry::Idle, 0));
    assert_eq!(sim.evaluation().count, 3);
}

#[test]
fn ignored_tries_lengthen_the_interval_to_five() {
    let mut sim = sim();
    let mut starts = vec![];
    for _ in 0..18 {
        let events = until_evaluation(&mut sim);
        if !peeks(&events).is_empty() {
            starts.push(sim.evaluation().count);
        }
        // The rest of the try (its peeks come between evaluations).
        run(&mut sim, EVAL_TICKS - 2);
    }
    // k = 3, 4, 5, 5 (`long-runs.md`: cycles at evaluations 3, 7, 12, 17, …).
    assert_eq!(starts, [3, 7, 12, 17]);
    assert_eq!(sim.evaluation().rizzo.interval, 5);
}

#[test]
fn a_clicked_peek_brings_the_appearance_and_an_interval_of_two() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS);
    let events = sim.tick();
    let (video, _) = peeks(&events)[0];
    let side = if video == 1 { AppearanceSide::Bottom } else { AppearanceSide::Left };
    sim.apply(Command::RizzoPeekEnded { clicked: true });
    assert_eq!(sim.evaluation().rizzo.try_state, RizzoTry::Appearing);
    let events = sim.tick();
    let a = appearance(&events).expect("an appearance");
    assert_eq!(a.side, side);
    // A new park's nature fact.
    assert!(a.lines.contains(&7005), "{:?}", a.lines);
    let r = sim.evaluation().rizzo;
    assert_eq!((r.interval, r.try_state), (2, RizzoTry::Idle));
    sim.apply(Command::RizzoDone);
    // No more peeks in this try; the next try two evaluations later (5).
    assert_eq!(run(&mut sim, EVAL_TICKS), []);
    let seen = run(&mut sim, EVAL_TICKS + 10);
    assert_eq!(seen.first().map(|p| p.0), Some(EVAL_TICKS - 2));
    assert_eq!(sim.evaluation().count, 5);
}

#[test]
fn an_answer_after_the_next_pass_is_ignored() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS + 1);
    sim.tick();
    sim.apply(Command::RizzoPeekEnded { clicked: true });
    assert!(matches!(sim.evaluation().rizzo.try_state, RizzoTry::Waiting { .. }));
    // An ignored peek's answer changes nothing either.
    let before = sim.evaluation().clone();
    run(&mut sim, 47);
    assert_eq!(peeks(&sim.tick()).len(), 1);
    sim.apply(Command::RizzoPeekEnded { clicked: false });
    assert_eq!(sim.evaluation().rizzo.tries, before.rizzo.tries + 1);
}

#[test]
fn off_the_park_view_a_try_fails_six_times_without_peeks() {
    let mut sim = sim();
    sim.apply(Command::SetScreen(Screen::Pda));
    assert_eq!(run(&mut sim, 2 * EVAL_TICKS + 400), []);
    let r = sim.evaluation().rizzo;
    assert_eq!((r.interval, r.try_state, r.tries), (4, RizzoTry::Idle, 6));
}

#[test]
fn back_on_the_park_view_the_retries_peek() {
    let mut sim = sim();
    sim.apply(Command::SetScreen(Screen::Map));
    run(&mut sim, 2 * EVAL_TICKS + 1);
    assert_eq!(sim.evaluation().rizzo.tries, 1);
    sim.apply(Command::SetScreen(Screen::ParkView));
    assert_eq!(run(&mut sim, 400).len(), 5);
}

#[test]
fn fire_eats_a_due_appearance_and_keeps_the_interval() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS);
    let fire = add(&mut sim, ObjectType::FIRE_GROUND, 1, (90, 90));
    assert_eq!(run(&mut sim, 400), []);
    let r = sim.evaluation().rizzo;
    assert_eq!((r.interval, r.counter, r.try_state), (3, 0, RizzoTry::Idle));
    // The fire is out: the next try three evaluations later (6).
    world(&mut sim).remove_object(fire[0], crate::Removal::Fire);
    let seen = run(&mut sim, 3 * EVAL_TICKS);
    assert_eq!(seen.len(), 6);
    assert_eq!(sim.evaluation().count, 6);
}

#[test]
fn a_fire_during_a_try_abandons_it() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS + 1);
    add(&mut sim, ObjectType::FIRE_GROUND, 1, (90, 90));
    assert_eq!(run(&mut sim, 400), []);
    let r = sim.evaluation().rizzo;
    assert_eq!((r.interval, r.try_state, r.tries), (3, RizzoTry::Idle, 1));
}

#[test]
fn rizzo_off_silences_him_and_the_counter_runs_on() {
    let mut sim = sim();
    sim.apply(Command::SetRizzo(false));
    assert_eq!(run(&mut sim, 4 * EVAL_TICKS), []);
    let r = sim.evaluation().rizzo;
    assert_eq!((r.counter, r.try_state), (4, RizzoTry::Idle));
    // Switched on, the next multiple of k (6) starts a try.
    sim.apply(Command::SetRizzo(true));
    let seen = run(&mut sim, EVAL_TICKS + 1);
    assert_eq!(seen.first().map(|p| p.0), Some(EVAL_TICKS));
    assert!(matches!(sim.evaluation().rizzo.try_state, RizzoTry::Waiting { .. }));
    // Off during a try ends it.
    sim.apply(Command::SetRizzo(false));
    assert_eq!(sim.evaluation().rizzo.try_state, RizzoTry::Idle);
}

/// Three refused placements of a water plant on the same land tile.
fn refuse_three(sim: &mut Sim) {
    for _ in 0..3 {
        sim.apply(Command::Place { object_type: LILY, tile: tile(30, 30) });
    }
}

#[test]
fn a_terrain_hint_starts_a_try_at_once_and_is_cleared() {
    let mut sim = sim();
    run(&mut sim, 10);
    refuse_three(&mut sim);
    assert_eq!(sim.terrain_hint_count(), 3);
    let events = sim.tick();
    assert_eq!(peeks(&events).len(), 1, "an evaluation at once, and a peek");
    assert_eq!(sim.evaluation().count, 2);
    assert_eq!(sim.terrain_hint_count(), 0);
    assert_eq!(sim.terrain_hint_species(), Some(LILY));
    // The clock restarts from that evaluation.
    assert_eq!(sim.evaluation().next_ms, sim.session().ms + crate::EVALUATION_MS);
    // Clicked: the appearance's first line is about the water plant.
    sim.apply(Command::RizzoPeekEnded { clicked: true });
    let a = appearance(&sim.tick()).expect("an appearance");
    assert_eq!(a.lines.first(), Some(&2100), "{:?}", a.lines);
}

#[test]
fn a_hint_during_a_try_forces_evaluations_without_mail_until_it_ends() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS + 1);
    let count = sim.evaluation().count;
    let mail = sim.mailbox().len();
    refuse_three(&mut sim);
    // The try runs on (six peeks); every pass meanwhile is an evaluation without mail.
    for _ in 0..400 {
        sim.tick();
        if sim.evaluation().rizzo.try_state == RizzoTry::Idle {
            break;
        }
    }
    assert!(sim.evaluation().count > count + 50, "{}", sim.evaluation().count - count);
    assert_eq!(sim.mailbox().len(), mail);
    assert_eq!(sim.terrain_hint_count(), 3);
    // The try ended (given up); the next forced evaluation starts another and clears it.
    let events = sim.tick();
    assert_eq!(peeks(&events).len(), 1);
    assert_eq!(sim.terrain_hint_count(), 0);
}

#[test]
fn idle_time_restarts_when_a_try_starts_and_a_scheduled_appearance_ends() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS);
    sim.tick();
    assert_eq!(sim.session().idle_ms(), 0);
    sim.apply(Command::RizzoPeekEnded { clicked: true });
    sim.tick();
    sim.apply(Command::Elapsed { ms: 20_000 });
    assert_eq!(sim.session().idle_ms(), 20_000);
    sim.apply(Command::RizzoDone);
    assert_eq!(sim.session().idle_ms(), 0);
}

#[test]
fn rizme_appears_at_once_from_the_bottom_even_off_and_during_a_fire() {
    let mut sim = sim();
    sim.tick();
    sim.apply(Command::SetRizzo(false));
    add(&mut sim, ObjectType::FIRE_GROUND, 1, (90, 90));
    sim.apply(Command::Elapsed { ms: 30_000 });
    let count = sim.evaluation().count;
    let events = sim.apply(Command::Cheat("rizme".into()));
    assert!(events.contains(&Event::Cheat("RIZME".into())));
    let a = appearance(&events).expect("an appearance");
    assert_eq!(a.side, AppearanceSide::Bottom);
    assert!(a.lines.contains(&7005));
    // No evaluation, no try, and the idle timer runs on.
    assert_eq!(sim.evaluation().count, count);
    assert_eq!(sim.evaluation().rizzo.try_state, RizzoTry::Idle);
    sim.apply(Command::RizzoDone);
    assert_eq!(sim.session().idle_ms(), 30_125);
    // The re-sorted list stays: nature facts (7005 said) now rate 600,000.
    assert_eq!(sim.evaluation().sources.rizzo_rating(crate::Source::NatureFacts), 1_000_000);
    sim.apply(Command::Cheat("RIZME".into()));
    let s = &sim.evaluation().sources;
    assert_eq!(s.rizzo_rating(crate::Source::NatureFacts), 600_000);
    assert_eq!(s.order()[0], crate::Source::BossReminders);
}

#[test]
fn the_terrain_hint_is_cleared_by_advice_in_terrain_mode_not_by_rizmes_end() {
    // R13 (`rizzo.md` question 2). Rizzo Off: the scheduler leaves the hint alone.
    let mut sim = sim();
    sim.tick();
    sim.apply(Command::SetRizzo(false));
    refuse_three(&mut sim);
    let events = sim.apply(Command::Cheat("RIZME".into()));
    let a = appearance(&events).expect("an appearance");
    assert!(a.lines.contains(&2100), "Advice was reached in terrain mode: {:?}", a.lines);
    assert_eq!(sim.terrain_hint_count(), 0, "its pick cleared the hint");
    // A hint pending when RIZME's appearance ends stays pending.
    refuse_three(&mut sim);
    sim.apply(Command::RizzoDone);
    assert_eq!(sim.terrain_hint_count(), 3);
    // A scheduled appearance's end clears it.
    sim.apply(Command::SetRizzo(true));
    sim.tick();
    sim.apply(Command::RizzoPeekEnded { clicked: true });
    assert!(appearance(&sim.tick()).is_some());
    refuse_three(&mut sim);
    sim.apply(Command::RizzoDone);
    assert_eq!(sim.terrain_hint_count(), 0);
}

#[test]
fn rizme_keeps_a_waiting_try() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS + 1);
    let before = sim.evaluation().rizzo;
    let events = sim.apply(Command::Cheat("RIZME".into()));
    assert!(appearance(&events).is_some());
    assert_eq!(sim.evaluation().rizzo, before);
    assert_eq!(run(&mut sim, 300).len(), 5);
}

#[test]
fn session_state_survives_a_new_park_and_the_records_do_not() {
    let mut sim = sim();
    run(&mut sim, 2 * EVAL_TICKS);
    sim.tick();
    sim.apply(Command::RizzoPeekEnded { clicked: true });
    let a = appearance(&sim.tick()).unwrap();
    assert!(a.lines.contains(&7005));
    sim.apply(Command::RizzoDone);
    let saved = sim.save();
    sim.apply(Command::NewPark {
        name: "Next".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::ContinentalWarm,
    });
    assert_eq!(sim.evaluation().rizzo.interval, 2, "session state");
    // A new park: 7005 again. The opened park: its records say 7005 was used.
    let events = sim.apply(Command::Cheat("RIZME".into()));
    assert!(appearance(&events).unwrap().lines.contains(&7005));
    sim.open(&saved).unwrap();
    sim.apply(Command::Elapsed { ms: 1 });
    sim.tick();
    let events = sim.apply(Command::Cheat("RIZME".into()));
    let lines = appearance(&events).map_or_else(Vec::new, |a| a.lines);
    assert!(!lines.contains(&7005), "{lines:?}");
}

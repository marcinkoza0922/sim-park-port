//! The picks and the mail step (`events.md` §3).

use std::collections::BTreeMap;

use super::*;
use crate::evaluation::Source;
use crate::events::MAIL_ON;
use crate::events::pick::{boss, gazebo, general, group_a, group_b, mail_step, promotion};
use crate::{DisasterKind, MAILBOX_LEN, RangerClass};

/// How often each pick comes out of `n` calls.
fn histogram(
    sim: &mut Sim,
    n: u32,
    mut pick: impl FnMut(&mut World<'_>) -> Option<u16>,
) -> BTreeMap<Option<u16>, u32> {
    let mut out = BTreeMap::new();
    for _ in 0..n {
        *out.entry(pick(&mut world(sim))).or_default() += 1;
    }
    out
}

#[test]
fn promotions_send_their_class_message_and_raise_the_class() {
    let mut sim = sim();
    let mut sent = vec![];
    let mut w = world(&mut sim);
    for _ in 0..5 {
        sent.push(promotion(&mut w));
    }
    assert!(matches!(sent[0], Some(26 | 27)));
    assert_eq!(sent[1], Some(29));
    assert!(matches!(sent[2], Some(30 | 31)));
    assert!(matches!(sent[3], Some(32 | 33)));
    assert_eq!(sent[4], None, "nothing past Elk");
    assert_eq!(w.state.view.ranger_class, RangerClass::Elk);
    let promoted: Vec<_> =
        w.events.iter().filter(|e| matches!(e, Event::Promoted(_))).cloned().collect();
    let classes = [RangerClass::Duck, RangerClass::Owl, RangerClass::Wolf, RangerClass::Elk];
    assert_eq!(promoted, classes.map(Event::Promoted));
    // Each of a pair comes up about half the time.
    let mut sim = super::sim();
    let h = histogram(&mut sim, 400, |w| {
        w.state.view.ranger_class = RangerClass::Owl;
        promotion(w)
    });
    assert_eq!(h.keys().copied().collect::<Vec<_>>(), [Some(30), Some(31)]);
    assert!(h.values().all(|&n| n > 150), "{h:?}");
}

#[test]
fn boss_reminders_animal_management_and_identification() {
    let mut sim = sim();
    // Neither condition: never a message.
    let quiet = Census { species: 30, ..Census::default() };
    sim.state.session.identified_count = 10;
    let h = histogram(&mut sim, 200, |w| boss(w, &quiet, 3));
    assert_eq!(h.keys().copied().collect::<Vec<_>>(), [None]);
    // D > 3: half the picks, uniform over 16–19.
    let h = histogram(&mut sim, 4000, |w| boss(w, &quiet, 4));
    let notes: u32 = (16..=19).map(|e| h.get(&Some(e)).copied().unwrap_or(0)).sum();
    assert!((1850..2150).contains(&notes), "{h:?}");
    assert!((16..=19).all(|e| h.get(&Some(e)).copied().unwrap_or(0) > 400), "{h:?}");
    // N > 10 and I/N < 0.33: a quarter of the picks, 20–23.
    sim.state.session.identified_count = 9; // 9/30 = 0.3
    let h = histogram(&mut sim, 4000, |w| boss(w, &quiet, 0));
    let nags: u32 = (20..=23).map(|e| h.get(&Some(e)).copied().unwrap_or(0)).sum();
    assert!((850..1150).contains(&nags), "{h:?}");
    // I/N = 0.33 exactly is not below; N = 10 isn't above 10.
    let edge = Census { species: 100, ..Census::default() };
    sim.state.session.identified_count = 33;
    assert_eq!(histogram(&mut sim, 300, |w| boss(w, &edge, 0)).len(), 1);
    let small = Census { species: 10, ..Census::default() };
    sim.state.session.identified_count = 0;
    assert_eq!(histogram(&mut sim, 300, |w| boss(w, &small, 0)).len(), 1);
}

#[test]
fn disaster_notes_come_first_and_are_cleared() {
    let mut sim = sim();
    let c = Census::default();
    for (kind, entries) in [
        (DisasterKind::Fire, &[59, 61, 62][..]),
        (DisasterKind::Kudzu, &[65, 66][..]),
        (DisasterKind::GarbageDump, &[67, 68][..]),
    ] {
        let h = histogram(&mut sim, 300, |w| {
            w.state.session.disaster_note = Some(kind);
            general(w, &c)
        });
        let got: Vec<u16> = h.keys().map(|k| k.unwrap()).collect();
        assert_eq!(got, entries, "{kind:?}");
        assert_eq!(sim.disaster_note(), None, "cleared");
    }
    sim.state.session.disaster_note = Some(DisasterKind::Aliens);
    assert_eq!(general(&mut world(&mut sim), &c), None, "the alien note is just cleared");
    assert_eq!(sim.disaster_note(), None);
}

#[test]
fn ordinary_general_mail_in_an_empty_park() {
    let mut sim = sim();
    let c = Census::default();
    let h = histogram(&mut sim, 20_000, |w| general(w, &c));
    // Group A: 36–52 and 56 always (18 of 23); group B: the 18 of 34 with no condition an
    // empty park fails (71, 72, 84, 87–99, 101, 102).
    let sent: Vec<u16> = h.keys().filter_map(|&k| k).collect();
    let mut expected: Vec<u16> = (36..=52).chain([56]).collect();
    expected.extend([71, 72, 84].iter().chain(&[101, 102]));
    expected.extend(87..=99);
    expected.sort_unstable();
    assert_eq!(sent, expected);
    let none = h.get(&None).copied().unwrap_or(0);
    // P(none) = ½ · 5/23 + ½ · 16/34 ≈ 0.344.
    assert!((6500..7300).contains(&none), "{none}");
}

#[test]
fn group_conditions() {
    let mut sim = sim();
    let c = |f: fn(&mut Census)| {
        let mut c = Census::default();
        f(&mut c);
        c
    };
    // Group A.
    assert!(!group_a(&c(|c| c.visitors = 20), 53) && group_a(&c(|c| c.visitors = 21), 53));
    // 54 fires when more than 20 % of the species suit the climate (sic).
    assert!(!group_a(&Census::default(), 54));
    assert!(group_a(&c(|c| (c.species, c.good, c.fair) = (10, 2, 1)), 54));
    assert!(!group_a(&c(|c| (c.species, c.good, c.fair) = (10, 1, 1)), 54));
    for e in [55, 58] {
        assert!(group_a(&c(|c| (c.paths, c.visitors) = (1, 6)), e));
        assert!(!group_a(&c(|c| (c.paths, c.visitors) = (1, 5)), e), "p < 0.2 V");
    }
    assert!(group_a(&c(|c| (c.trash_cans, c.visitors) = (0, 1)), 57));
    assert!(!group_a(&c(|c| (c.trash_cans, c.visitors) = (2, 10)), 57));
    assert!(group_a(&Census::default(), 56) && group_a(&Census::default(), 36));
    // Group B, with species counts from the park.
    let empty = Census::default();
    let w = world(&mut sim);
    for e in [69, 70, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 85, 86, 100] {
        assert!(!group_b(&w, &empty, e), "{e}");
    }
    for e in [71, 72, 84, 87, 99, 101, 102] {
        assert!(group_b(&w, &empty, e), "{e}");
    }
    drop(w);
    add(&mut sim, GROUSE, 6, (10, 10));
    add(&mut sim, MOUSE, 30, (10, 12));
    add(&mut sim, PORCUPINE, 6, (10, 14));
    add(&mut sim, HERON, 5, (10, 16));
    add(&mut sim, CHIPMUNK, 11, (10, 18));
    add(&mut sim, JACKRABBIT, 10, (10, 20));
    add(&mut sim, BEAVER, 1, (10, 22));
    add(&mut sim, LOON, 1, (10, 24));
    add(&mut sim, ROBIN, 1, (10, 26));
    add(&mut sim, BLUEBERRY, 11, (10, 28));
    let w = world(&mut sim);
    assert!(group_b(&w, &empty, 69) && group_b(&w, &empty, 74) && group_b(&w, &empty, 100));
    assert!(!group_b(&w, &empty, 70), "30 mice is not more than 30");
    assert!(!group_b(&w, &empty, 85), "5 herons is not more than 5");
    assert!(!group_b(&w, &empty, 80) && !group_b(&w, &empty, 83), "no visitors");
    assert!(!group_b(&w, &empty, 82), "a robin but no tree species");
    let busy = Census { visitors: 11, trees: 1, ..Census::default() };
    assert!(group_b(&w, &busy, 76) && group_b(&w, &busy, 75), "21 chipmunks and jackrabbits");
    assert!(group_b(&w, &busy, 80) && group_b(&w, &busy, 83) && group_b(&w, &busy, 82));
    assert!(!group_b(&w, &busy, 81), "no cougar");
    let few = Census { visitors: 10, ..Census::default() };
    assert!(!group_b(&w, &few, 76) && !group_b(&w, &few, 75));
    assert!(group_b(&w, &Census { gazebos: 1, ..Census::default() }, 75), "or a gazebo");
    let birds = Census { birds: 6, reptiles: 1, ..Census::default() };
    assert!(group_b(&w, &birds, 86) && group_b(&w, &birds, 78) && group_b(&w, &birds, 79));
    let well = Census { species: 4, good: 4, ..Census::default() };
    assert!(group_b(&w, &well, 77));
    assert!(!group_b(&w, &Census { species: 4, good: 3, ..Census::default() }, 77), "0.75");
}

#[test]
fn gazebo_requests_pick_a_rental() {
    let mut sim = sim();
    let h = histogram(&mut sim, 900, |w| Some(gazebo(w)));
    assert_eq!(h.keys().map(|k| k.unwrap()).collect::<Vec<_>>(), (0..9).collect::<Vec<_>>());
}

#[test]
fn the_mail_step_walks_the_sources_in_order_and_trims() {
    let mut sim = sim();
    sim.state.session.disaster_note = Some(DisasterKind::Kudzu);
    let mut eval = eval_with(Census::default());
    for s in [Source::Promotion, Source::BossReminders, Source::GeneralMail, Source::GazeboRequests]
    {
        eval.sources.set_mail_rating(s, MAIL_ON);
    }
    eval.totals.declining = 4;
    // The boss coin may choose the identification branch (nothing); try until four arrive.
    let mut w = world(&mut sim);
    loop {
        w.events.clear();
        w.state.session.disaster_note = Some(DisasterKind::Kudzu);
        w.state.view.ranger_class = RangerClass::Skink;
        mail_step(&mut w, &eval);
        if w.events.iter().filter(|e| matches!(e, Event::MailArrived(_))).count() == 4 {
            break;
        }
    }
    let entries: Vec<u16> = w.state.mailbox.messages().iter().take(4).map(|m| m.entry).collect();
    // Newest first: the gazebo request on top, the promotion at the bottom.
    assert!(entries[0] <= 8, "{entries:?}");
    assert!(matches!(entries[1], 65 | 66), "{entries:?}");
    assert!((16..=19).contains(&entries[2]), "{entries:?}");
    assert!(matches!(entries[3], 26 | 27), "{entries:?}");
    let date = w.state.view.calendar;
    assert!(w.state.mailbox.messages().iter().all(|m| m.date == date && !m.read));
    // Rizzo's sort changes the order: gazebo requests before general mail, so the note ends
    // on top.
    eval.sources.set_rizzo_rating(Source::GazeboRequests, 9);
    eval.sources.sort_by_rizzo();
    eval.sources.set_mail_rating(Source::Promotion, 0);
    eval.sources.set_mail_rating(Source::BossReminders, 0);
    w.state.session.disaster_note = Some(DisasterKind::GarbageDump);
    mail_step(&mut w, &eval);
    let top: Vec<u16> = w.state.mailbox.messages().iter().take(2).map(|m| m.entry).collect();
    assert!(matches!(top[0], 67 | 68) && top[1] <= 8, "{top:?}");
    eval.sources.set_mail_rating(Source::GeneralMail, 0);
    for _ in 0..30 {
        mail_step(&mut w, &eval);
    }
    assert_eq!(w.state.mailbox.len(), MAILBOX_LEN, "the oldest are dropped");
    assert!(w.state.mailbox.messages().iter().all(|m| m.entry <= 8));
}

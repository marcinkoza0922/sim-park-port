//! Reading and answering (`events.md` §4.3–4.5), the message types, and the EMAIL cheat.

use super::*;
use crate::events::{Accept, GIFT_UNITS, accept_of, asks, mail_date, read_pay, rental_terms};
use crate::{Calendar, Level, MailAction, Money, UsePhase};

fn money(sim: &Sim) -> (i32, i32, i32) {
    let v = sim.view();
    (v.money.0, v.budget.eco_awards.0, v.budget.park_revenue.0)
}

#[test]
fn message_types() {
    let asking: Vec<u16> = (0..120).filter(|&e| asks(e)).collect();
    assert_eq!(asking, [0, 1, 2, 3, 4, 5, 6, 7, 8, 36, 38, 39, 41, 42, 44, 63, 72]);
    let paying: Vec<(u16, i32)> = (0..120).filter_map(|e| read_pay(e).map(|m| (e, m.0))).collect();
    assert_eq!(
        paying,
        [
            (24, 1_000),
            (25, 1_000),
            (26, 2_500),
            (27, 2_500),
            (28, 5_000),
            (29, 5_000),
            (30, 10_000),
            (31, 10_000),
            (32, 25_000),
            (33, 25_000),
            (85, 2_500),
            (86, 500),
            (87, 1_000)
        ]
    );
    assert!(paying.iter().all(|(_, m)| m % 10 == 0));
    assert_eq!(accept_of(39), Some(Accept::Gift { species: ASPEN, units: GIFT_UNITS }));
    assert_eq!(accept_of(63), Some(Accept::Gift { species: SEDGE, units: 0 }));
    assert_eq!(accept_of(72), Some(Accept::Camping(Money(80))));
    assert_eq!(accept_of(40), None, "the bighorn gift can't be applied");
    let fees: Vec<(u32, i32, u32)> =
        (0..9).map(|e| rental_terms(e).map(|r| (r.count, r.fee.0, r.sound)).unwrap()).collect();
    assert_eq!(fees[4], (40, 400, 21_111));
    assert_eq!(fees[7], (100, 2_000, 20_080));
    assert_eq!(rental_terms(4).unwrap().individual, DEER);
    assert_eq!(rental_terms(0).unwrap().individual, ObjectType::VISITOR);
    assert_eq!(mail_date(Calendar { step: 17 }), "May. '00");
    assert_eq!(mail_date(Calendar { step: 48 * 100 }), "Jan. '100");
}

#[test]
fn paying_messages_pay_once_on_the_first_close() {
    for action in [MailAction::Back, MailAction::Leave, MailAction::Delete, MailAction::No] {
        let mut sim = sim();
        let start = money(&sim);
        let id = deliver(&mut sim, 31);
        assert_eq!(money(&sim), start, "nothing on arrival");
        let events = mail(&mut sim, id, action);
        assert_eq!(money(&sim), (start.0 + 10_000, start.1 + 10_000, start.2), "{action:?}");
        assert!(events.contains(&Event::MoneyChanged(Money(start.0 + 10_000))));
        if action == MailAction::Delete {
            assert!(sim.mailbox().get(id).is_none());
            continue;
        }
        assert!(sim.mailbox().get(id).unwrap().read);
        mail(&mut sim, id, MailAction::Back);
        assert_eq!(money(&sim).0, start.0 + 10_000, "once");
    }
    // An ordinary message pays nothing.
    let mut sim = sim();
    let start = money(&sim);
    let id = deliver(&mut sim, 48);
    mail(&mut sim, id, MailAction::Back);
    assert_eq!(money(&sim), start);
}

#[test]
fn gifts_set_free_units_and_no_leaves_the_question_open() {
    let mut sim = sim();
    let id = deliver(&mut sim, 36);
    mail(&mut sim, id, MailAction::No);
    let m = *sim.mailbox().get(id).unwrap();
    assert!(m.read && !m.answered, "No reads without answering");
    assert!(sim.view().free_units.is_empty());
    mail(&mut sim, id, MailAction::Yes);
    assert!(sim.mailbox().get(id).unwrap().answered);
    assert_eq!(sim.view().free_units.get(&PINE), Some(&40));
    // Yes again on an answered message: its buttons are gone, nothing happens.
    sim.view_mut().free_units.insert(PINE, 3);
    mail(&mut sim, id, MailAction::Yes);
    assert_eq!(sim.view().free_units.get(&PINE), Some(&3));
    // A second gift of the same kind sets 40 again; the marsh gift sets Sedge to 0.
    let again = deliver(&mut sim, 36);
    mail(&mut sim, again, MailAction::Yes);
    assert_eq!(sim.view().free_units.get(&PINE), Some(&40));
    sim.view_mut().free_units.insert(SEDGE, 5);
    let marsh = deliver(&mut sim, 63);
    mail(&mut sim, marsh, MailAction::Yes);
    assert_eq!(sim.view().free_units.get(&SEDGE), None);
    // The other gifts and the volunteers.
    for (entry, t) in [(38, MOOSE), (39, ASPEN), (41, MAPLE), (44, SHOOTING_STAR)] {
        let id = deliver(&mut sim, entry);
        mail(&mut sim, id, MailAction::Yes);
        assert_eq!(sim.view().free_units.get(&t), Some(&40), "{entry}");
    }
    let before = (money(&sim), sim.view().free_units.clone());
    let id = deliver(&mut sim, 42);
    mail(&mut sim, id, MailAction::Yes);
    assert_eq!((money(&sim), sim.view().free_units.clone()), before);
    assert!(sim.mailbox().get(id).unwrap().answered);
}

#[test]
fn camping_pays_park_revenue() {
    let mut sim = sim();
    let start = money(&sim);
    let id = deliver(&mut sim, 72);
    mail(&mut sim, id, MailAction::Yes);
    assert_eq!(money(&sim), (start.0 + 80, start.1, start.2 + 80));
    // Yes on a message that doesn't ask only reads it.
    let other = deliver(&mut sim, 50);
    mail(&mut sim, other, MailAction::Yes);
    let m = *sim.mailbox().get(other).unwrap();
    assert!(m.read && !m.answered);
}

#[test]
fn rentals_place_visitors_or_deer_and_pay() {
    let mut sim = sim();
    let gazebo = add(&mut sim, GAZEBO, 1, (60, 60))[0];
    let start = money(&sim);
    let id = deliver(&mut sim, 7);
    let events = mail(&mut sim, id, MailAction::Yes);
    assert_eq!(
        events.first(),
        Some(&Event::FacilitySound { sound: 20_080, facility: GAZEBO }),
        "the sound is queued first"
    );
    let visitors: Vec<_> =
        sim.view().creatures().filter(|(_, c)| c.is_visitor()).map(|(_, c)| c.tile).collect();
    assert_eq!(visitors.len(), 100);
    assert!(visitors.iter().all(|t| (56..=65).contains(&t.x()) && (56..=65).contains(&t.y())));
    assert!(visitors.iter().all(|&t| !sim.is_occupied(t)), "not on the gazebo");
    assert_eq!(money(&sim), (start.0 + 2_000, start.1 + 2_000, start.2));
    let in_use = sim.view().object(gazebo).unwrap().in_use.unwrap();
    assert_eq!((in_use.phase, in_use.frame), (UsePhase::Arriving, 0));
    let m = *sim.mailbox().get(id).unwrap();
    assert!(m.read && m.answered);
    // The Deer Hunter's club brings 40 deer.
    let deer = deliver(&mut sim, 4);
    mail(&mut sim, deer, MailAction::Yes);
    assert_eq!(sim.population(DEER), 40);
    assert_eq!(money(&sim).1, start.1 + 2_400);
}

#[test]
fn a_rental_without_a_gazebo_does_nothing_but_counts_as_answered() {
    let mut sim = sim();
    let start = money(&sim);
    let id = deliver(&mut sim, 2);
    let events = mail(&mut sim, id, MailAction::Yes);
    assert_eq!(events, [Event::FacilitySound { sound: 20_082, facility: GAZEBO }]);
    assert_eq!(money(&sim), start);
    assert!(sim.mailbox().get(id).unwrap().answered);
}

#[test]
fn a_rental_that_finds_no_tile_still_pays_and_completes() {
    let mut sim = sim();
    let gazebo = add(&mut sim, GAZEBO, 1, (60, 60))[0];
    // Water all around the gazebo: no tile within −4 … +5 is land.
    for x in 55..=66 {
        for y in 55..=66 {
            let t = at(x, y);
            if sim.view().object_at(t).is_none() {
                let old = sim.view().terrain(t);
                sim.view_mut().set_terrain(t, crate::Terrain { level: Level::Shallow, ..old });
            }
        }
    }
    let start = money(&sim);
    let id = deliver(&mut sim, 3);
    let fee = rental_terms(3).unwrap().fee.0;
    mail(&mut sim, id, MailAction::Yes);
    assert_eq!(money(&sim).0, start.0 + fee, "the fee is paid (R13)");
    let m = *sim.mailbox().get(id).unwrap();
    assert!(m.read && m.answered, "the Yes completes");
    assert_eq!(sim.view().creatures().count(), 0, "nobody placed");
    let in_use = sim.view().object(gazebo).unwrap().in_use.unwrap();
    assert_eq!(in_use.phase, UsePhase::Arriving, "the gazebo arrives");
}

#[test]
fn the_email_cheat_accepts_everything_again() {
    let mut sim = sim();
    add(&mut sim, GAZEBO, 1, (60, 60));
    let camping = deliver(&mut sim, 72);
    deliver(&mut sim, 39);
    deliver(&mut sim, 0);
    deliver(&mut sim, 31);
    mail(&mut sim, camping, MailAction::Yes);
    sim.view_mut().free_units.insert(ASPEN, 2);
    let start = money(&sim);
    let events = sim.apply(Command::Cheat("email".into()));
    assert!(events.contains(&Event::Cheat("EMAIL".into())));
    assert_eq!(sim.view().free_units.get(&ASPEN), Some(&40));
    assert_eq!(sim.view().creatures().filter(|(_, c)| c.is_visitor()).count(), 8);
    // $80 camping into Park Revenue, $200 rental into Eco Awards; the promotion isn't paid.
    assert_eq!(money(&sim), (start.0 + 280, start.1 + 200, start.2 + 80));
    assert!(sim.mailbox().messages().iter().all(|m| m.answered == (m.id == camping)));
    assert_eq!(sim.mailbox().messages().iter().filter(|m| m.read).count(), 1, "no marks");
    sim.apply(Command::Cheat("EMAIL".into()));
    assert_eq!(money(&sim).0, start.0 + 560, "again");
}

#[test]
fn deliver_mail_needs_a_park_and_an_entry() {
    let tables = table();
    let mut none = Sim::new(tables, 1);
    assert!(none.deliver_mail(3).is_none());
    let mut sim = sim();
    assert!(sim.deliver_mail(103).is_none());
    let (id, events) = sim.deliver_mail(102).unwrap();
    assert_eq!(events, [Event::MailArrived(id)]);
    assert_eq!(sim.mailbox().messages()[0].date, sim.view().calendar);
}

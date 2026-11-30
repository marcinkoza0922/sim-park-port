//! The mail ratings (`events.md` §3.1–3.4).

use super::*;
use crate::RangerClass;
use crate::evaluation::Source;
use crate::events::{MAIL_ON, PROMOTION_ON, promotion_due};

/// A census with `per` species in each category, `good` of all of them rated good.
fn park(per: u32, good: u32, thriving: u32) -> Census {
    Census {
        species: 6 * per,
        trees: per,
        shrubs: per,
        flowers: per,
        mammals: per,
        birds: per,
        reptiles: per,
        good,
        fair: 6 * per - good,
        thriving,
        ..Census::default()
    }
}

#[test]
fn promotion_criteria_per_class() {
    use RangerClass::{Duck, Elk, Owl, Skink, Wolf};
    // Skink → Duck: half good, three per category.
    assert_eq!(promotion_due(&park(3, 9, 0), Skink, 0), Some(true));
    assert_eq!(promotion_due(&park(3, 8, 0), Skink, 0), Some(false), "8/18 < 0.5");
    let mut short = park(3, 18, 0);
    short.reptiles = 2;
    assert_eq!(promotion_due(&short, Skink, 0), Some(false), "a category short");
    // Duck → Owl: 0.75, five per category, ten identifications.
    assert_eq!(promotion_due(&park(5, 23, 0), Duck, 10), Some(true), "22.5 of 30");
    assert_eq!(promotion_due(&park(5, 22, 0), Duck, 10), Some(false));
    assert_eq!(promotion_due(&park(5, 30, 0), Duck, 9), Some(false), "I < 10");
    assert_eq!(promotion_due(&park(4, 24, 0), Duck, 10), Some(false), "4 per category");
    // Owl → Wolf: 0.85, five each, Y ≥ 5, I ≥ 20; no hydrants or trash cans needed (X = 0).
    assert_eq!(promotion_due(&park(5, 26, 5), Owl, 20), Some(true), "25.5 of 30");
    assert_eq!(promotion_due(&park(5, 25, 5), Owl, 20), Some(false));
    assert_eq!(promotion_due(&park(5, 30, 4), Owl, 20), Some(false), "Y < 5");
    assert_eq!(promotion_due(&park(5, 30, 5), Owl, 19), Some(false), "I < 20");
    // Wolf → Elk: 0.95, eight each, Y ≥ 15, I ≥ 30; exactly 0.95 is enough.
    let elk = park(10, 57, 15);
    assert_eq!(promotion_due(&elk, Wolf, 30), Some(true), "57/60 = 0.95");
    assert_eq!(promotion_due(&park(10, 56, 15), Wolf, 30), Some(false));
    assert_eq!(promotion_due(&park(7, 42, 15), Wolf, 30), Some(false), "7 per category");
    assert_eq!(promotion_due(&park(10, 60, 14), Wolf, 30), Some(false));
    // Nothing past Elk, nothing rated with no species; money and visitors play no part.
    assert_eq!(promotion_due(&park(20, 120, 50), Elk, 99), None);
    assert_eq!(promotion_due(&Census::default(), Skink, 0), None);
}

#[test]
fn ratings_follow_the_census() {
    let mut sim = sim();
    // Rate many times: promotion due, a gazebo, a disaster in progress.
    let census = Census { gazebos: 1, ..park(3, 18, 0) };
    let mut eval = eval_with(census);
    add(&mut sim, ObjectType::GARBAGE_DUMP, 1, (100, 100));
    let mut boss = 0;
    let mut gazebo = 0;
    for _ in 0..1200 {
        super::super::rate::rate(&mut world(&mut sim), &mut eval);
        let s = &eval.sources;
        assert_eq!(s.mail_rating(Source::Promotion), PROMOTION_ON);
        assert_eq!(s.mail_rating(Source::GeneralMail), MAIL_ON, "a disaster in progress");
        assert_eq!(s.mail_rating(Source::HydrantReminders), 0);
        assert_eq!(s.mail_rating(Source::TrashReminders), 0);
        assert_eq!(s.mail_rating(Source::Jokes), 0, "Rizzo-only sources are left alone");
        assert_eq!(s.rizzo_rating(Source::Promotion), 1, "Rizzo ratings are 3G's");
        boss += u32::from(s.mail_rating(Source::BossReminders) > 0);
        gazebo += u32::from(s.mail_rating(Source::GazeboRequests) > 0);
    }
    assert!((520..680).contains(&boss), "boss reminders half the time: {boss}");
    // One gazebo: k = 1, rand(12) ≤ 1, 1/6.
    assert!((150..250).contains(&gazebo), "gazebo 1/6: {gazebo}");
}

#[test]
fn gazebo_odds_grow_with_gazebos_and_need_one() {
    let mut sim = sim();
    let rated = |sim: &mut Sim, gazebos: u32| {
        let mut eval = eval_with(Census { gazebos, ..Census::default() });
        let mut on = 0;
        for _ in 0..2400 {
            super::super::rate::rate(&mut world(sim), &mut eval);
            on += u32::from(eval.sources.mail_rating(Source::GazeboRequests) > 0);
        }
        on
    };
    assert_eq!(rated(&mut sim, 0), 0);
    let state = sim.state.rng;
    // Without a gazebo and without a disaster, two coins are drawn per rating (boss and
    // general); with one, rand(12) too.
    super::super::rate::rate(&mut world(&mut sim), &mut eval_with(Census::default()));
    let mut two = state;
    two.next_u15();
    two.next_u15();
    assert_eq!(sim.state.rng, two);
    // (k + 1) / 12: 4 gazebos k = 2 → 1/4; 40 gazebos k = 10 (capped) → 11/12.
    let four = rated(&mut sim, 4);
    assert!((500..700).contains(&four), "{four}");
    let many = rated(&mut sim, 40);
    assert!((2100..2300).contains(&many), "{many}");
}

#[test]
fn general_mail_is_a_coin_without_a_disaster() {
    let mut sim = sim();
    let mut eval = eval_with(Census::default());
    let mut on = 0;
    for _ in 0..1000 {
        super::super::rate::rate(&mut world(&mut sim), &mut eval);
        on += u32::from(eval.sources.mail_rating(Source::GeneralMail) > 0);
        assert_eq!(eval.sources.mail_rating(Source::Promotion), 0, "N = 0");
    }
    assert!((430..570).contains(&on), "{on}");
}

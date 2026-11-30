//! Usage records (`rizzo.md` §4) and every source's pick list (§5).

use super::*;
use crate::RunningTotals;
use crate::evaluation::Source;
use crate::rizzo::lines::{Ctx, pick};
use crate::rizzo::usage::Usage;
use crate::save::{Reader, Writer};
use crate::tests::support::{CATTAIL, LILY, MALLARD};

fn ask(sim: &mut Sim, source: Source, usage: &mut Usage, census: &Census) -> Option<u32> {
    ask_with(sim, source, usage, census, &RunningTotals::default(), false)
}

fn ask_with(
    sim: &mut Sim,
    source: Source,
    usage: &mut Usage,
    census: &Census,
    totals: &RunningTotals,
    terrain_mode: bool,
) -> Option<u32> {
    let ctx = Ctx { census, totals, terrain_mode };
    pick(source, &mut world(sim), usage, &ctx)
}

#[test]
fn a_record_counts_its_period_and_its_uses() {
    let mut u = Usage::default();
    // q = 2: never the first time, then every second time, condition or not.
    assert!(!u.reach(1, 2, 2, true));
    assert!(u.reach(1, 2, 2, true));
    assert!(!u.reach(1, 2, 2, true));
    assert!(!u.reach(1, 2, 2, false), "eligible, but the condition fails");
    assert!(!u.reach(1, 2, 2, true));
    assert!(u.reach(1, 2, 2, true));
    assert!(u.exhausted(1));
    for _ in 0..4 {
        assert!(!u.reach(1, 2, 2, true), "used up");
    }
    // A record keeps the limits it was created with.
    assert!(u.reach(2, 1, 1, true));
    assert!(!u.reach(2, 3, 1, true));
    let r = u.get(2).unwrap();
    assert_eq!((r.uses, r.max_uses, r.period), (1, 1, 1));
    // q = 3: the third reach.
    assert!(!u.once(3, false));
    assert!(!u.reach(4, 1, 3, true) && !u.reach(4, 1, 3, true) && u.reach(4, 1, 3, true));
    // Saved and loaded whole.
    let mut w = Writer::new();
    u.save(&mut w);
    let bytes = w.into_bytes();
    let mut r = Reader::new(&bytes);
    assert_eq!(Usage::load(&mut r).unwrap(), u);
    assert!(r.is_empty());
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() = 1; // the last record's max uses stays, its counter …
    bad[bytes.len() - 2] = 9; // … now beyond its period
    Usage::load(&mut Reader::new(&bad)).unwrap_err();
}

#[test]
fn jokes_come_in_sequence() {
    let mut sim = sim();
    let mut u = Usage::default();
    let c = Census::default();
    let said: Vec<_> = (0..6).map(|_| ask(&mut sim, Source::Jokes, &mut u, &c)).collect();
    assert_eq!(said, [Some(2700), Some(2701), Some(2702), Some(2704), Some(2705), None]);
}

#[test]
fn advice_in_terrain_mode_names_where_the_species_lives() {
    for (species, line) in [(LILY, 2100), (CATTAIL, 2102), (MALLARD, 2103)] {
        let mut sim = sim();
        sim.state.hint.species = Some(species);
        let mut u = Usage::default();
        let c = Census::default();
        let t = RunningTotals::default();
        assert_eq!(ask_with(&mut sim, Source::Advice, &mut u, &c, &t, true), Some(line));
        // Said up to 255 times.
        assert_eq!(ask_with(&mut sim, Source::Advice, &mut u, &c, &t, true), Some(line));
    }
    // An animal of deep water only, here the Mallard's water form.
    let mut sim = sim();
    sim.state.hint.species = Some(crate::tests::support::MALLARD_WATER);
    let t = RunningTotals::default();
    let line =
        ask_with(&mut sim, Source::Advice, &mut Usage::default(), &Census::default(), &t, true);
    assert_eq!(line, Some(2101));
}

#[test]
fn advice_without_a_hint() {
    let mut sim = sim();
    let mut u = Usage::default();
    let c = Census::default();
    // 2115 needs I > 19; 2116 a 1 in 5 draw.
    sim.state.session.identified_count = 20;
    assert_eq!(ask(&mut sim, Source::Advice, &mut u, &c), Some(2115));
    rng_where(&mut sim, |r| r.below(5) == 0);
    assert_eq!(ask(&mut sim, Source::Advice, &mut u, &c), Some(2116));
    rng_where(&mut sim, |r| r.below(5) == 1);
    assert_eq!(ask(&mut sim, Source::Advice, &mut u, &c), None);
    // 2106: idle for more than 300 s and five species or fewer.
    sim.apply(Command::Elapsed { ms: 300_001 });
    assert_eq!(ask(&mut sim, Source::Advice, &mut u, &c), Some(2106));
    // Adaptable species (G/N > 0.7) or not enough of them (< 0.6), from 11 species.
    let good = Census { species: 11, good: 8, ..c };
    assert_eq!(ask(&mut sim, Source::Advice, &mut u, &good), Some(2105));
    let poor = Census { species: 11, good: 6, ..c };
    assert_eq!(ask(&mut sim, Source::Advice, &mut u, &poor), Some(2104));
    // Hungry animals: ⌊(nM + nB + nR) / 4⌋ < H.
    let animals = Census { mammals: 4, birds: 3, ..c };
    let t = RunningTotals { hungry: 1, ..RunningTotals::default() };
    assert_eq!(ask_with(&mut sim, Source::Advice, &mut u, &animals, &t, false), None);
    let t = RunningTotals { hungry: 2, ..t };
    assert_eq!(ask_with(&mut sim, Source::Advice, &mut u, &animals, &t, false), Some(2109));
    assert_eq!(ask_with(&mut sim, Source::Advice, &mut u, &animals, &t, false), Some(2110));
    assert_eq!(ask_with(&mut sim, Source::Advice, &mut u, &animals, &t, false), None);
}

#[test]
fn the_promotion_line_follows_the_class() {
    let mut sim = sim();
    let mut u = Usage::default();
    let c = Census::default();
    assert_eq!(ask(&mut sim, Source::Promotion, &mut u, &c), Some(5004), "Skink");
    assert_eq!(ask(&mut sim, Source::Promotion, &mut u, &c), None);
    let mut u = Usage::default();
    sim.view_mut().ranger_class = crate::RangerClass::Owl;
    assert_eq!(ask(&mut sim, Source::Promotion, &mut u, &c), Some(5001));
    assert_eq!(ask(&mut sim, Source::Promotion, &mut u, &c), Some(5004));
    sim.view_mut().ranger_class = crate::RangerClass::Elk;
    assert_eq!(ask(&mut sim, Source::Promotion, &mut u, &c), Some(5003));
    assert_eq!(ask(&mut sim, Source::Promotion, &mut u, &c), None);
}

#[test]
fn boss_reminders() {
    let mut sim = sim();
    let mut u = Usage::default();
    let c = Census::default();
    // Low money: never the first time, then every second time, twice each.
    sim.view_mut().money = crate::Money(99);
    let said: Vec<_> = (0..10).map(|_| ask(&mut sim, Source::BossReminders, &mut u, &c)).collect();
    let low = [None, Some(2408), Some(2406), Some(2408), None, Some(2406), None, None, None, None];
    assert_eq!(said, low);
    // A quick learner: two of every category and I ≥ 16.
    let every = Census {
        trees: 2,
        shrubs: 2,
        flowers: 2,
        mammals: 2,
        birds: 2,
        reptiles: 2,
        species: 12,
        ..c
    };
    sim.state.session.identified_count = 16;
    assert_eq!(ask(&mut sim, Source::BossReminders, &mut u, &every), Some(2404));
    // The identification backlog: I / N < 0.3 with N ≥ 3 (q = 3).
    sim.state.session.identified_count = 0;
    let three = Census { species: 3, ..c };
    let said: Vec<_> =
        (0..3).map(|_| ask(&mut sim, Source::BossReminders, &mut u, &three)).collect();
    assert_eq!(said, [None, None, Some(2407)]);
    // Ten years on: thriving species, then a declining park (D ≥ 4 from year 2, q = 2).
    let mut u = Usage::default();
    sim.view_mut().money = crate::Money(5_000);
    sim.view_mut().calendar.step = 48 * 10;
    sim.state.session.identified_count = 16;
    let thriving = Census { thriving: 26, ..c };
    assert_eq!(ask(&mut sim, Source::BossReminders, &mut u, &thriving), Some(2400));
    assert_eq!(ask(&mut sim, Source::BossReminders, &mut u, &thriving), Some(2402));
    let t = RunningTotals { declining: 4, unhealthy: 20, ..RunningTotals::default() };
    let line =
        |sim: &mut Sim, u: &mut Usage| ask_with(sim, Source::BossReminders, u, &c, &t, false);
    // 2401 (q = 3) and 2405 (q = 2) are reached every time.
    assert_eq!([line(&mut sim, &mut u), line(&mut sim, &mut u)], [None, Some(2405)]);
    assert_eq!(line(&mut sim, &mut u), Some(2401));
}

#[test]
fn getting_started_pairs() {
    let mut sim = sim();
    let mut u = Usage::default();
    let c = Census { trees: 1, species: 1, ..Census::default() };
    // Not idle: the first pair can't speak; the second can (a plant, N ≤ 3).
    let first = ask(&mut sim, Source::GettingStarted, &mut u, &c);
    assert!(matches!(first, Some(2001 | 2002)), "{first:?}");
    let mut seen = vec![first.unwrap()];
    for _ in 0..40 {
        if let Some(l) = ask(&mut sim, Source::GettingStarted, &mut u, &c) {
            seen.push(l);
        }
    }
    seen.sort_unstable();
    assert_eq!(seen, [2001, 2002, 2004, 2114]);
    // Idle for more than 180 s with few plants: 2000 or 2003.
    let mut u = Usage::default();
    sim.apply(Command::Elapsed { ms: 180_001 });
    let line = ask(&mut sim, Source::GettingStarted, &mut u, &c);
    assert!(matches!(line, Some(2000 | 2003)), "{line:?}");
}

#[test]
fn trampling_general_mail_and_gazebo_requests() {
    let mut sim = sim();
    let mut u = Usage::default();
    let c = Census::default();
    let lines: Vec<_> =
        (0..30).filter_map(|_| ask(&mut sim, Source::Trampling, &mut u, &c)).collect();
    assert!((1400..=1402).contains(&lines[0]));
    let later: Vec<_> = lines.iter().copied().filter(|&l| l > 1403).collect();
    assert_eq!(later, [1404, 1405, 1406], "in order");
    let mut all = lines;
    all.sort_unstable();
    assert_eq!(all, [1400, 1401, 1402, 1404, 1405, 1406]);
    // General mail: with fewer than four messages only the identification line (q = 2).
    let mut u = Usage::default();
    let few = Census { species: 4, ..c };
    let said: Vec<_> = (0..4).map(|_| ask(&mut sim, Source::GeneralMail, &mut u, &few)).collect();
    assert_eq!(said, [None, Some(2605), None, Some(2605)]);
    // With four messages, 2606 or 2607 on their second reach with a coin.
    for e in 0..4 {
        crate::events::deliver(&mut world(&mut sim), 36 + e);
    }
    let mut u = Usage::default();
    let mut seen = vec![];
    for _ in 0..40 {
        seen.extend(ask(&mut sim, Source::GeneralMail, &mut u, &c));
    }
    seen.sort_unstable();
    assert_eq!(seen, [2606, 2606, 2607, 2607]);
    // Gazebo requests: 2108 with a Gazebo, then 2500; 2500 alone without one.
    let mut u = Usage::default();
    let g = Census { gazebos: 1, ..c };
    assert_eq!(ask(&mut sim, Source::GazeboRequests, &mut u, &g), Some(2108));
    assert_eq!(ask(&mut sim, Source::GazeboRequests, &mut u, &g), Some(2500));
    assert_eq!(ask(&mut sim, Source::GazeboRequests, &mut u, &g), None);
    let mut u = Usage::default();
    assert_eq!(ask(&mut sim, Source::GazeboRequests, &mut u, &c), Some(2500));
    assert_eq!(ask(&mut sim, Source::HydrantReminders, &mut u, &c), None);
}

/// Uses the nature facts up to and including `last`, in list order.
fn used_through(u: &mut Usage, last: u32) {
    for clip in [7005, 7000, 8000, 8001, 8002, 8003, 8004, 8005, 8006, 8007, 8008, 8009, 8010] {
        u.once(clip, true);
        if clip == last {
            return;
        }
    }
    for clip in [8011, 8012, 8013, 8014, 8016, 8017, 8018, 7001, 8019, 8020, 8021, 8022] {
        u.once(clip, true);
        if clip == last {
            return;
        }
    }
    for clip in [8023, 8024, 8025, 8026, 8027, 8028, 8029, 8030, 8031, 8032, 7002, 7003] {
        u.once(clip, true);
        if clip == last {
            return;
        }
    }
}

#[test]
fn nature_facts() {
    let mut sim = sim();
    let mut u = Usage::default();
    let c = Census::default();
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), Some(7005));
    // 7000 on heads.
    rng_where(&mut sim, |r| r.below(2) == 0);
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), Some(7000));
    // 8000 needs six Saguaros as well as its coin.
    rng_where(&mut sim, |r| r.below(2) == 0);
    let skipped = ask(&mut sim, Source::NatureFacts, &mut u, &c);
    assert_ne!(skipped, Some(8000));
    let mut u = Usage::default();
    used_through(&mut u, 7000);
    add(&mut sim, SAGUARO, 6, (10, 10));
    rng_where(&mut sim, |r| r.below(2) == 0);
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), Some(8000));
    // 8011: six Horned Toads need no coin.
    let mut u = Usage::default();
    used_through(&mut u, 8010);
    add(&mut sim, HORNED_TOAD, 6, (10, 30));
    rng_where(&mut sim, |r| r.below(2) == 1);
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), Some(8011));
    // 8032: a hungry snake.
    let mut u = Usage::default();
    used_through(&mut u, 8031);
    add(&mut sim, GARTER_SNAKE, 1, (10, 40));
    let starving = crate::Tally { running: [0.0, 0.0, 0.0, 0.0, 1.0], ..Default::default() };
    sim.state.tallies.insert(GARTER_SNAKE, starving);
    rng_where(&mut sim, |r| r.below(2) == 0);
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), Some(8032));
    // 8033 and 8034 take 7003's coin, drawn although 7003 was said.
    let mut u = Usage::default();
    used_through(&mut u, 7003);
    let coins = |heads: bool| {
        move |r: &mut Rng| {
            for _ in 0..35 {
                r.below(2);
            }
            (r.below(2) == 0) == heads
        }
    };
    rng_where(&mut sim, coins(true));
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), Some(8033));
    rng_where(&mut sim, coins(true));
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), Some(8034));
    rng_where(&mut sim, coins(false));
    assert_eq!(ask(&mut sim, Source::NatureFacts, &mut u, &c), None);
}

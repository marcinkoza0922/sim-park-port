//! The disaster roll: pressure growth and clamps, the cases, the dump-then-alien test, and the
//! pressures' lifetime.

use crate::hazards::roll::{Counts, Pressures, roll, whole};
use crate::rng::Rng;
use crate::session::DisasterKind;
use crate::{Command, Event, TICKS_PER_WEEK};

use super::support::{
    BLUEBELL, CAMPFIRE, DUMP, GARBAGE, PELICAN, Park, pressures, rng_giving, rng_where,
    set_pressures, sim, tile,
};

fn started(events: &[Event]) -> Vec<DisasterKind> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::DisasterStarted(k) => Some(*k),
            _ => None,
        })
        .collect()
}

#[test]
fn pressures_grow_one_addition_at_a_time_in_double_precision() {
    let mut p = Pressures::default();
    let counts = Counts { visitors: 3, campfires: 2, garbage: 4, pelicans: 5 };
    p.grow(counts);
    let mut fire = 0.0f64;
    fire += 0.1;
    fire += 0.2 * 3.0;
    fire += 0.3 * 2.0;
    assert_eq!(p.fire.to_bits(), fire.to_bits());
    let mut kudzu = 0.0f64;
    kudzu += 0.02;
    kudzu += 0.02 * 3.0;
    assert_eq!(p.kudzu.to_bits(), kudzu.to_bits());
    assert!((p.dump - 1.0).abs() < 1e-12 && (p.aliens - 4.2).abs() < 1e-12);
    // With nothing in the park, 0.1 a roll: ten rolls are just under 1 in binary.
    let mut p = Pressures::default();
    for _ in 0..10 {
        p.grow(Counts::default());
    }
    assert_eq!(whole(p.fire), 0, "0.1 added ten times is 0.9999…");
    p.grow(Counts::default());
    assert_eq!(whole(p.fire), 1);
}

#[test]
fn pressures_clamp_and_kudzu_jumps() {
    let mut p = Pressures { fire: 949.95, kudzu: 749.97, dump: 999.9, aliens: 2199.5 };
    p.grow(Counts::default());
    assert!((p.fire - 950.0).abs() < f64::EPSILON);
    assert!((p.kudzu - 749.99).abs() < 1e-9, "749.99: not over 750 yet: {}", p.kudzu);
    assert!((p.dump - 1000.0).abs() < f64::EPSILON);
    assert!((p.aliens - 2200.0).abs() < f64::EPSILON);
    p.grow(Counts::default());
    assert!((p.kudzu - 800.0).abs() < f64::EPSILON, "over 750: 800");
    let mut q = Pressures { kudzu: 750.0, ..Pressures::default() };
    q.grow(Counts::default());
    assert!((q.kudzu - 800.0).abs() < f64::EPSILON, "750.02 > 750");
}

#[test]
fn counts_are_live_campfires_garbage_and_pelicans() {
    let mut park = Park::new();
    park.fixed(CAMPFIRE, tile(1, 1));
    park.fixed(GARBAGE, tile(2, 1));
    park.fixed(GARBAGE, tile(3, 1));
    park.creature(PELICAN, tile(4, 1));
    park.creature(crate::ObjectType::VISITOR, tile(5, 1));
    let (counts, _) = park.run(|w| Counts::of(w));
    assert_eq!(counts, Counts { visitors: 1, campfires: 1, garbage: 2, pelicans: 1 });
}

/// Runs one roll on `park` with pressures `p` and the generator `rng`.
fn roll_with(park: &mut Park, p: &mut Pressures, rng: Rng) -> Vec<DisasterKind> {
    park.rng(rng);
    let ((), events) = park.run(|w| roll(w, p));
    started(&events)
}

#[test]
fn a_certain_kudzu_case_after_the_jump() {
    let mut park = Park::new();
    park.fixed(BLUEBELL, tile(10, 10));
    let mut p = Pressures { kudzu: 750.0, fire: 3.0, ..Pressures::default() };
    // Case 1: rand(801 − 800) = rand(1) is always 0.
    let got = roll_with(&mut park, &mut p, rng_giving(&[(4, 1)]));
    assert_eq!(got, [DisasterKind::Kudzu]);
    assert!(p.kudzu.abs() < f64::EPSILON, "reset");
    assert!((p.fire - 3.1).abs() < 1e-9, "the others keep growing");
}

#[test]
fn a_failed_test_keeps_the_pressure_and_a_success_resets_it_even_with_nothing_to_burn() {
    let mut park = Park::new();
    let mut p = Pressures { fire: 940.0, ..Pressures::default() };
    // Case 0, rand(1001 − 940) = rand(61) ≠ 0.
    let got = roll_with(&mut park, &mut p, rng_where(&[(4, &|c| c == 0), (61, &|d| d != 0)]));
    assert_eq!(got, []);
    assert!((p.fire - 940.1).abs() < 1e-9);
    // Case 0 again, the test passes; the park has nothing to burn.
    let got = roll_with(&mut park, &mut p, rng_giving(&[(4, 0), (61, 0)]));
    assert!(got.is_empty(), "no fire starts in an empty park");
    assert!(p.fire.abs() < f64::EPSILON, "but the pressure is reset");
}

#[test]
fn the_dump_case_also_makes_the_alien_test() {
    let mut park = Park::new();
    let mut p = Pressures { aliens: 2199.9, dump: 10.0, ..Pressures::default() };
    // Case 2: the dump fails (rand(1201 − 10) ≠ 0), then the alien test rand(301) = 0.
    let rng = rng_where(&[(4, &|c| c == 2), (1191, &|d| d != 0), (301, &|a| a == 0)]);
    let got = roll_with(&mut park, &mut p, rng);
    assert_eq!(got, [DisasterKind::Aliens]);
    assert!(p.aliens.abs() < f64::EPSILON);
    assert!((p.dump - 10.2).abs() < 1e-9);
    // Case 3: the alien test alone.
    let mut park = Park::new();
    let mut p = Pressures { aliens: 2200.0, ..Pressures::default() };
    let got = roll_with(&mut park, &mut p, rng_giving(&[(4, 3), (301, 0)]));
    assert_eq!(got, [DisasterKind::Aliens]);
    // Case 1 makes no alien test: a certain kudzu case with nothing to convert.
    let mut park = Park::new();
    let mut p = Pressures { kudzu: 800.0, aliens: 2200.0, ..Pressures::default() };
    assert_eq!(roll_with(&mut park, &mut p, rng_giving(&[(4, 1)])), []);
    assert!((p.aliens - 2200.0).abs() < f64::EPSILON, "no alien test, no reset");
}

#[test]
fn a_dump_and_an_alien_invasion_can_start_in_one_roll() {
    let p0 = Pressures { aliens: 2200.0, dump: 1000.0, ..Pressures::default() };
    // Seeds whose case is 2 and dump test passes; among them one where the alien test passes
    // too, after the dump's own draws.
    let found = (0..2_000_000u32).map(Rng::new).find_map(|start| {
        let mut r = start;
        if r.below(4) != 2 || r.below(201) != 0 {
            return None;
        }
        let mut park = Park::new();
        let mut p = p0;
        let got = roll_with(&mut park, &mut p, start);
        (got.len() == 2).then_some((got, p, park))
    });
    let (got, p, park) = found.expect("a seed with both");
    assert_eq!(got, [DisasterKind::GarbageDump, DisasterKind::Aliens]);
    assert!(p.dump.abs() < f64::EPSILON && p.aliens.abs() < f64::EPSILON);
    assert_eq!(park.count(DUMP), 1);
    assert_eq!(park.state.session.disaster_note, Some(DisasterKind::Aliens), "the later note");
}

#[test]
fn the_roll_waits_for_the_core_gates() {
    let mut s = sim();
    for _ in 0..TICKS_PER_WEEK {
        s.tick();
    }
    assert!((pressures(&s).fire - 0.1).abs() < 1e-12, "one roll a week");
    s.apply(Command::SetNoDisasters(true));
    for _ in 0..TICKS_PER_WEEK {
        s.tick();
    }
    assert!((pressures(&s).fire - 0.1).abs() < 1e-12, "No Disasters: no growth");
    s.apply(Command::SetNoDisasters(false));
    s.apply(Command::SetPaused(true));
    for _ in 0..TICKS_PER_WEEK {
        s.tick();
    }
    assert!((pressures(&s).fire - 0.1).abs() < 1e-12, "paused: no growth");
    s.apply(Command::SetPaused(false));
    // A disaster in progress (Kudzu on the map) stops the roll too.
    super::support::put(&mut s, super::support::KUDZU, tile(3, 3));
    for _ in 0..TICKS_PER_WEEK {
        s.tick();
    }
    assert!((pressures(&s).fire - 0.1).abs() < 1e-12, "in progress: no growth");
}

#[test]
fn pressures_are_session_state() {
    let mut s = sim();
    let p = Pressures { fire: 12.5, kudzu: 1.0, dump: 2.0, aliens: 3.0 };
    set_pressures(&mut s, p);
    let saved = s.save();
    // Park > Open keeps them.
    s.open(&saved).unwrap();
    assert_eq!(pressures(&s), p);
    // A new map keeps them, a new park zeroes them.
    s.apply(Command::NewMap);
    assert_eq!(pressures(&s), p);
    set_pressures(&mut s, p);
    s.apply(Command::NewPark {
        name: "Next".into(),
        difficulty: crate::Difficulty::Easy,
        climate: crate::Climate::Tropical,
    });
    assert_eq!(pressures(&s), Pressures::default());
    // A load is a new session: fresh.
    set_pressures(&mut s, p);
    let loaded = s.reload(&s.save()).unwrap();
    assert_eq!(pressures(&loaded), Pressures::default());
    // They're hashed.
    let mut other = s.clone();
    set_pressures(&mut other, Pressures { fire: 12.25, ..p });
    assert_ne!(s.state_hash(), other.state_hash());
}

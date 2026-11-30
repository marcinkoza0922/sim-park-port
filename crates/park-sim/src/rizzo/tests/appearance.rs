//! Building an appearance (`rizzo.md` §3, §6): the walk over the sorted sources, the line
//! limit, the greeting, farewell and exit draw, the snack scene and the fillers.

use super::*;
use crate::rizzo::appearance::build;
use crate::rizzo::usage::Usage;
use crate::{Appearance, AppearanceSide, SnackScene, Source};

/// An evaluation where only `rated` sources rate above 0, with these ratings.
fn rated(rated: &[(Source, i32)]) -> Evaluation {
    let mut eval = eval_with(Census::default());
    for s in Source::ALL {
        eval.sources.set_rizzo_rating(s, 0);
    }
    for &(s, r) in rated {
        eval.sources.set_rizzo_rating(s, r);
    }
    eval
}

fn make(sim: &mut Sim, eval: &mut Evaluation, side: AppearanceSide) -> Option<Appearance> {
    build(&mut world(sim), eval, &mut Usage::default(), false, side)
}

#[test]
fn lines_follow_the_ratings_and_the_list_keeps_its_new_order() {
    let mut sim = sim();
    let mut eval = rated(&[
        (Source::NatureFacts, 600_000),
        (Source::Jokes, 900_000),
        (Source::Promotion, 700_000),
        (Source::Advice, -5),
    ]);
    let a = make(&mut sim, &mut eval, AppearanceSide::Left).unwrap();
    assert_eq!(a.lines, [2700, 5004, 7005]);
    assert_eq!(a.side, AppearanceSide::Left);
    assert_eq!(a.snack, None, "no snack on the left");
    let order = eval.sources.order();
    assert_eq!(
        order[..4],
        [Source::Jokes, Source::Promotion, Source::NatureFacts, Source::BossReminders]
    );
    assert_eq!(order[10], Source::Advice, "below the zeros");
    // A source with nothing to say is skipped (hydrant reminders have no lines).
    let mut eval = rated(&[(Source::HydrantReminders, 900_000), (Source::Jokes, 1)]);
    assert_eq!(make(&mut sim, &mut eval, AppearanceSide::Bottom).unwrap().lines, [2700]);
}

#[test]
fn no_line_no_appearance_and_one_draw() {
    let mut sim = sim();
    let mut eval = rated(&[(Source::HydrantReminders, 1)]);
    let mut expected = sim.state.rng;
    expected.below(5);
    assert_eq!(make(&mut sim, &mut eval, AppearanceSide::Bottom), None);
    assert_eq!(sim.state.rng, expected);
}

#[test]
fn greeting_farewell_and_exit_come_from_one_draw_after_three_discards() {
    let mut sim = sim();
    // Jokes draw nothing in their pick: limit, three discards, r, then the snack roll.
    let mut probe = sim.state.rng;
    probe.below(5);
    for _ in 0..3 {
        probe.next_u15();
    }
    let r = probe.below(32_768);
    let mut eval = rated(&[(Source::Jokes, 1)]);
    let a = make(&mut sim, &mut eval, AppearanceSide::Left).unwrap();
    assert_eq!((a.greeting, a.farewell, a.exit_sound), (1100 + r % 4, 2200 + r % 4, 1800 + r % 3));
    assert_eq!(sim.state.rng, probe, "the left side rolls no snack; one line, no fillers");
    // Every pairing of greeting and exit comes up.
    let mut pairs = std::collections::BTreeSet::new();
    for _ in 0..400 {
        let mut eval = rated(&[(Source::Jokes, 1)]);
        let a = make(&mut sim, &mut eval, AppearanceSide::Bottom).unwrap();
        assert_eq!(a.farewell - 2200, a.greeting - 1100);
        pairs.insert((a.greeting, a.exit_sound));
    }
    assert_eq!(pairs.len(), 12);
}

#[test]
fn three_or_four_lines_fillers_and_snacks() {
    let mut sim = sim();
    let all = [
        (Source::Jokes, 5),
        (Source::Promotion, 4),
        (Source::NatureFacts, 3),
        (Source::GazeboRequests, 2),
        (Source::Trampling, 1),
    ];
    let (mut four, mut fillers, mut later, mut snacks) = (0, 0, 0, [0; 2]);
    for _ in 0..3_000 {
        let mut eval = rated(&all);
        let a = make(&mut sim, &mut eval, AppearanceSide::Bottom).unwrap();
        assert!(matches!(a.lines.len(), 3 | 4));
        if a.lines.len() == 4 {
            four += 1;
        }
        assert_eq!(a.fillers.len(), a.lines.len());
        assert_eq!(a.fillers[0], None, "never before the first line");
        later += a.lines.len() - 1;
        for f in a.fillers.iter().flatten() {
            assert!((6000..=6013).contains(f));
            fillers += 1;
        }
        match a.snack {
            Some(SnackScene::Pictee) => snacks[0] += 1,
            Some(SnackScene::CatchFly) => snacks[1] += 1,
            None => {}
        }
    }
    assert!((520..680).contains(&four), "{four} of 3000 with four lines");
    let share = f64::from(fillers) / f64::from(u32::try_from(later).unwrap());
    assert!((0.30..0.37).contains(&share), "{share}");
    assert!((60..140).contains(&(snacks[0] + snacks[1])), "{snacks:?}");
    assert!(snacks[0] > 20 && snacks[1] > 20, "{snacks:?}");
}

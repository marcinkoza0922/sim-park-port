//! The microphone (`rizzo.md` §10, `animals.md` §15, `visitors.md` §9): every branch.

use super::*;
use crate::rizzo::mic::{animal_content, threshold};
use crate::tallies::Tally;
use crate::tests::support::{ELM, ELM_SAPLING, MALLARD, MALLARD_WATER};

fn mic(sim: &mut Sim, id: ObjectId) -> Vec<Event> {
    sim.apply(Command::Microphone { tile: tile(1, 1), target: Some(id) })
}

fn report(sim: &mut Sim, id: ObjectId) -> Vec<u32> {
    match mic(sim, id).as_slice() {
        [Event::MicReport(clips)] => clips.clone(),
        other => panic!("no report: {other:?}"),
    }
}

/// A tally with these running values (climate, water, disturbance, predation, starvation)
/// and their sum as the total.
fn tally(running: [f32; 5]) -> Tally {
    Tally { running, total: running.iter().sum(), ..Tally::default() }
}

fn set_health(sim: &mut Sim, id: ObjectId, health: u8) {
    sim.state.individuals.get_mut(&id).unwrap().health = health;
}

#[test]
fn a_visitor_remarks_kudzu_sounds_and_structures_say_nothing() {
    let mut sim = sim();
    let v = add(&mut sim, ObjectType::VISITOR, 1, (10, 10))[0];
    let events = mic(&mut sim, v);
    let set = u32::from(sim.view().creature(v).unwrap().colours.unwrap().0 % 4);
    let count = [36, 16, 13, 9][usize::try_from(set).unwrap()];
    assert!(
        matches!(events[..], [Event::Remark(c)] if (1000 + 100 * set..1000 + 100 * set + count).contains(&c))
    );
    let k = add(&mut sim, KUDZU, 1, (20, 20))[0];
    assert_eq!(mic(&mut sim, k), [Event::MicKudzu]);
    let g = add(&mut sim, GAZEBO, 1, (30, 30))[0];
    assert_eq!(mic(&mut sim, g), []);
    assert_eq!(sim.apply(Command::Microphone { tile: tile(1, 1), target: None }), []);
}

#[test]
fn types_the_player_cant_buy_say_nothing_but_stages_and_water_forms_report_as_theirs() {
    let mut sim = sim();
    let filler = add(&mut sim, ObjectType(100), 1, (10, 10))[0];
    assert_eq!(mic(&mut sim, filler), []);
    let cardless = add(&mut sim, ObjectType(107), 1, (12, 12))[0];
    assert_eq!(mic(&mut sim, cardless), []);
    let sapling = add(&mut sim, ELM_SAPLING, 1, (14, 14))[0];
    assert_eq!(report(&mut sim, sapling)[0], 28_000 + u32::from(ELM.0));
    let duck = add(&mut sim, MALLARD_WATER, 1, (16, 16))[0];
    assert_eq!(report(&mut sim, duck)[0], 28_000 + u32::from(MALLARD.0));
}

#[test]
fn a_content_plant_says_one_of_two_lines() {
    let mut sim = sim();
    let oak = add(&mut sim, OAK, 1, (10, 10))[0];
    let b = oak.0 & 1;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        let clips = report(&mut sim, oak);
        assert_eq!(clips.len(), 2);
        seen.insert(clips[1]);
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [2913 + b, 2915 + b]);
    // 0.6 · h_max (40) is 24: content at 24, unhappy at 23.
    set_health(&mut sim, oak, 24);
    assert_ne!(report(&mut sim, oak)[1], 3000 + b);
    set_health(&mut sim, oak, 23);
    assert_eq!(report(&mut sim, oak), [28_004, 3000 + b]);
}

#[test]
fn an_unhappy_plant_names_each_cause_above_a_fifth_of_its_total() {
    let mut sim = sim();
    let shrub = add(&mut sim, POOR_SHRUB, 1, (10, 10))[0];
    set_health(&mut sim, shrub, 1);
    let b = shrub.0 & 1;
    // θ = 0.2 · 10 = 2: water 3 (too dry: wet-only in a moderate park), disturbance 2 (not
    // above), climate tiny (any amount), predation 3, starvation 2.
    sim.state.tallies.insert(POOR_SHRUB, tally([0.001, 3.0, 2.0, 3.0, 2.0]));
    for _ in 0..30 {
        let clips = report(&mut sim, shrub);
        assert_eq!(clips[..3], [28_056, 3000 + b, 3032 + b]);
        assert!([3002, 3006, 3013].map(|c| c + b).contains(&clips[3]), "{clips:?}");
        assert!([3016 + b, 3018, 3019 + b].contains(&clips[4]), "{clips:?}");
        assert_eq!(clips.len(), 5);
    }
    // Too wet: a dry-only shrub; disturbance and starvation above θ.
    let dry = add(&mut sim, ObjectType(57), 1, (20, 20))[0];
    set_health(&mut sim, dry, 1);
    let b = dry.0 & 1;
    sim.state.tallies.insert(ObjectType(57), tally([0.0, 3.0, 3.0, 0.0, 3.0]));
    let clips = report(&mut sim, dry);
    assert!([3034 + b, 3036 + b].contains(&clips[2]), "{clips:?}");
    assert_eq!(clips[3], 3021 + b);
    assert!([3004 + b, 3009 + b, 3011 + b, 3015].contains(&clips[4]), "{clips:?}");
}

#[test]
fn a_dead_plant_may_hum_then_names_the_causes() {
    let mut sim = sim();
    let oak = add(&mut sim, OAK, 1, (10, 10))[0];
    let b = oak.0 & 1;
    sim.view_mut().edit_object(oak, |s| s.dead = true);
    set_health(&mut sim, oak, 0);
    // Climate counts here only above θ (= 2): 3 is.
    sim.state.tallies.insert(OAK, tally([3.0, 0.0, 0.0, 3.0, 4.0]));
    let mut hums = 0;
    for _ in 0..1_000 {
        let mut clips = report(&mut sim, oak);
        assert_eq!(clips[0], 28_004);
        if clips[1] == 3023 {
            hums += 1;
            clips.remove(1);
        }
        assert_eq!(clips[1], 3030 + b);
        assert!([3002, 3006, 3013].map(|c| c + b).contains(&clips[2]), "{clips:?}");
        assert_eq!(clips[3], 3028 + b);
        assert!([3024 + b, 3026 + b].contains(&clips[4]), "{clips:?}");
    }
    assert!((60..140).contains(&hums), "{hums}");
    // A small climate value doesn't qualify for a dead plant.
    sim.state.tallies.insert(OAK, tally([0.5, 0.0, 0.0, 0.0, 9.5]));
    let clips = report(&mut sim, oak);
    assert!(!clips.iter().any(|c| [3002, 3006, 3013].map(|x| x + b).contains(c)), "{clips:?}");
}

#[test]
fn animals_report_by_food_types_and_the_unhappy_ones_by_cause() {
    let mut sim = sim();
    let owl = add(&mut sim, OWL, 1, (10, 10))[0];
    let b = owl.0 & 1;
    // Food types aren't set up in this table (no diets): content, f = 0, the name only.
    assert_eq!(report(&mut sim, owl), [28_146]);
    let content = |sim: &mut Sim, f: u32, water: f32| {
        let mut clips = vec![];
        let t = tally([0.0, water, 0.0, 0.0, 0.0]);
        animal_content(&mut world(sim), OWL, b, f, &t, &mut clips);
        clips
    };
    assert_eq!(content(&mut sim, 3, 0.0), []);
    assert_eq!(content(&mut sim, 4, 0.0), [2909 + b]);
    assert_eq!(content(&mut sim, 5, 0.0), [2911 + b]);
    let six = content(&mut sim, 6, 0.0);
    assert!(six[0] == 2900 + b && [2902 + b, 2904 + b].contains(&six[1]), "{six:?}");
    assert_eq!(content(&mut sim, 9, 1.0), [2900 + b], "the extra line needs no water tally");
    // Poor for the climate: no extra line.
    let mut clips = vec![];
    animal_content(&mut world(&mut sim), POOR_SHRUB, b, 7, &Tally::default(), &mut clips);
    assert_eq!(clips, [2900 + b]);
    // Unhappy: starving.
    set_health(&mut sim, owl, 2);
    sim.state.tallies.insert(OWL, tally([0.0, 0.0, 0.0, 0.0, 5.0]));
    let clips = report(&mut sim, owl);
    assert_eq!(clips[..2], [28_146, 3000 + b]);
    assert!([3004 + b, 3009 + b, 3011 + b, 3015].contains(&clips[2]));
}

#[test]
fn after_a_load_every_non_zero_cause_qualifies() {
    // *U* isn't saved (`animals.md` §13, R13): θ = 0 until the next final pass.
    let mut sim = sim();
    let shrub = add(&mut sim, POOR_SHRUB, 1, (10, 10))[0];
    set_health(&mut sim, shrub, 1);
    let b = shrub.0 & 1;
    // Disturbance 2 and starvation 2 are not above θ = 2 before the save.
    sim.state.tallies.insert(POOR_SHRUB, tally([0.0, 3.0, 2.0, 3.0, 2.0]));
    let clips = report(&mut sim, shrub);
    assert!(!clips.contains(&(3021 + b)), "{clips:?}");
    let mut loaded = Sim::load(sim.tables().clone(), &sim.save()).unwrap();
    assert_eq!(threshold(&loaded.tally(POOR_SHRUB)).to_bits(), 0);
    let clips = report(&mut loaded, shrub);
    assert_eq!(clips[..3], [28_056, 3000 + b, 3032 + b]);
    assert_eq!(clips[3], 3021 + b, "disturbance now qualifies");
    assert!([3016 + b, 3018, 3019 + b].contains(&clips[4]), "{clips:?}");
    assert!([3004 + b, 3009 + b, 3011 + b, 3015].contains(&clips[5]), "{clips:?}");
}

#[test]
fn theta_is_a_fifth_rounded_to_single_precision() {
    let t = Tally { total: 10.0, ..Tally::default() };
    assert_eq!(threshold(&t).to_bits(), 2.0f32.to_bits());
    let t = Tally { total: 0.3, ..Tally::default() };
    #[expect(clippy::cast_possible_truncation, reason = "the rounding under test")]
    let expected = (0.2f64 * f64::from(0.3f32)) as f32;
    assert_eq!(threshold(&t).to_bits(), expected.to_bits());
}

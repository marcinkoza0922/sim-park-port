//! The microphone (`rizzo.md` §10, `animals.md` §15, `visitors.md` §9, `interface.md`): a
//! visitor's remark, Kudzu's sound, or Rizzo's spoken report on a plant or animal as a list of
//! voice clips. The pick sound (20010) is the shell's.

use park_formats::object_table::SpecialKind;

use crate::cards;
use crate::command::{Event, Rating};
use crate::object::{ObjectId, ObjectType};
use crate::state::World;
use crate::tallies::{Cause, Tally};

use super::lines::coin;

/// Species names: 28000 + the report type.
pub const NAME_BASE: u32 = 28_000;
/// "Ouch! He is not a happy camper!"
const UNHAPPY: u32 = 3000;
/// Rizzo humming, before a dead plant's lines (single voice).
const HUMMING: u32 = 3023;
const DEAD: u32 = 3030;

/// What the microphone on `id` (a creature or a fixed object) says, if anything.
pub fn report(world: &mut World<'_>, id: ObjectId) -> Option<Event> {
    if let Some(creature) = world.state.view.creature(id) {
        if creature.is_visitor() {
            return crate::visitors::remark(world, id).map(Event::Remark);
        }
        let facts = crate::animal_report(world.tables, world.state, id)?;
        if !facts.available {
            return None;
        }
        let b = u32::from(facts.voice);
        let rt = facts.report_type;
        let mut clips = vec![NAME_BASE + u32::from(rt.0)];
        let tally = world.state.tallies.get(rt);
        if facts.content {
            animal_content(world, rt, b, facts.food_types, &tally, &mut clips);
        } else {
            unhappy(world, rt, b, &tally, &mut clips);
        }
        return Some(Event::MicReport(clips));
    }
    let object = world.state.view.object(id)?;
    let (t, dead) = (object.object_type, object.dead);
    let record = world.record(t)?;
    if record.special_kind() == SpecialKind::Kudzu {
        return Some(Event::MicKudzu);
    }
    if !record.category.is_plant() {
        return None;
    }
    let rt = world.tables.report_type(t);
    if !cards::available(world.tables, world.state, rt) {
        return None;
    }
    let b = id.0 & 1;
    let mut clips = vec![NAME_BASE + u32::from(rt.0)];
    let tally = world.state.tallies.get(rt);
    let health = world.state.individuals.get(&id).map_or(0, |i| u32::from(i.health));
    let max = u32::from(record.common.max_health);
    if dead {
        dead_plant(world, rt, b, &tally, &mut clips);
    } else if 10 * health >= 6 * max {
        clips.push(if coin(world) { 2913 } else { 2915 } + b);
    } else {
        unhappy(world, rt, b, &tally, &mut clips);
    }
    Some(Event::MicReport(clips))
}

/// θ = 0.2 · *U*, computed as a real number and rounded to single precision.
pub fn threshold(tally: &Tally) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "rounding to single precision is the rule")]
    let theta = (0.2f64 * f64::from(tally.total)) as f32;
    theta
}

/// A content animal (`animals.md` §15): by its number of food types *f*.
pub fn animal_content(
    world: &mut World<'_>,
    rt: ObjectType,
    b: u32,
    food_types: u32,
    tally: &Tally,
    clips: &mut Vec<u32>,
) {
    match food_types {
        0..=3 => {}
        4 => clips.push(2909 + b),
        5 => clips.push(2911 + b),
        _ => {
            clips.push(2900 + b);
            let good = world
                .record(rt)
                .is_some_and(|r| cards::rating(r, world.state.view.climate) == Rating::Good);
            if tally.running(Cause::Water).to_bits() == 0 && good {
                clips.push(if coin(world) { 2902 } else { 2904 } + b);
            }
        }
    }
}

/// The water line: too wet when the type's rainfall classes, as a number, are below the
/// park's rainfall class.
fn water(world: &mut World<'_>, rt: ObjectType, b: u32) -> u32 {
    let classes = world.record(rt).and_then(|r| r.body.natural()).map_or(0, |n| n.rainfall_classes);
    if classes < world.state.view.climate.rainfall().bit() {
        if coin(world) { 3034 + b } else { 3036 + b }
    } else {
        3032 + b
    }
}

/// One of 3002, 3006, 3013 (+ *b*).
fn climate(world: &mut World<'_>, b: u32) -> u32 {
    [3002, 3006, 3013].get(world.state.rng.index(3)).copied().unwrap_or(3002) + b
}

/// An unhappy plant or animal: 3000 + *b*, then each cause in order.
fn unhappy(world: &mut World<'_>, rt: ObjectType, b: u32, tally: &Tally, clips: &mut Vec<u32>) {
    let theta = threshold(tally);
    let over = |cause| tally.running(cause) > theta;
    clips.push(UNHAPPY + b);
    if over(Cause::Water) {
        clips.push(water(world, rt, b));
    }
    if over(Cause::Disturbance) {
        clips.push(3021 + b);
    }
    if tally.running(Cause::Climate) > 0.0 {
        clips.push(climate(world, b));
    }
    if over(Cause::Predation) {
        let lines = [3016 + b, 3018, 3019 + b];
        clips.push(lines.get(world.state.rng.index(3)).copied().unwrap_or(3018));
    }
    if over(Cause::Starvation) {
        let lines = [3004 + b, 3009 + b, 3011 + b, 3015];
        clips.push(lines.get(world.state.rng.index(4)).copied().unwrap_or(3015));
    }
}

/// A dead plant: perhaps humming, "He is dead.", then each cause above θ.
fn dead_plant(world: &mut World<'_>, rt: ObjectType, b: u32, tally: &Tally, clips: &mut Vec<u32>) {
    let theta = threshold(tally);
    let over = |cause| tally.running(cause) > theta;
    if world.state.rng.below(10) == 0 {
        clips.push(HUMMING);
    }
    clips.push(DEAD + b);
    if over(Cause::Water) {
        clips.push(water(world, rt, b));
    }
    if over(Cause::Disturbance) {
        clips.push(3021 + b);
    }
    if over(Cause::Climate) {
        clips.push(climate(world, b));
    }
    if over(Cause::Predation) {
        clips.push(3028 + b);
    }
    if over(Cause::Starvation) {
        clips.push(if coin(world) { 3024 } else { 3026 } + b);
    }
}

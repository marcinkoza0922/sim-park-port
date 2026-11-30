//! The mail step (`events.md` §3): each mail-capable source with a mail rating above zero
//! picks an email entry, in the sources' current order, and the pick is delivered at the top
//! of the mailbox. A promotion raises the ranger class on delivery.

use crate::command::Event;
use crate::evaluation::{Census, Evaluation, Source};
use crate::money::RangerClass;
use crate::object::ObjectType;
use crate::session::DisasterKind;
use crate::state::World;

use super::deliver;
use super::rate::coin;

/// Species the general mail's conditions count (`events.md` §3.3).
const GROUSE: ObjectType = ObjectType(140);
const MOUSE: ObjectType = ObjectType(116);
const BLUEBERRY: ObjectType = ObjectType(59);
const PORCUPINE: ObjectType = ObjectType(119);
const CHIPMUNK: ObjectType = ObjectType(108);
const JACKRABBIT: ObjectType = ObjectType(114);
const BEAVER: ObjectType = ObjectType(105);
const COUGAR: ObjectType = ObjectType(109);
const ROBIN: ObjectType = ObjectType(150);
const LOON: ObjectType = ObjectType(144);
const HERON: ObjectType = ObjectType(142);

/// Runs the mail step.
pub fn mail_step(world: &mut World<'_>, eval: &Evaluation) {
    let order = *eval.sources.order();
    for source in order {
        if eval.sources.mail_rating(source) <= 0 {
            continue;
        }
        let entry = match source {
            Source::Promotion => promotion(world),
            Source::BossReminders => boss(world, &eval.census, eval.totals.declining),
            Source::GeneralMail => general(world, &eval.census),
            Source::GazeboRequests => Some(gazebo(world)),
            _ => None,
        };
        if let Some(entry) = entry {
            deliver(world, entry);
        }
    }
}

/// The promotion's pick: the class's message, and the class goes up at once (`events.md`
/// §3.1). Nothing at Elk.
pub fn promotion(world: &mut World<'_>) -> Option<u16> {
    let (pair, next) = match world.state.view.ranger_class {
        RangerClass::Skink => ((26, 27), RangerClass::Duck),
        RangerClass::Duck => ((29, 29), RangerClass::Owl),
        RangerClass::Owl => ((30, 31), RangerClass::Wolf),
        RangerClass::Wolf => ((32, 33), RangerClass::Elk),
        RangerClass::Elk => return None,
    };
    let entry = if pair.0 == pair.1 || coin(world) { pair.0 } else { pair.1 };
    world.state.view.ranger_class = next;
    world.emit(Event::Promoted(next));
    Some(entry)
}

/// The boss reminders' pick (`events.md` §3.2).
pub fn boss(world: &mut World<'_>, census: &Census, declining: u32) -> Option<u16> {
    let rng = |world: &mut World<'_>, n: u32| u16::try_from(world.state.rng.below(n)).unwrap_or(0);
    if coin(world) {
        (declining > 3).then(|| 16 + rng(world, 4))
    } else {
        let (n, i) = (u64::from(census.species), u64::from(world.state.session.identified_count));
        // I / N < 0.33 as 100 I < 33 N.
        if n > 10 && i * 100 < n * 33 && coin(world) { Some(20 + rng(world, 4)) } else { None }
    }
}

/// The gazebo requests' pick: one of the nine rentals (`events.md` §3.4).
pub fn gazebo(world: &mut World<'_>) -> u16 {
    u16::try_from(world.state.rng.below(9)).unwrap_or(0)
}

/// The general mail's pick (`events.md` §3.3): a pending disaster note first (cleared),
/// otherwise a coin between groups A and B and one entry of the group, sent only if its
/// condition holds.
pub fn general(world: &mut World<'_>, census: &Census) -> Option<u16> {
    if let Some(note) = world.state.session.disaster_note.take() {
        let (base, n): (u16, u32) = match note {
            DisasterKind::Fire => {
                return [59, 61, 62].get(world.state.rng.index(3)).copied();
            }
            DisasterKind::Kudzu => (65, 2),
            DisasterKind::GarbageDump => (67, 2),
            DisasterKind::Aliens => return None,
        };
        return Some(base + u16::try_from(world.state.rng.below(n)).unwrap_or(0));
    }
    let (entry, ok) = if coin(world) {
        let entry = 36 + u16::try_from(world.state.rng.below(23)).unwrap_or(0);
        (entry, group_a(census, entry))
    } else {
        let entry = 69 + u16::try_from(world.state.rng.below(34)).unwrap_or(0);
        (entry, group_b(world, census, entry))
    };
    ok.then_some(entry)
}

/// Group A's conditions, entries 36–58.
pub fn group_a(c: &Census, entry: u16) -> bool {
    let (v, n) = (u64::from(c.visitors), u64::from(c.species));
    match entry {
        53 => v > 20,
        // (G + F) / N > 0.2: the backwards "Non-native plants" (`events.md` Edge cases).
        54 => n > 0 && 5 * (u64::from(c.good) + u64::from(c.fair)) > n,
        // p < 0.2 V and t < 0.2 V, as 5p < V.
        55 | 58 => 5 * u64::from(c.paths) < v,
        57 => 5 * u64::from(c.trash_cans) < v,
        _ => true,
    }
}

/// Group B's conditions, entries 69–102. Species counts are live counts of that one type
/// (a Loon on water is its water form and doesn't count).
pub fn group_b(world: &World<'_>, c: &Census, entry: u16) -> bool {
    let count = |t: ObjectType| u64::try_from(world.state.view.live_count(t)).unwrap_or(u64::MAX);
    let v = u64::from(c.visitors);
    let crowd = count(CHIPMUNK) + count(JACKRABBIT) > 20 && v > 10;
    match entry {
        69 => count(GROUSE) > 5,
        70 => count(MOUSE) > 30,
        73 => v > 0,
        74 => count(PORCUPINE) > 5,
        75 => c.gazebos > 0 || crowd,
        76 => crowd,
        // G / N > 0.75 as 4G > 3N.
        77 => c.species > 0 && 4 * u64::from(c.good) > 3 * u64::from(c.species),
        78 => c.birds > 0,
        79 => c.reptiles > 0,
        80 => count(BEAVER) > 0 && v > 0,
        81 => count(COUGAR) > 0 && v > 0,
        82 => c.trees > 0 && count(ROBIN) > 0,
        83 => count(LOON) > 0 && v > 0,
        85 => count(HERON) > 5,
        86 => c.birds > 5,
        100 => count(BLUEBERRY) > 10,
        // 71 "Blueberry picking" ignores its blueberry test; the rest have no condition.
        _ => true,
    }
}

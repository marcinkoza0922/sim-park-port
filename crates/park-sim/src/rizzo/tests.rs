//! Rizzo tests on a synthetic table: the core's test table plus species the nature facts,
//! the microphone and the census name (retail numbers), Kudzu and the Gazebo. In an Easy
//! Continental Warm park a cold limit of 0 rates good, 100 poor.

mod appearance;
mod lines;
mod mic;
mod rate;
mod schedule;

use crate::evaluation::{Census, Evaluation};
use crate::rng::Rng;
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tests::support::{BIRD, FLOWER, LAND, MAMMAL, Natural, REPTILE, TREE, builder, tile};
use crate::{Climate, Command, Difficulty, Event, ObjectId, ObjectType, Sim, Tables};

pub const SHRUB: u8 = 0x02;

pub const OAK: ObjectType = ObjectType(4);
pub const SAGUARO: ObjectType = ObjectType(71);
pub const POOR_SHRUB: ObjectType = ObjectType(56);
pub const MOUSE: ObjectType = ObjectType(116);
pub const OWL: ObjectType = ObjectType(146);
pub const GARTER_SNAKE: ObjectType = ObjectType(161);
pub const HORNED_TOAD: ObjectType = ObjectType(165);
pub const GAZEBO: ObjectType = ObjectType(178);
pub const KUDZU: ObjectType = ObjectType(195);

pub fn table() -> Tables {
    let mut b = builder();
    let n = |category| Natural::new(category, LAND, 20);
    for (ids, category) in [
        (&[4, 5][..], TREE),
        (&[55, 66, 71][..], SHRUB),
        (&[80, 81][..], FLOWER),
        (&[103, 110, 114, 116, 122, 125][..], MAMMAL),
        (&[146, 149][..], BIRD),
        (&[160, 161, 165][..], REPTILE),
    ] {
        for &id in ids {
            b.natural(id, &format!("Species {id}"), n(category), true);
        }
    }
    // Rainfall classes: only wet (4), so too dry in a moderate (2) park; poor for the climate.
    b.natural(56, "Poor shrub", Natural { cold: 100, rain: 4, ..n(SHRUB) }, true)
        .natural_kind(195, 4, "Kudzu (shrub)", n(SHRUB), false)
        // Too wet in a moderate park: dry only.
        .natural(57, "Dry shrub", Natural { rain: 1, ..n(SHRUB) }, true)
        .natural(107, "Cardless mammal", n(MAMMAL), false)
        .structure(178, 0, "Gazebo", LAND, 500, 2, 0, (0, 0), true);
    b.build()
}

/// An Easy Continental Warm park on an all-land map.
pub fn sim() -> Sim {
    let mut sim = Sim::new(table(), 7);
    sim.apply(Command::NewPark {
        name: "Rizzo".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::ContinentalWarm,
    });
    sim
}

pub fn world(sim: &mut Sim) -> World<'_> {
    World::new(&sim.tables, &mut sim.state)
}

/// Adds `count` individuals of `t` from (`x`, `y`) on, without the attraction rules.
pub fn add(sim: &mut Sim, t: ObjectType, count: u32, from: (i32, i32)) -> Vec<ObjectId> {
    let creature =
        sim.tables.record(t).is_some_and(|r| r.category.is_animal()) || t == ObjectType::VISITOR;
    let mut w = world(sim);
    let mut ids = vec![];
    let mut i = 0;
    while ids.len() < usize::try_from(count).unwrap() {
        let at = tile(from.0 + i % 100, from.1 + i / 100);
        i += 1;
        let id = if creature {
            w.spawn_creature(t, at, OnAdded::Skip)
        } else if w.state.view.object_at(at).is_none() {
            w.spawn_fixed(t, at, OnAdded::Skip)
        } else {
            None
        };
        ids.extend(id);
    }
    ids
}

/// An evaluation with this census, the sources in their initial order.
pub fn eval_with(census: Census) -> Evaluation {
    Evaluation { census, ..Evaluation::default() }
}

/// Sets the generator to the first seed from which `wanted` holds for the next draws.
pub fn rng_where(sim: &mut Sim, wanted: impl Fn(&mut Rng) -> bool) {
    for seed in 0..100_000 {
        let mut probe = Rng::new(seed);
        if wanted(&mut probe) {
            sim.state.rng = Rng::new(seed);
            return;
        }
    }
    panic!("no seed gives the wanted draws");
}

/// Ticks until an evaluation has run; the ticks' events.
pub fn until_evaluation(sim: &mut Sim) -> Vec<Event> {
    let before = sim.evaluation().count;
    let mut events = vec![];
    for _ in 0..2_000 {
        events.extend(sim.tick());
        if sim.evaluation().count != before {
            return events;
        }
    }
    panic!("no evaluation");
}

/// The peeks among `events`.
pub fn peeks(events: &[Event]) -> Vec<(u8, u32)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::RizzoPeek { video, call } => Some((video, call)),
            _ => None,
        })
        .collect()
}

pub fn appearance(events: &[Event]) -> Option<crate::Appearance> {
    events.iter().find_map(|e| match e {
        Event::RizzoAppearance(a) => Some(a.clone()),
        _ => None,
    })
}

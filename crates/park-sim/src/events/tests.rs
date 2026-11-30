//! Events tests on a synthetic table: the core's test table plus species of every category
//! (several retail numbers the mail conditions name), the climate-rated ones and the Gazebo,
//! Trash Can and Fire Hydrant. In an Easy Continental Warm park (lows 40, highs 130 in
//! °F + 50), a cold limit of 0 rates good, 70 fair and 100 poor.

mod census;
mod flow;
mod pick;
mod rate;
mod read;

use crate::evaluation::{Census, Evaluation, RunningTotals};
use crate::spawn::OnAdded;
use crate::state::World;
use crate::tests::support::{
    BIRD, FLOWER, LAND, MAMMAL, Natural, REPTILE, TREE, builder, park_with, tile,
};
use crate::{Command, Event, ObjectId, ObjectType, Sim, Tables, Tile};

pub const SHRUB: u8 = 0x02;

pub const OAK: ObjectType = ObjectType(4);
pub const ASPEN: ObjectType = ObjectType(6);
pub const MAPLE: ObjectType = ObjectType(39);
pub const PINE: ObjectType = ObjectType(48);
pub const BLUEBERRY: ObjectType = ObjectType(59);
pub const SEDGE: ObjectType = ObjectType(95);
pub const SHOOTING_STAR: ObjectType = ObjectType(96);
/// A flower rated fair, one rated poor.
pub const FAIR_FLOWER: ObjectType = ObjectType(83);
pub const POOR_FLOWER: ObjectType = ObjectType(84);
pub const BEAVER: ObjectType = ObjectType(105);
pub const CHIPMUNK: ObjectType = ObjectType(108);
pub const DEER: ObjectType = ObjectType(111);
pub const JACKRABBIT: ObjectType = ObjectType(114);
pub const MOOSE: ObjectType = ObjectType(115);
pub const MOUSE: ObjectType = ObjectType(116);
pub const PORCUPINE: ObjectType = ObjectType(119);
pub const GROUSE: ObjectType = ObjectType(140);
pub const HERON: ObjectType = ObjectType(142);
pub const LOON: ObjectType = ObjectType(144);
pub const ROBIN: ObjectType = ObjectType(150);
pub const TRASH_CAN: ObjectType = ObjectType(176);
pub const GAZEBO: ObjectType = ObjectType(178);
pub const HYDRANT: ObjectType = ObjectType(185);

/// Three good species of each category with a card (the elm stages count as trees too).
pub const TREES: [u16; 3] = [4, 5, 6];
pub const SHRUBS: [u16; 3] = [55, 56, 57];
pub const FLOWERS: [u16; 3] = [80, 81, 82];
pub const MAMMALS: [u16; 3] = [111, 127, 105];
pub const BIRDS: [u16; 3] = [134, 140, 142];
pub const REPTILES: [u16; 3] = [160, 161, 162];

pub fn table() -> Tables {
    let mut b = builder();
    let n = |category| Natural::new(category, LAND, 20);
    for (ids, category) in [
        (&[4, 5, 6, 39, 48][..], TREE),
        (&[55, 56, 57, 59][..], SHRUB),
        (&[80, 81, 82, 95, 96][..], FLOWER),
        (&[105, 108, 109, 114, 115, 116, 119][..], MAMMAL),
        (&[140, 142, 144, 150][..], BIRD),
        (&[160, 161, 162][..], REPTILE),
    ] {
        for &id in ids {
            b.natural(id, &format!("Species {id}"), n(category), true);
        }
    }
    b.natural(83, "Fair flower", Natural { cold: 70, ..n(FLOWER) }, true)
        .natural(84, "Poor flower", Natural { cold: 100, ..n(FLOWER) }, true)
        .structure(176, 0, "Trash Can", LAND, 50, 1, 0, (0, 0), true)
        .structure(178, 0, "Gazebo", LAND, 500, 2, 0, (0, 0), true)
        .structure(185, 0, "Fire Hydrant", LAND, 50, 1, 0, (0, 0), true);
    b.build()
}

/// An Easy Continental Warm park on an all-land map, with the events subsystem registered.
pub fn sim() -> Sim {
    park_with(table())
}

/// A world over `sim`.
pub fn world(sim: &mut Sim) -> World<'_> {
    World::new(&sim.tables, &mut sim.state)
}

/// Adds `count` individuals of `t` (fixed objects or creatures) on free tiles of row `y`
/// upward from `x`, without the attraction rules.
pub fn add(sim: &mut Sim, t: ObjectType, count: u32, from: (i32, i32)) -> Vec<ObjectId> {
    let creature =
        t == ObjectType::VISITOR || sim.tables.record(t).is_some_and(|r| r.category.is_animal());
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

/// One of each of `ids`, in a row from (`x`, `y`).
pub fn add_each(sim: &mut Sim, ids: &[u16], (x, y): (i32, i32)) {
    for (i, &id) in ids.iter().enumerate() {
        add(sim, ObjectType(id), 1, (x + 2 * i32::try_from(i).unwrap(), y));
    }
}

/// The park a Skink → Duck promotion needs: three good species of each category.
pub fn duck_ready(sim: &mut Sim) {
    for (k, ids) in [TREES, SHRUBS, FLOWERS, MAMMALS, BIRDS, REPTILES].iter().enumerate() {
        add_each(sim, ids, (10, 10 + 3 * i32::try_from(k).unwrap()));
    }
}

/// Computes the census now, adding to `totals`.
pub fn census_of(sim: &mut Sim, totals: &mut RunningTotals) -> Census {
    super::census::count(&world(sim), totals)
}

/// An evaluation with this census and the sources in their initial order.
pub fn eval_with(census: Census) -> Evaluation {
    Evaluation { census, ..Evaluation::default() }
}

/// Ticks until the next evaluation has run (at most `limit` ticks); the events of the ticks.
pub fn tick_until_evaluation(sim: &mut Sim, limit: u32) -> Vec<Event> {
    let before = sim.evaluation().count;
    let mut events = vec![];
    for _ in 0..limit {
        events.extend(sim.tick());
        if sim.evaluation().count != before {
            break;
        }
    }
    events
}

/// The entries of the messages that arrived in `events`, in arrival order.
pub fn arrivals(sim: &Sim, events: &[Event]) -> Vec<u16> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::MailArrived(id) => sim.mailbox().get(*id).map(|m| m.entry),
            _ => None,
        })
        .collect()
}

pub fn deliver(sim: &mut Sim, entry: u16) -> crate::MailId {
    sim.deliver_mail(entry).unwrap().0
}

pub fn mail(sim: &mut Sim, id: crate::MailId, action: crate::MailAction) -> Vec<Event> {
    sim.apply(Command::Mail { id, action })
}

/// A tile on the map.
pub fn at(x: i32, y: i32) -> Tile {
    tile(x, y)
}

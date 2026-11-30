//! Visitor rule tests on synthetic tables (`visitors.md`): movement and path following,
//! facility use, arrivals and rentals, litter, remarks and the counts.

mod arrive;
mod facility;
mod litter;
mod walk;

use crate::tests::support::{BENCH, SWINGSET, builder, park_with, tile};
use crate::{
    ColourSet, Creature, Dir, Motion, ObjectId, ObjectType, PROGRESS_CENTRE, Rng, Sim, Tables,
    Tile, World,
};

pub const GAZEBO: ObjectType = ObjectType(178);
pub const SLIDE: ObjectType = ObjectType(179);
pub const MERRY: ObjectType = ObjectType(181);
pub const TRASH_CAN: ObjectType = ObjectType(176);

/// The standard test table plus the visitor's and the facilities' animation definitions, as
/// shipped (lists of the same lengths), and the Gazebo, Slide, Tent and Trash Can records.
pub fn tables() -> Tables {
    let mut b = builder();
    b.structure(176, 0, "Trash Can", 1, 100, 0, 0, (0, 0), true)
        .structure(178, 0, "Gazebo", 1, 100, 2, 1, (0, 0), true)
        .structure(179, 0, "Slide", 1, 100, 2, 1, (1, -2), true)
        .structure(186, 0, "Tent", 1, 100, 3, 1, (3, -1), true)
        .anim(0, "Animal\nBaseID 30000\nSimple 1\nSpeed 3\nToward 1..8\nAway 9..16")
        .anim(177, "Building\nBaseID 38850\nToward 1..4\nAway 5..13\nLoop 5..14\nEntryTile 0,1")
        .anim(178, "Building\nBaseID 38900\nLLinger 60\nToward 1..4\nAway 1..4\nLoop 1..4")
        .anim(
            179,
            "Building\nBaseID 38950\nToward 1..12\nAway 13..24\nEntryTile 1,-2\nExitTile 1,1",
        )
        .anim(
            181,
            "Building\nBaseID 39050\nLLinger 5\nToward 1\nAway 12\nLoop 1..24\nEntryTile -1,-2",
        )
        .anim(
            186,
            "Building\nBaseID 39300\nLLinger 10\nToward 1..7\nAway 8..14\nLoop 0\nEntryTile 3,-1",
        )
        .anim(
            187,
            "Building\nBaseID 39350\nLLinger 40\nToward 1..4\nAway 1..5\nLoop 6\nEntryTile 1,0",
        );
    b.build()
}

/// An open park on an all-land map with [`tables`].
pub fn park() -> Sim {
    park_with(tables())
}

/// A park whose generator is seeded with `seed` (the park start drew from the default seed).
pub fn park_seeded(seed: u32) -> Sim {
    let mut sim = park();
    sim.state.rng = Rng::new(seed);
    sim
}

/// Runs `f` with the sim's world.
pub fn with_world<R>(sim: &mut Sim, f: impl FnOnce(&mut World<'_>) -> R) -> R {
    let mut world = World::new(&sim.tables, &mut sim.state);
    f(&mut world)
}

/// Puts a visitor walking `dir` at progress `v` on `t`, with colour set `colours`.
pub fn visitor_at(sim: &mut Sim, t: Tile, dir: Dir, v: u8, colours: u8) -> ObjectId {
    sim.view_mut().insert_creature(Creature {
        object_type: ObjectType::VISITOR,
        tile: t,
        progress: v,
        motion: Motion::Walking(dir),
        colours: Some(ColourSet(colours)),
    })
}

/// A visitor at the centre of `t`.
pub fn visitor(sim: &mut Sim, t: Tile, dir: Dir) -> ObjectId {
    visitor_at(sim, t, dir, PROGRESS_CENTRE, 9)
}

/// Places a fixed object without the placement rules (no money, nothing removed).
pub fn put(sim: &mut Sim, object_type: ObjectType, anchor: Tile) -> ObjectId {
    with_world(sim, |w| w.spawn_fixed(object_type, anchor, crate::OnAdded::Skip)).unwrap()
}

/// The visitors walking the park.
pub fn visitors(sim: &Sim) -> Vec<(ObjectId, Creature)> {
    sim.view().creatures().filter(|(_, c)| c.is_visitor()).map(|(id, c)| (id, c.clone())).collect()
}

#[test]
fn the_visitors_subsystem_is_registered_first() {
    let names: Vec<&str> = crate::weekly::registry().iter().map(|s| s.name()).collect();
    assert_eq!(names.first(), Some(&"visitors"));
}

#[test]
fn remarks_follow_the_voice_group_of_the_colour_set() {
    let mut sim = park();
    for (set, base, lines) in [(0u8, 1000, 36), (5, 1100, 16), (106, 1200, 13), (107, 1300, 9)] {
        let id = visitor_at(&mut sim, tile(3, 3), Dir::Se, PROGRESS_CENTRE, set);
        for _ in 0..200 {
            let clip = with_world(&mut sim, |w| super::remark(w, id)).unwrap();
            assert!((base..base + lines).contains(&clip), "set {set}: {clip}");
        }
    }
    let bench = put(&mut sim, BENCH, tile(9, 9));
    let rng = sim.state.rng;
    assert_eq!(with_world(&mut sim, |w| super::remark(w, bench)), None);
    assert_eq!(sim.state.rng, rng, "no draw for anything but a walking visitor");
}

#[test]
fn every_line_of_a_group_is_reachable() {
    let mut sim = park_seeded(3);
    let id = visitor_at(&mut sim, tile(3, 3), Dir::Se, PROGRESS_CENTRE, 7);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..2000 {
        seen.insert(with_world(&mut sim, |w| super::remark(w, id)).unwrap());
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), (1300..1309).collect::<Vec<_>>());
}

#[test]
fn ages_count_weeks_survive_a_save_and_drop_the_departed() {
    let mut sim = park();
    let a = visitor(&mut sim, tile(40, 40), Dir::Se);
    let b = visitor(&mut sim, tile(80, 80), Dir::Se);
    for _ in 0..3 {
        week(&mut sim);
    }
    let ages = |sim: &Sim| {
        let v = sim.subsystems.first().unwrap();
        let saved = {
            let mut w = crate::Writer::new();
            v.save(&mut w);
            w.into_bytes()
        };
        let mut fresh = super::Visitors::default();
        crate::Subsystem::load(&mut fresh, &mut crate::Reader::new(&saved)).unwrap();
        fresh
    };
    let v = ages(&sim);
    assert_eq!((v.age(a), v.age(b)), (3, 3));
    let loaded = sim.reload(&sim.save()).unwrap();
    assert_eq!(loaded.save(), sim.save(), "the ages round-trip");
    sim.view_mut().remove_creature(b);
    week(&mut sim);
    let v = ages(&sim);
    assert_eq!((v.age(a), v.age(b)), (4, 0));
    assert_eq!(v.ages.len(), 1, "pruned");
}

/// Runs one week of ticks.
pub fn week(sim: &mut Sim) -> Vec<crate::Event> {
    (0..crate::TICKS_PER_WEEK).flat_map(|_| sim.tick()).collect()
}

#[test]
fn count_is_the_visitors_walking_the_park() {
    let mut sim = park();
    visitor(&mut sim, tile(3, 3), Dir::Se);
    visitor(&mut sim, tile(5, 5), Dir::Se);
    let swing = put(&mut sim, SWINGSET, tile(20, 20));
    sim.view_mut().edit_object(swing, |s| {
        s.in_use =
            Some(crate::InUse { colours: ColourSet(4), phase: crate::UsePhase::Using, frame: 0 });
    });
    assert_eq!(super::count(sim.view()), 2, "the one on the swing isn't counted");
}

//! Save, load and the state hash.

use super::support::*;
use crate::{
    ColourSet, Command, Creature, Dir, InUse, LoadError, Motion, ObjectType, PROGRESS_CENTRE,
    SAVE_VERSION, Sim, TICKS_PER_WEEK, TurnState, UsePhase, fnv1a,
};

/// A park with a bit of everything in it.
fn busy_park() -> Sim {
    let mut sim = Sim::new(tables(), 99);
    sim.apply(Command::NewMap);
    sim.apply(Command::NewPark {
        name: "Saved Park".into(),
        difficulty: crate::Difficulty::Hard,
        climate: crate::Climate::Mountain,
    });
    let land: Vec<_> = crate::Tile::all()
        .filter(|&t| sim.view().level(t) == crate::Level::Land)
        .take(40)
        .collect();
    for (i, &t) in land.iter().enumerate() {
        let kind = [ELM, BLUEBELL, DEER, PATH, BENCH][i % 5];
        place(&mut sim, kind, t);
    }
    place(&mut sim, WATER, land[30]);
    sim.view_mut().free_units.insert(ELM, 7);
    sim.apply(Command::Cheat("MERRYMERRY".into()));
    // A bench in use, a walking and a turning visitor, and creatures whose tile lists aren't
    // in ID order.
    let bench = sim.view().objects().find(|(_, o)| o.object_type == BENCH).unwrap().0;
    sim.view_mut().insert_creature(Creature {
        object_type: ObjectType::VISITOR,
        tile: land[0],
        progress: 3,
        motion: Motion::Walking(Dir::Sw),
        colours: Some(ColourSet(107)),
    });
    sim.view_mut().insert_creature(Creature {
        object_type: ObjectType::VISITOR,
        tile: land[1],
        progress: PROGRESS_CENTRE,
        motion: Motion::Turning { state: TurnState::new(7).unwrap(), tick: 0 },
        colours: Some(ColourSet(0)),
    });
    sim.view_mut().edit_object(bench, |s| {
        s.in_use = Some(InUse { colours: ColourSet(12), phase: UsePhase::Using, frame: 3 });
    });
    let deer = sim.view().creatures().next().unwrap();
    let (id, mut moved) = (deer.0, deer.1.clone());
    moved.tile = land[0];
    sim.view_mut().update_creature(id, moved);
    for _ in 0..TICKS_PER_WEEK * 3 + 5 {
        sim.tick();
    }
    sim
}

#[test]
fn save_and_load_round_trip_the_whole_state() {
    let sim = busy_park();
    let bytes = sim.save();
    assert_eq!(&bytes[..4], b"SPRK");
    assert_eq!(bytes[4..8], SAVE_VERSION.to_le_bytes());
    let loaded = Sim::load(sim.tables().clone(), &bytes).unwrap();
    assert_eq!(loaded.save(), bytes);
    // A new session: the MERRYMERRY flag and the free units aren't saved.
    let mut expected = sim.clone();
    expected.state.merry = false;
    expected.view_mut().free_units.clear();
    assert_eq!(loaded.state_hash(), expected.state_hash());
    assert_eq!(loaded.state, expected.state, "every other field, indexes included");
    assert_ne!(sim.state_hash(), expected.state_hash(), "the hash sees the session state");
    assert_eq!(expected.state_hash(), fnv1a(&[bytes.as_slice(), &[0, 0, 0, 0, 0]].concat()));
    // The loaded park carries on identically.
    let (mut a, mut b) = (expected, loaded);
    for _ in 0..TICKS_PER_WEEK * 2 {
        assert_eq!(a.tick(), b.tick());
    }
    let elm = place(&mut a, ELM, crate::Tile::new(0, 0).unwrap());
    assert_eq!(elm, place(&mut b, ELM, crate::Tile::new(0, 0).unwrap()));
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn free_units_belong_to_the_session() {
    let mut sim = busy_park();
    let bytes = sim.save();
    assert_eq!(sim.view().free_units.get(&ELM), Some(&7));
    // Open within the session keeps them, and so do Park > New and New map.
    sim.open(&bytes).unwrap();
    assert_eq!(sim.view().free_units.get(&ELM), Some(&7), "Open");
    sim.apply(Command::NewMap);
    sim.apply(Command::NewPark {
        name: "Next".into(),
        difficulty: crate::Difficulty::Easy,
        climate: crate::Climate::Maritime,
    });
    assert_eq!(sim.view().free_units.get(&ELM), Some(&7), "Park > New");
    // A failed open changes nothing.
    let before = sim.state_hash();
    assert!(sim.open(b"NOPE").is_err());
    assert_eq!(sim.state_hash(), before);
    // A restart (a new session) has none.
    assert!(Sim::load(tables(), &bytes).unwrap().view().free_units.is_empty());
}

#[test]
fn the_hash_sees_small_changes() {
    let a = park();
    let mut b = park();
    assert_eq!(a.state_hash(), b.state_hash());
    b.tick();
    assert_ne!(a.state_hash(), b.state_hash(), "tick counter");
    let mut c = park();
    c.view_mut().layers = crate::Layers(0x7E);
    assert_ne!(a.state_hash(), c.state_hash());
}

#[test]
fn bad_saves_are_refused() {
    let sim = busy_park();
    let bytes = sim.save();
    let tables = || sim.tables().clone();
    assert_eq!(Sim::load(tables(), b"NOPE").unwrap_err(), LoadError::BadMagic);
    let mut future = bytes.clone();
    future[4] = 4;
    assert_eq!(Sim::load(tables(), &future).unwrap_err(), LoadError::Version(4));
    let mut old = bytes.clone();
    old[4] = 2;
    assert_eq!(Sim::load(tables(), &old).unwrap_err(), LoadError::Version(2), "no converter");
    for cut in [5, 20, 100, bytes.len() / 2, bytes.len() - 1] {
        assert!(Sim::load(tables(), &bytes[..cut]).is_err(), "cut at {cut}");
    }
    let mut long = bytes.clone();
    long.push(0);
    assert!(matches!(Sim::load(tables(), &long), Err(LoadError::Corrupt(_))));
    // Every single-byte corruption either loads or fails cleanly (no panic).
    for i in (0..bytes.len()).step_by(97) {
        let mut b = bytes.clone();
        b[i] ^= 0xA5;
        if let Ok(loaded) = Sim::load(tables(), &b) {
            loaded.state_hash();
        }
    }
}

#[test]
fn every_motion_and_use_phase_round_trips() {
    let mut sim = park();
    let mut ids = Vec::new();
    for (i, state) in TurnState::ALL.into_iter().enumerate() {
        let tick = u8::try_from(i % 3).unwrap();
        let motion = Motion::Turning { state, tick };
        ids.push(sim.view_mut().insert_creature(Creature {
            object_type: DEER,
            tile: tile(1, 1),
            progress: PROGRESS_CENTRE,
            motion,
            colours: None,
        }));
    }
    for (i, dir) in Dir::ALL.into_iter().enumerate() {
        ids.push(sim.view_mut().insert_creature(Creature {
            object_type: DEER,
            tile: tile(2, 1),
            progress: [0, 17, 24, 48][i],
            motion: Motion::Walking(dir),
            colours: None,
        }));
    }
    let mut objects = Vec::new();
    for (i, phase) in
        [UsePhase::Arriving, UsePhase::Using, UsePhase::Leaving].into_iter().enumerate()
    {
        let x = 10 + 3 * i32::try_from(i).unwrap();
        let id = placed_id(&place(&mut sim, SWINGSET, tile(x, 10)));
        let set = ColourSet(u8::try_from(50 * i).unwrap());
        let frame = u8::try_from(i * 4).unwrap();
        sim.view_mut().edit_object(id, |s| {
            s.in_use = Some(InUse { colours: set, phase, frame });
        });
        objects.push(id);
    }
    let loaded = Sim::load(sim.tables().clone(), &sim.save()).unwrap();
    for id in ids {
        assert_eq!(loaded.view().creature(id), sim.view().creature(id));
    }
    for id in objects {
        assert_eq!(loaded.view().object(id), sim.view().object(id));
    }
    assert_eq!(loaded.view().next_id(), sim.view().next_id());
}

#[test]
fn out_of_range_creature_state_is_refused() {
    let mut sim = park();
    sim.view_mut().insert_creature(Creature {
        object_type: ObjectType::VISITOR,
        tile: tile(1, 1),
        progress: 5,
        motion: Motion::Turning { state: TurnState::new(8).unwrap(), tick: 1 },
        colours: Some(ColourSet(ColourSet::COUNT - 1)),
    });
    let bytes = sim.save();
    // The creature is the last thing before the (empty) individual and subsystem counts:
    // ... progress u8, motion u8, state u8, tick u8, has colours u8, colour set u8, then two
    // u32 counts.
    let end = bytes.len() - 8;
    let (colour, state, kind, progress) = (end - 1, end - 4, end - 5, end - 6);
    assert_eq!(bytes[colour], 107);
    assert_eq!(bytes[state], 8);
    Sim::load(sim.tables().clone(), &bytes).unwrap();
    for (at, value) in [(colour, 108), (state, 9), (state, 0), (kind, 2), (progress, 49)] {
        let mut b = bytes.clone();
        b[at] = value;
        assert!(
            matches!(Sim::load(sim.tables().clone(), &b), Err(LoadError::Corrupt(_))),
            "byte {at} = {value}"
        );
    }
}

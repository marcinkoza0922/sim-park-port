//! Save, load and the state hash.

use super::support::*;
use crate::{
    Axis, ColourSet, Command, Creature, Facing, InUse, LoadError, Motion, ObjectType,
    PROGRESS_CENTRE, SAVE_VERSION, Sim, TICKS_PER_WEEK, fnv1a,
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
    // A visitor using the bench, and creatures whose tile lists aren't in ID order.
    let bench = sim.view().objects().find(|(_, o)| o.object_type == BENCH).unwrap().0;
    let visitor = sim.view_mut().insert_creature(Creature {
        object_type: ObjectType::VISITOR,
        tile: land[0],
        progress: 3,
        facing: Facing(6),
        motion: Motion::Walking { axis: Axis::Y, toward: true },
        colours: Some(ColourSet(12)),
    });
    sim.view_mut().edit_object(bench, |s| {
        s.in_use = Some(InUse { visitor, colours: ColourSet(12) });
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
    assert_eq!(loaded.state_hash(), sim.state_hash());
    assert_eq!(loaded.state, sim.state, "every field, indexes included");
    assert_eq!(sim.state_hash(), fnv1a(&bytes));
    // The loaded park carries on identically.
    let (mut a, mut b) = (sim, loaded);
    for _ in 0..TICKS_PER_WEEK * 2 {
        assert_eq!(a.tick(), b.tick());
    }
    let elm = place(&mut a, ELM, crate::Tile::new(0, 0).unwrap());
    assert_eq!(elm, place(&mut b, ELM, crate::Tile::new(0, 0).unwrap()));
    assert_eq!(a.state_hash(), b.state_hash());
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
    future[4] = 2;
    assert_eq!(Sim::load(tables(), &future).unwrap_err(), LoadError::Version(2));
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
fn progress_constant_is_saved_as_given() {
    let mut sim = park();
    let id = sim.view_mut().insert_creature(Creature {
        object_type: DEER,
        tile: tile(1, 1),
        progress: PROGRESS_CENTRE,
        facing: Facing(2),
        motion: Motion::Turning,
        colours: None,
    });
    let loaded = Sim::load(sim.tables().clone(), &sim.save()).unwrap();
    assert_eq!(loaded.view().creature(id), sim.view().creature(id));
    assert_eq!(loaded.view().next_id(), sim.view().next_id());
}

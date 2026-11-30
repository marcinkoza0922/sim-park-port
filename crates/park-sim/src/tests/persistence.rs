//! Save, load and the state hash.

use super::support::*;
use crate::{
    ColourSet, Command, Creature, Dir, InUse, LoadError, Motion, ObjectType, PROGRESS_CENTRE,
    SAVE_VERSION, Sim, TICKS_PER_WEEK, TurnState, UsePhase, fnv1a,
};

/// A park with a bit of everything in it.
fn busy_park() -> Sim {
    let mut sim = bare(tables(), 99);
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
    // Wave 3 state: identified species, graph slots, No Disasters, mail, tallies, a reserved
    // facility, the hint's species.
    sim.apply(Command::Identify(DEER));
    sim.apply(Command::Identify(ELM));
    sim.apply(Command::SetGraphSlots([Some(DEER), None, None, Some(ELM), None]));
    sim.apply(Command::SetNoDisasters(true));
    let date = sim.view().calendar;
    let read = sim.state.mailbox.deliver(30, date);
    sim.state.mailbox.deliver(0, date);
    sim.apply(Command::Mail { id: read, action: crate::MailAction::Yes });
    let bench2 = sim.view().objects().filter(|(_, o)| o.object_type == BENCH).nth(1).unwrap().0;
    sim.view_mut().edit_object(bench2, |s| {
        s.in_use = Some(InUse { colours: ColourSet(5), phase: UsePhase::Reserved, frame: 0 });
    });
    for _ in 0..3 {
        place(&mut sim, LILY, land[35]);
    }
    for _ in 0..TICKS_PER_WEEK * 3 + 5 {
        let mut w = crate::state::World::new(&sim.tables, &mut sim.state);
        w.record_loss(DEER, crate::Cause::Starvation, 2);
        w.record_loss(ObjectType(1), crate::Cause::Water, 1);
        sim.tick();
    }
    assert!(sim.histories().iter().count() > 3);
    assert_eq!(sim.tallies().count(), 2);
    sim
}

#[test]
fn save_and_load_round_trip_the_whole_state() {
    let sim = busy_park();
    let bytes = sim.save();
    assert_eq!(&bytes[..4], b"SPRK");
    assert_eq!(bytes[4..8], SAVE_VERSION.to_le_bytes());
    let loaded = sim.reload(&bytes).unwrap();
    assert_eq!(loaded.save(), bytes);
    // A new session: the session (MERRYMERRY, the clock…) and the free units aren't saved.
    let mut fresh = crate::Session::default();
    fresh.park_changed();
    fresh.identified_count = 2;
    assert_eq!(loaded.state.session, fresh);
    let mut expected = sim.clone();
    expected.state.session = fresh;
    expected.view_mut().free_units.clear();
    // The subsystems' session state is fresh too, and the tallies' totals are 0 (R13).
    expected.subsystems = expected.registry.build();
    expected.state.tallies.clear_totals();
    assert_eq!(loaded.state_hash(), expected.state_hash());
    assert_eq!(loaded.state, expected.state, "every other field, indexes included");
    assert_ne!(sim.state_hash(), expected.state_hash(), "the hash sees the session state");
    let session = crate::save::session(&expected.state, &expected.subsystems);
    assert_eq!(expected.state_hash(), fnv1a(&[bytes.as_slice(), &session].concat()));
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
    future[4] = 6;
    assert_eq!(Sim::load(tables(), &future).unwrap_err(), LoadError::Version(6));
    let mut old = bytes.clone();
    old[4] = 4;
    assert_eq!(Sim::load(tables(), &old).unwrap_err(), LoadError::Version(4), "no converter");
    for cut in [5, 20, 100, bytes.len() / 2, bytes.len() - 20, bytes.len() - 1] {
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
    // The creature is the last thing before the empty wave 3 sections: ... progress u8,
    // motion u8, state u8, tick u8, has colours u8, colour set u8, then the individual count,
    // the identified count, 5 graph slots u16, the mailbox's next id and count, the history
    // sample counter and count, the tally count and the subsystem count, then each registered
    // subsystem's section (name, length, bytes).
    let sections: usize = crate::weekly::registry()
        .iter()
        .map(|s| {
            let mut w = crate::Writer::new();
            s.save(&mut w);
            4 + s.name().len() + 4 + w.into_bytes().len()
        })
        .sum();
    let end = bytes.len() - (4 + 4 + 10 + 8 + 8 + 4 + 4) - sections;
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

#[test]
fn bad_wave3_sections_are_refused() {
    let base = busy_park();
    let refused = |sim: &Sim| {
        assert!(matches!(Sim::load(sim.tables().clone(), &sim.save()), Err(LoadError::Corrupt(_))));
    };
    // Duplicate message ids, too many messages, a NaN tally.
    let mut sim = base.clone();
    let m = sim.mailbox().messages()[0];
    sim.state.mailbox = crate::Mailbox::restore(vec![m, m], 100);
    refused(&sim);
    let mut sim = base.clone();
    sim.state.mailbox = crate::Mailbox::restore(
        (0..20).map(|i| crate::Message { id: crate::MailId(i), ..m }).collect(),
        100,
    );
    refused(&sim);
    let mut sim = base.clone();
    let mut tally = crate::Tally::default();
    tally.running[0] = f32::NAN;
    sim.state.tallies.insert(DEER, tally);
    refused(&sim);
    // The round trip keeps all of it.
    let loaded = Sim::load(base.tables().clone(), &base.save()).unwrap();
    assert_eq!(loaded.mailbox(), base.mailbox());
    assert_eq!(loaded.histories(), base.histories());
    assert_eq!(loaded.tallies().count(), 2);
    assert_eq!(loaded.graph_slots(), base.graph_slots());
    assert!(loaded.no_disasters());
    assert_eq!(loaded.terrain_hint_species(), Some(LILY));
    assert_eq!(loaded.identification_count(), 2, "a new session: I = the identified species");
}

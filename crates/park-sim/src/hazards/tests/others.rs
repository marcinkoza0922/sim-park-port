//! The Garbage Dump and its rats, kudzu's start, the alien invasion, and the cheat words.

use crate::hazards::{aliens, dump, kudzu};
use crate::session::DisasterKind;
use crate::tile::{Level, Tile};
use crate::{Command, Event, Phase, Removal};

use super::support::{
    ALIEN, BENCH, BLUEBELL, BLUEBERRY, CATTAIL, CHARRED, DEER, DUMP, ELM, FIRE, KUDZU, KUDZU_SHRUB,
    PACKED_EARTH, PATH, Park, RAT, SWINGSET, WATER, removed, rng_giving, sim, tile,
};

#[test]
fn a_garbage_dump_clears_its_square_and_releases_rats_nearby() {
    let mut park = Park::new();
    // Plants, a path, a deer everywhere around (10, 10): the dump clears what is in its way.
    for x in 0..30 {
        for y in 0..30 {
            if (x + y) % 3 == 0 {
                park.fixed(BLUEBELL, tile(x, y));
            } else if (x + y) % 3 == 1 {
                park.fixed(PATH, tile(x, y));
            }
        }
    }
    // Corner (10, 10): draws x0 = 10, y0 = 10.
    let deer = park.creature(DEER, tile(12, 12));
    park.rng(rng_giving(&[(124, 10), (124, 10)]));
    let (ok, events) = park.run(dump::start);
    assert!(ok);
    let id = park.state.view.object_at(tile(10, 10)).unwrap();
    let heap = park.state.view.object(id).unwrap().clone();
    assert_eq!((heap.object_type, heap.anchor, heap.footprint), (DUMP, tile(10, 14), 5));
    for t in dump::square(10, 10, 5) {
        assert_eq!(park.state.view.object_at(t), Some(id));
    }
    assert!(removed(&events, Removal::Disaster).contains(&deer));
    assert_eq!(park.state.individuals[&id].health, 200);
    let rats: Vec<Tile> =
        park.state.view.of_type(RAT).map(|r| park.state.view.creature(r).unwrap().tile).collect();
    assert!((20..=39).contains(&rats.len()), "{} rats", rats.len());
    for t in rats {
        assert!((5..=16).contains(&t.x()) && (9..=20).contains(&t.y()), "{t:?}");
        assert!(!(10..=14).contains(&t.x()) || !(10..=14).contains(&t.y()), "not on the heap");
    }
    assert_eq!(events.last(), Some(&Event::DisasterStarted(DisasterKind::GarbageDump)));
    assert_eq!(park.state.session.disaster_note, Some(DisasterKind::GarbageDump));
}

#[test]
fn no_room_no_dump() {
    let mut park = Park::new();
    park.island(0, 0, 3, 3);
    let (ok, events) = park.run(dump::start);
    assert!(!ok && events.is_empty());
    // Structures and fires block it; plants don't.
    let mut park = Park::new();
    park.island(0, 0, 4, 4);
    park.fixed(BENCH, tile(2, 2));
    assert!(!park.run(dump::start).0);
}

#[test]
fn rats_stop_quietly_when_there_is_no_room_for_them() {
    let mut park = Park::new();
    park.island(50, 50, 54, 54);
    let tiles = dump::square(50, 50, 5);
    let ((), events) = park.run(|w| dump::place(w, 50, 50, &tiles));
    assert_eq!(park.count(DUMP), 1);
    assert_eq!(park.count(RAT), 0);
    assert_eq!(events.last(), Some(&Event::DisasterStarted(DisasterKind::GarbageDump)));
}

#[test]
fn the_dump_regains_its_vigor_and_goes_with_the_water_tool() {
    let mut s = sim();
    s.apply(Command::StartDisaster(DisasterKind::GarbageDump));
    let id = s.view().of_type(DUMP).next().unwrap();
    let anchor = s.view().object(id).unwrap().anchor;
    let non_anchor = Tile::new(anchor.x() + 2, anchor.y() - 2).unwrap();
    assert_eq!(s.food_marks(anchor), crate::GARBAGE_BIT, "R14: anchor tile marked");
    assert_eq!(s.food_marks(non_anchor), 0, "R14: non-anchor dump tiles unmarked");
    s.state.individuals.get_mut(&id).unwrap().health = 50;
    let mut subsystems = std::mem::take(&mut s.subsystems);
    let mut world = crate::World::new(&s.tables, &mut s.state);
    for sub in &mut subsystems {
        sub.species(&mut world, Phase::A, DUMP);
    }
    assert_eq!(s.individual(id).unwrap().health, 200, "+200, capped at 200");
    s.subsystems = subsystems;
    s.apply(Command::Bulldoze { tile: anchor, target: None });
    assert_eq!(s.view().of_type(DUMP).count(), 1, "can't be bulldozed");
    s.apply(Command::Place { object_type: WATER, tile: non_anchor });
    assert_eq!(s.view().of_type(DUMP).count(), 0);
    assert!(!s.is_occupied(anchor));
}

#[test]
fn eating_garbage_or_dump_to_zero_removes_it_immediately() {
    let mut s = sim();
    s.apply(Command::StartDisaster(DisasterKind::GarbageDump));
    let dump_id = s.view().of_type(DUMP).next().unwrap();
    let dump_tiles: Vec<Tile> = s.view().object(dump_id).unwrap().tiles().collect();
    assert_eq!(dump_tiles.len(), 25);
    let anchor = s.view().object(dump_id).unwrap().anchor;
    let g_tile = Tile::new(1, 1).unwrap();
    let g_id = {
        let mut world = crate::World::new(&s.tables, &mut s.state);
        world.spawn_fixed(crate::ObjectType::GARBAGE, g_tile, crate::OnAdded::Skip).unwrap()
    };
    {
        let mut world = crate::World::new(&s.tables, &mut s.state);
        assert!(!crate::animals::change_health(&mut world, dump_id, -200, Removal::Eaten));
        assert!(!crate::animals::change_health(&mut world, g_id, -15, Removal::Eaten));
    }
    assert_eq!(s.view().of_type(DUMP).count(), 0);
    assert!(dump_tiles.iter().all(|&t| !s.is_occupied(t) && !s.is_developed(t)));
    assert_eq!(s.food_marks(anchor), 0);
    assert_eq!(s.view().of_type(crate::ObjectType::GARBAGE).count(), 0);
    assert!(!s.is_developed(g_tile));
}

#[test]
fn kudzu_starts_on_a_flower_or_a_shrub() {
    let mut park = Park::new();
    park.fixed(BLUEBELL, tile(5, 5));
    let (ok, events) = park.run(kudzu::start);
    assert!(ok);
    assert_eq!(park.type_at(tile(5, 5)), Some(KUDZU));
    assert_eq!(events.last(), Some(&Event::DisasterStarted(DisasterKind::Kudzu)));
    let kudzu = park.state.view.object_at(tile(5, 5)).unwrap();
    assert_eq!(park.state.individuals[&kudzu].age, 0);
    let mut park = Park::new();
    park.fixed(BLUEBERRY, tile(6, 6));
    park.fixed(ELM, tile(7, 7));
    park.fixed(CHARRED, tile(8, 8));
    assert!(park.run(kudzu::start).0);
    assert_eq!(park.type_at(tile(6, 6)), Some(KUDZU_SHRUB));
    assert_eq!(park.type_at(tile(7, 7)), Some(ELM), "trees never");
}

#[test]
fn kudzu_on_water_converts_nothing_but_still_starts() {
    let mut park = Park::new();
    park.set_level(tile(5, 5), Level::Shallow);
    park.fixed(CATTAIL, tile(5, 5));
    let (ok, events) = park.run(kudzu::start);
    assert!(ok && events.contains(&Event::DisasterStarted(DisasterKind::Kudzu)));
    assert_eq!(park.type_at(tile(5, 5)), Some(CATTAIL));
    assert_eq!(park.state.session.disaster_note, Some(DisasterKind::Kudzu));
    // No shrub, flower or grass at all: nothing.
    let mut park = Park::new();
    park.fixed(ELM, tile(1, 1));
    park.fixed(KUDZU, tile(2, 2));
    park.fixed(CHARRED, tile(3, 3));
    let (ok, events) = park.run(kudzu::start);
    assert!(!ok && events.is_empty());
}

#[test]
fn kudzu_spreads_through_the_plants_rules() {
    let mut s = super::support::sim_with(|| {
        vec![Box::new(crate::plants::Plants), Box::new(crate::hazards::Hazards::default())]
    });
    s.apply(Command::SetNoDisasters(true));
    for x in 20..30 {
        for y in 20..30 {
            super::support::put(&mut s, BLUEBELL, tile(x, y));
        }
    }
    s.apply(Command::StartDisaster(DisasterKind::Kudzu));
    assert_eq!(s.view().of_type(KUDZU).count(), 1);
    for _ in 0..40 * 30 {
        s.tick();
    }
    assert!(s.view().of_type(KUDZU).count() > 3, "{}", s.view().of_type(KUDZU).count());
}

#[test]
fn aliens_lay_their_picture_over_anything() {
    let mut park = Park::new();
    park.set_level(tile(3, 1), Level::Deep);
    park.fixed(SWINGSET, tile(2, 1)); // (2, 0), (3, 0), (2, 1), (3, 1)
    park.fixed(FIRE, tile(4, 0));
    let deer = park.creature(DEER, tile(4, 1));
    let (ok, events) = park.run(|w| aliens::start(w, 4));
    assert!(ok);
    assert_eq!(park.type_at(tile(4, 0)), Some(ALIEN));
    assert_eq!(park.type_at(tile(4, 1)), Some(ALIEN));
    assert!(removed(&events, Removal::Disaster).contains(&deer));
    assert_eq!(park.count(FIRE), 0, "a fire is covered");
    assert_eq!(events.last(), Some(&Event::DisasterStarted(DisasterKind::Aliens)));
    // A whole structure goes, and the tiles are laid on water too.
    let (ok, _) = park.run(|w| aliens::start(w, 2));
    assert!(!ok, "refused while Alien Tiles exist");
    let tiles: Vec<_> = park.state.view.of_type(ALIEN).collect();
    park.run(|w| {
        for id in tiles {
            w.remove_object(id, Removal::Bulldozer);
        }
    });
    let (ok, _) = park.run(|w| aliens::start(w, 3));
    assert!(ok);
    assert_eq!(park.count(SWINGSET), 0);
    assert_eq!(park.type_at(tile(3, 1)), Some(ALIEN), "on deep water");
    assert_eq!(park.type_at(tile(2, 0)), None, "the rest of the swingset is cleared");
}

#[test]
fn the_menu_picture_is_one_of_ten_and_hialiens_one_of_sixteen() {
    let mut park = Park::new();
    park.rng(rng_giving(&[(10, 7)]));
    let (ok, _) = park.run(|w| crate::hazards::start(w, DisasterKind::Aliens));
    assert!(ok);
    assert_eq!(park.type_at(tile(7, 0)), Some(ALIEN));
    assert_eq!(park.type_at(tile(7, 5)), None);
    // While tiles exist the menu still draws its picture, then refuses.
    let before = park.state.rng;
    assert!(!park.run(|w| crate::hazards::start(w, DisasterKind::Aliens)).0);
    assert_ne!(park.state.rng, before);
    let mut s = sim();
    s.apply(Command::Cheat("sdi".into()));
    let ev = s.apply(Command::Cheat("HIALIENS".into()));
    assert!(ev.contains(&Event::DisasterStarted(DisasterKind::Aliens)));
    let x = s.view().of_type(ALIEN).map(|id| s.view().object(id).unwrap().anchor.x()).max();
    assert!((10..=25).contains(&x.unwrap()));
    assert_eq!(s.view().of_type(ALIEN).count(), 3);
    let ev = s.apply(Command::Cheat("HIALIENS".into()));
    assert!(!ev.contains(&Event::DisasterStarted(DisasterKind::Aliens)), "nothing while laid");
    s.apply(Command::Cheat("SDI".into()));
    assert_eq!(s.view().of_type(ALIEN).count(), 0);
}

#[test]
fn catsndogs_rains_species_where_they_can_stand() {
    let mut s = sim();
    super::support::put(&mut s, BENCH, tile(64, 64));
    let before = s.view().objects().count();
    let ev = s.apply(Command::Cheat("CatsNDogs".into()));
    assert_eq!(ev.first(), Some(&Event::Cheat("CATSNDOGS".into())));
    let creatures: Vec<_> = s.view().creatures().map(|(_, c)| c.object_type).collect();
    assert!(creatures.contains(&DEER) && creatures.contains(&RAT));
    assert!(creatures.iter().all(|t| t.0 <= 171), "types 1–171 only");
    let plants = s.view().objects().count() - before;
    assert!(plants > 1000, "{plants} plants");
    assert_eq!(
        s.view().object(s.view().object_at(tile(64, 64)).unwrap()).unwrap().object_type,
        BENCH
    );
}

#[test]
fn paveme_turns_every_plant_into_packed_earth() {
    let mut park = Park::new();
    park.set_level(tile(3, 3), Level::Shallow);
    park.fixed(CATTAIL, tile(3, 3));
    let dead = park.fixed(BLUEBELL, tile(4, 4));
    park.state.view.edit_object(dead, |s| s.dead = true);
    park.fixed(KUDZU, tile(5, 5));
    park.fixed(ELM, tile(6, 6));
    park.fixed(BENCH, tile(7, 7));
    let deer = park.creature(DEER, tile(6, 6));
    park.run(|w| crate::hazards::cheats::cheat(w, "PAVEME"));
    for x in 3..=6 {
        assert_eq!(park.type_at(tile(x, x)), Some(PACKED_EARTH));
    }
    assert_eq!(park.type_at(tile(7, 7)), Some(BENCH));
    assert!(park.state.view.creature(deer).is_some());
    assert!(!park.run(|w| crate::hazards::cheats::cheat(w, "EMAIL")).0, "not ours");
}

#[test]
fn a_disaster_note_reaches_the_mail() {
    // Hazards and events together: a menu fire leaves its note, and the first evaluation's
    // general mail (always rated while a disaster is in progress) sends one of the fire
    // emails and clears the note.
    let mut s = super::support::sim_with(|| {
        vec![
            Box::new(crate::hazards::Hazards::default()),
            Box::new(crate::events::Events::default()),
        ]
    });
    super::support::put(&mut s, ELM, tile(40, 40));
    let ev = s.apply(Command::StartDisaster(DisasterKind::Fire));
    assert!(ev.contains(&Event::DisasterStarted(DisasterKind::Fire)));
    assert_eq!(s.disaster_note(), Some(DisasterKind::Fire));
    s.tick();
    assert_eq!(s.evaluation().count, 1);
    let entries: Vec<u16> = s.mailbox().messages().iter().map(|m| m.entry).collect();
    assert!(entries.iter().any(|e| [59, 61, 62].contains(e)), "{entries:?}");
    assert_eq!(s.disaster_note(), None);
}

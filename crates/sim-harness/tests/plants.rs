//! The plants scenario (`scripts/plants.sim`, task 3A) over the player's data: stable, equal
//! to the recorded hash, replayable, and plausible against `plants.md`. Plus growth timings on
//! the real table. Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at
//! the workspace root).

use std::collections::BTreeMap;
use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::{
    Climate, Command, Difficulty, ObjectId, ObjectType, Sim, TICKS_PER_WEEK, Tables, Tile,
};
use sim_harness::{DumpMode, Options, run_source};

const SCRIPT: &str = include_str!("../scripts/plants.sim");

/// The state hash at the end of the plants scenario. Update it (saying why in the commit) only
/// when a rule change is meant to change the scenario's outcome.
const PLANTS_HASH: u64 = 0x78d8_3c91_1dba_4a6f;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

#[expect(clippy::unwrap_used, reason = "test helper: tiles are on the map")]
fn tile(x: i32, y: i32) -> Tile {
    Tile::new(x, y).unwrap()
}

fn type_at(sim: &Sim, x: i32, y: i32) -> Option<(ObjectType, bool)> {
    let v = sim.view();
    v.object_at(tile(x, y)).and_then(|id| v.object(id)).map(|o| (o.object_type, o.dead))
}

/// Live and dead counts per type.
fn census(sim: &Sim) -> BTreeMap<u16, (usize, usize)> {
    let mut counts = BTreeMap::new();
    for (_, o) in sim.view().objects() {
        let e: &mut (usize, usize) = counts.entry(o.object_type.0).or_default();
        if o.dead {
            e.1 += 1;
        } else {
            e.0 += 1;
        }
    }
    counts
}

#[test]
fn plants_scenario_is_stable_plausible_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let options = Options { dump: DumpMode::Week, ..Options::default() };
    let first = run_source(SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!((first.hash, &first.output), (second.hash, &second.output));
    assert_eq!(first.hash, PLANTS_HASH, "plants hash changed: {:#018x}", first.hash);
    let sim = first.sim.as_ref().unwrap();
    assert_eq!(sim.view().calendar.step, 305);

    // The isolated trees are mature after six years (elm 240 weeks, aspen 192).
    assert_eq!(type_at(sim, 35, 35), Some((ObjectType(3), false)));
    assert_eq!(type_at(sim, 35, 45), Some((ObjectType(3), false)));
    assert_eq!(type_at(sim, 45, 35), Some((ObjectType(6), false)));
    // Of the elm pair one tile apart, crowding killed one once the other was mature.
    let pair = [type_at(sim, 40, 50), type_at(sim, 41, 50)];
    assert!(pair.contains(&Some((ObjectType(3), false))), "{pair:?}");
    assert!(pair.iter().any(|p| p.is_none_or(|(_, dead)| dead)), "{pair:?}");
    // Cottonwood (wet only): the one on dry land is gone, the moist lakeside one grew.
    assert_ne!(type_at(sim, 30, 40).map(|(t, _)| t), Some(ObjectType(18)));
    assert_eq!(type_at(sim, 60, 56), Some((ObjectType(17), false)));
    // The Ice Plant died in its first autumn and, after reviving and dying again, is gone.
    assert_ne!(type_at(sim, 32, 52).map(|(t, _)| t), Some(ObjectType(89)));
    // Seeding spread the flowers, the shrub, the cattail and the trees.
    let counts = census(sim);
    let live = |n: u16| counts.get(&n).map_or(0, |c| c.0);
    for (n, at_least) in [(77, 50), (59, 50), (81, 10), (79, 5), (1, 10)] {
        assert!(live(n) >= at_least, "type {n}: {:?}", counts.get(&n));
    }
    // Cattails stay on water.
    for (_, o) in sim.view().objects().filter(|(_, o)| o.object_type == ObjectType(79)) {
        assert!(sim.view().level(o.anchor).is_water());
    }
    // Some dead plants are standing.
    assert!(counts.values().any(|c| c.1 > 0));

    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, PLANTS_HASH);
}

/// The weeks a sapling of `card`'s line, planted alone, takes to reach each later stage.
#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn stage_weeks(tables: &Tables, card: ObjectType, seed: u32) -> Vec<(ObjectType, u32)> {
    let mut sim = Sim::new(tables.clone(), seed);
    sim.apply(Command::NewPark {
        name: "Growth".into(),
        difficulty: Difficulty::Easy,
        climate: Climate::ContinentalWarm,
    });
    sim.apply(Command::Place { object_type: card, tile: tile(64, 64) });
    let id = ObjectId(1);
    let mut stages = vec![];
    let mut current = sim.view().object(id).unwrap().object_type;
    for week in 1..=400 {
        for _ in 0..TICKS_PER_WEEK {
            sim.tick();
        }
        let now = sim.view().object(id).unwrap().object_type;
        if now != current {
            stages.push((now, week));
            current = now;
        }
        if now == card {
            break;
        }
    }
    stages
}

#[test]
fn trees_grow_on_the_tables_timings() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    // American Elm: pole from 96 weeks, mature from 240 (cumulative ages); each step then
    // has a 1-in-6 weekly chance, so a few weeks late is normal.
    for seed in 1..=5 {
        let stages = stage_weeks(&tables, ObjectType(3), seed);
        eprintln!("elm seed {seed}: {stages:?}");
        let [(pole, p), (mature, m)] = stages[..] else { panic!("{stages:?}") };
        assert_eq!((pole, mature), (ObjectType(2), ObjectType(3)));
        assert!((97..=140).contains(&p), "pole at {p}");
        assert!((241..=290).contains(&m), "mature at {m}");
    }
}

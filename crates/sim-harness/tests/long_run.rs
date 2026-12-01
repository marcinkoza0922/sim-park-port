//! Multi-decade (25+ game years) determinism, save/load invariance and invariant stress tests
//! (roadmap M8, task 4D).
//!
//! Includes a fast synthetic 25-year suite that always runs without game files, plus rich-park
//! real-data tests over `$SIMPARK_DIR` / `SIMPARK/` (skipped when game files are absent).

use std::collections::BTreeMap;
use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_formats::object_table::ObjectTable;
use park_sim::{
    Climate, Command, Difficulty, MAILBOX_LEN, MAP_SIZE, MONEY_CAP, ObjectType, PROGRESS_MAX,
    START_STEP, STEPS_PER_YEAR, Sim, TILE_COUNT, TICKS_PER_WEEK, Tables, Tile,
};
use sim_harness::{Options, run_source};

const LONG_RUN_SCRIPT: &str = include_str!("../scripts/long_run.sim");
const TICKS_PER_YEAR: usize = (STEPS_PER_YEAR * TICKS_PER_WEEK) as usize;
const CHARRED_GROUND: ObjectType = ObjectType(193);

#[expect(clippy::unwrap_used, reason = "test helper: an empty table always parses")]
fn synthetic_tables() -> Tables {
    let objects = ObjectTable::parse(std::iter::empty::<&[u8]>()).unwrap();
    Tables::new(objects, BTreeMap::default(), BTreeMap::default())
}

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn real_tables() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

/// Checks invariants that must hold at every point of any multi-decade simulation.
fn assert_invariants(sim: &Sim) {
    let view = sim.view();
    assert!(view.calendar.step >= START_STEP, "step regressed: {}", view.calendar.step);
    assert!(view.money <= MONEY_CAP, "money exceeded cap: {:?}", view.money);
    assert!(
        sim.mailbox().len() <= MAILBOX_LEN,
        "mailbox overflow: {} > {MAILBOX_LEN}",
        sim.mailbox().len()
    );

    // Cause tallies must stay finite and non-negative (never NaN or Inf).
    for (object_type, tally) in sim.tallies() {
        assert!(
            tally.total.is_finite() && tally.total >= 0.0,
            "bad tally total for {object_type:?}: {}",
            tally.total
        );
        for (i, &u) in tally.running.iter().enumerate() {
            assert!(
                u.is_finite() && u >= 0.0,
                "bad tally running[{i}] for {object_type:?}: {u}"
            );
        }
    }

    // Valid footprints, tile bounds, and no fire / charred ground on water.
    let mut object_count = 0usize;
    for (id, o) in view.objects() {
        object_count += 1;
        let fp = usize::from(o.footprint);
        assert!(fp >= 1, "zero footprint on {id:?}");
        let tiles: Vec<Tile> = o.tiles().collect();
        assert_eq!(
            tiles.len(),
            fp * fp,
            "footprint out of bounds for {id:?} anchor={:?} fp={fp}",
            o.anchor
        );
        for tile in tiles {
            assert_eq!(
                view.object_at(tile),
                Some(id),
                "tile {tile:?} missing back-reference to {id:?}"
            );
        }
        if ObjectType::FIRES.contains(&o.object_type) || o.object_type == CHARRED_GROUND {
            assert!(
                !view.level(o.anchor).is_water(),
                "{:?} on water at {:?}",
                o.object_type,
                o.anchor
            );
        }
    }

    // Valid creature positions/progress and no visitor on water.
    let mut creature_count = 0usize;
    for (id, c) in view.creatures() {
        creature_count += 1;
        assert!(
            (0..MAP_SIZE).contains(&c.tile.x()) && (0..MAP_SIZE).contains(&c.tile.y()),
            "creature {id:?} out of bounds at {:?}",
            c.tile
        );
        assert!(
            c.progress <= PROGRESS_MAX,
            "creature {id:?} progress {} > {PROGRESS_MAX}",
            c.progress
        );
        if c.is_visitor() {
            assert!(!view.level(c.tile).is_water(), "visitor {id:?} on water at {:?}", c.tile);
        }
    }

    // Populations remain finite and well-bounded relative to map area.
    let total = object_count + creature_count;
    assert!(total <= TILE_COUNT * 8, "runaway population: {total}");
}

fn tick_years(sim: &mut Sim, years: usize) {
    for _ in 0..years {
        for _ in 0..TICKS_PER_YEAR {
            sim.tick();
        }
        assert_invariants(sim);
    }
}

fn start_park(tables: Tables, seed: u32, difficulty: Difficulty, climate: Climate) -> Sim {
    let mut sim = Sim::new(tables, seed);
    sim.apply(Command::NewMap);
    sim.apply(Command::NewPark { name: "Long Run".to_owned(), difficulty, climate });
    sim
}

/// Finds up to `want` dry land tiles inside the central region of the current map.
fn dry_land_tiles(sim: &Sim, want: usize) -> Vec<Tile> {
    let view = sim.view();
    let mut out = Vec::with_capacity(want);
    for y in (24..104).step_by(3) {
        for x in (24..104).step_by(3) {
            if let Some(t) = Tile::new(x, y)
                && !view.level(t).is_water()
                && view.object_at(t).is_none()
            {
                out.push(t);
                if out.len() == want {
                    return out;
                }
            }
        }
    }
    out
}

/// Places a rich mix of plants, animals, paths and facilities on a freshly started real-data park.
fn populate_rich_park(sim: &mut Sim) {
    sim.apply(Command::Cheat("WARBUCKS".to_owned()));
    let names = [
        "American Elm",
        "Black Cherry",
        "Blueberry",
        "Lilac",
        "Daisy",
        "Bluebell",
        "Deer",
        "Cottontail",
        "Robin",
        "Blue Jay",
        "Garter Snake",
        "Dirt Path",
        "Bench",
        "Trash Can",
    ];
    let types: Vec<ObjectType> = names
        .iter()
        .filter_map(|name| {
            sim.tables()
                .objects
                .records()
                .iter()
                .find(|r| r.name.eq_ignore_ascii_case(name))
                .map(|r| ObjectType(r.id))
        })
        .collect();
    let spots = dry_land_tiles(sim, types.len());
    for (&object_type, &tile) in types.iter().zip(&spots) {
        sim.apply(Command::Place { object_type, tile });
    }
    assert_invariants(sim);
}

#[test]
fn synthetic_25_year_determinism_and_save_load() {
    let tables = synthetic_tables();
    let (seed, difficulty, climate) = (101, Difficulty::Easy, Climate::ContinentalWarm);

    // 1. Two fresh 25-year (1,200-week, 48,000-tick) runs produce the exact same state_hash.
    let mut a = start_park(tables.clone(), seed, difficulty, climate);
    let mut b = start_park(tables.clone(), seed, difficulty, climate);

    // Save at year 0 (fresh session) -> Sim::load -> tick 25 years matches uninterrupted.
    let y0_bytes = a.save();
    let mut from_y0 = Sim::load(tables.clone(), &y0_bytes).expect("year-0 load succeeds");
    assert_eq!(from_y0.save(), y0_bytes);

    tick_years(&mut a, 10);
    tick_years(&mut b, 10);
    tick_years(&mut from_y0, 10);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.state_hash(), from_y0.state_hash());

    // Save midway at year 10: test both Sim::load (fresh session) and Sim::open (in-session).
    let y10_bytes = a.save();
    let mut loaded_1 = Sim::load(tables.clone(), &y10_bytes).expect("year-10 load succeeds");
    assert_eq!(loaded_1.save(), y10_bytes, "immediate save/load roundtrip is byte-exact");
    let mut loaded_2 = Sim::load(tables, &loaded_1.save()).expect("second load succeeds");

    // In-session Sim::open with Rizzo off keeps park state identical to uninterrupted run.
    let mut uninterrupted_no_rizzo = a.clone();
    uninterrupted_no_rizzo.apply(Command::SetRizzo(false));
    let mut reopened_no_rizzo = uninterrupted_no_rizzo.clone();
    let nr_bytes = uninterrupted_no_rizzo.save();
    reopened_no_rizzo.open(&nr_bytes).expect("in-session open succeeds");

    // Tick 15 more years to year 25 (total 25 years = 1,200 weeks = 48,000 ticks).
    tick_years(&mut a, 15);
    tick_years(&mut b, 15);
    tick_years(&mut from_y0, 15);
    tick_years(&mut loaded_1, 15);
    tick_years(&mut loaded_2, 15);
    tick_years(&mut uninterrupted_no_rizzo, 15);
    tick_years(&mut reopened_no_rizzo, 15);

    assert_eq!(a.view().calendar.step, START_STEP + 25 * STEPS_PER_YEAR);
    assert_eq!(a.state_hash(), b.state_hash(), "25-year determinism");
    assert_eq!(a.state_hash(), from_y0.state_hash(), "year-0 save/load invariance");
    assert_eq!(loaded_1.state_hash(), loaded_2.state_hash(), "year-10 Sim::load determinism");
    assert_eq!(
        uninterrupted_no_rizzo.save(),
        reopened_no_rizzo.save(),
        "year-10 Sim::open park-state invariance"
    );
}

#[test]
fn synthetic_25_year_multi_climate_invariants() {
    let tables = synthetic_tables();
    for (seed, difficulty, climate) in
        [(202, Difficulty::Medium, Climate::Tropical), (303, Difficulty::Hard, Climate::Arid)]
    {
        let mut sim = start_park(tables.clone(), seed, difficulty, climate);
        tick_years(&mut sim, 25);
        assert_eq!(sim.view().calendar.step, START_STEP + 25 * STEPS_PER_YEAR);
        let bytes = sim.save();
        let reloaded = Sim::load(tables.clone(), &bytes).expect("year-25 save loads");
        assert_eq!(reloaded.save(), bytes);
    }
}

#[test]
fn real_data_25_year_rich_park_determinism_and_invariants() {
    let Some(tables) = real_tables() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let (first, second) = std::thread::scope(|s| {
        let t1 = tables.clone();
        let t2 = tables.clone();
        let h1 = s.spawn(move || run_source(LONG_RUN_SCRIPT, t1, &Options::default()).unwrap());
        let h2 = s.spawn(move || run_source(LONG_RUN_SCRIPT, t2, &Options::default()).unwrap());
        (h1.join().unwrap(), h2.join().unwrap())
    });

    assert_eq!(first.hash, second.hash, "25-year rich-park runs must be bit-identical");
    assert_eq!(first.ticks, second.ticks);
    assert!(first.ticks >= 48_000, "expected 48,000+ ticks, got {}", first.ticks);

    let sim = first.sim.as_ref().expect("outcome carries final sim");
    assert!(sim.view().calendar.step >= 1220);
    assert_invariants(sim);
    assert!(!sim.mailbox().is_empty(), "expected mail during a 25-year living park");
}

#[test]
fn real_data_25_year_save_load_invariance() {
    let Some(tables) = real_tables() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };

    // Build a rich park, run 10 years, save .spk, verify byte-exact immediate roundtrip, and
    // verify two fresh `Sim::load` runs from year 10 -> year 25 share the exact same state_hash.
    let mut base = start_park(tables.clone(), 77, Difficulty::Medium, Climate::Tropical);
    populate_rich_park(&mut base);
    tick_years(&mut base, 10);
    assert_eq!(base.view().calendar.step, START_STEP + 10 * STEPS_PER_YEAR);

    let y10_bytes = base.save();
    let mut loaded_a = Sim::load(tables.clone(), &y10_bytes).expect("year-10 .spk loads");
    assert_eq!(loaded_a.save(), y10_bytes, "immediate save/load roundtrip is byte-exact");
    let mut loaded_b = Sim::load(tables, &loaded_a.save()).expect("second load succeeds");

    let (loaded_a, loaded_b) = std::thread::scope(|s| {
        let h1 = s.spawn(move || {
            tick_years(&mut loaded_a, 15);
            loaded_a
        });
        let h2 = s.spawn(move || {
            tick_years(&mut loaded_b, 15);
            loaded_b
        });
        (h1.join().unwrap(), h2.join().unwrap())
    });

    assert_eq!(loaded_a.view().calendar.step, START_STEP + 25 * STEPS_PER_YEAR);
    assert_eq!(
        loaded_a.state_hash(),
        loaded_b.state_hash(),
        "year-10 Sim::load -> year-25 runs must share exact state_hash"
    );
}

#[test]
fn real_data_25_year_open_invariance() {
    let Some(tables) = real_tables() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };

    // Build a rich park, run 10 years, disable Rizzo (so in-session `Sim::open`'s idle-timer
    // reset does not shift Rizzo), save `.spk`, and verify `Sim::open` -> year 25 matches an
    // uninterrupted run to year 25 byte-for-byte.
    let mut uninterrupted = start_park(tables, 42, Difficulty::Hard, Climate::Arid);
    populate_rich_park(&mut uninterrupted);
    tick_years(&mut uninterrupted, 10);
    uninterrupted.apply(Command::SetRizzo(false));

    let mut reopened = uninterrupted.clone();
    let y10_bytes = uninterrupted.save();
    reopened.open(&y10_bytes).expect("in-session open succeeds");

    let (uninterrupted, reopened) = std::thread::scope(|s| {
        let h1 = s.spawn(move || {
            tick_years(&mut uninterrupted, 15);
            uninterrupted
        });
        let h2 = s.spawn(move || {
            tick_years(&mut reopened, 15);
            reopened
        });
        (h1.join().unwrap(), h2.join().unwrap())
    });

    assert_eq!(uninterrupted.view().calendar.step, START_STEP + 25 * STEPS_PER_YEAR);
    assert_eq!(
        uninterrupted.save(),
        reopened.save(),
        "year-10 Sim::open -> year-25 must match uninterrupted park state byte-for-byte"
    );
}

fn run_climate_stress(tables: Tables, seed: u32, difficulty: Difficulty, climate: Climate) {
    let mut sim = start_park(tables, seed, difficulty, climate);
    populate_rich_park(&mut sim);
    tick_years(&mut sim, 10);
    assert_eq!(sim.view().calendar.step, START_STEP + 10 * STEPS_PER_YEAR);
}

#[test]
fn real_data_stress_arid_hard() {
    let Some(tables) = real_tables() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    run_climate_stress(tables, 42, Difficulty::Hard, Climate::Arid);
}

#[test]
fn real_data_stress_tropical_medium() {
    let Some(tables) = real_tables() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    run_climate_stress(tables, 77, Difficulty::Medium, Climate::Tropical);
}

#[test]
fn real_data_stress_mountain_easy() {
    let Some(tables) = real_tables() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    run_climate_stress(tables, 99, Difficulty::Easy, Climate::Mountain);
}

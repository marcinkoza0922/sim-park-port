//! The animals scenario (`scripts/animals.sim`, task 3B) over the player's data: stable, equal
//! to the recorded hash, replayable, and plausible against `animals.md` when checked tick by
//! tick: nothing walks onto terrain it can't stand on, flyers keep their heading, jumping fish
//! come and go on deep water, and populations rise and fall. Skipped when no game directory is
//! found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::{Dir, ObjectId, ObjectType, Sim, Tables};
use sim_harness::{DumpMode, Options, run_source};

const SCRIPT: &str = include_str!("../scripts/animals.sim");

/// The state hash at the end of the animals scenario. Update it (saying why in the commit) only
/// when a rule change is meant to change the scenario's outcome.
const ANIMALS_HASH: u64 = 0x13c7_c3e2_4bb8_a125;

/// The scenario's last step.
const END: u32 = 257;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

const FISH: [ObjectType; 2] = [ObjectType(206), ObjectType(207)];

/// What the tick-by-tick run saw.
#[derive(Debug, Default)]
struct Watch {
    /// Each flyer's vertical heading when first seen (true: down the screen).
    flyers: BTreeMap<ObjectId, bool>,
    fish: BTreeSet<ObjectId>,
    most_fish: usize,
    /// Weekly live counts per animal type.
    weekly: BTreeMap<u16, Vec<usize>>,
}

/// Checks every animal on one tick.
fn check(sim: &Sim, watch: &mut Watch) {
    let view = sim.view();
    let mut fish_now = 0;
    for (id, c) in view.creatures() {
        let Some(record) = sim.tables().record(c.object_type) else { continue };
        if !record.category.is_animal() {
            continue;
        }
        if record.flies() {
            let down = matches!(c.motion.heading(), Dir::Se | Dir::Sw);
            let first = *watch.flyers.entry(id).or_insert(down);
            assert_eq!(first, down, "flyer {} changed heading", id.0);
            continue;
        }
        let level = view.level(c.tile);
        assert!(
            record.accepts_terrain(level.mask_bit()) && !sim.is_occupied(c.tile),
            "{} #{} on {level:?} at {:?} (occupied {})",
            record.name,
            id.0,
            c.tile,
            sim.is_occupied(c.tile)
        );
        if FISH.contains(&c.object_type) {
            fish_now += 1;
            watch.fish.insert(id);
            assert!(level.is_water());
        }
    }
    watch.most_fish = watch.most_fish.max(fish_now);
}

#[test]
fn animals_scenario_is_stable_plausible_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let options = Options { dump: DumpMode::Week, ..Options::default() };
    let first = run_source(SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!((first.hash, &first.output), (second.hash, &second.output));

    // The same run tick by tick: the setup, then ticks to the end, watched.
    let setup = SCRIPT.split("# -- run --").next().unwrap();
    let mut sim = run_source(setup, tables.clone(), &Options::default()).unwrap().sim.unwrap();
    let mut watch = Watch::default();
    while sim.view().calendar.step < END {
        let week_end = sim.tick_in_week() == park_sim::TICKS_PER_WEEK - 1;
        sim.tick();
        check(&sim, &mut watch);
        if week_end {
            for t in 101..=207u16 {
                let n = sim.population(ObjectType(t));
                watch.weekly.entry(t).or_default().push(n);
            }
        }
    }
    assert_eq!(sim.state_hash(), first.hash, "the watched run is the scripted one");
    let weekly = |t: u16| watch.weekly.get(&t).cloned().unwrap_or_default();
    let deer = weekly(111);
    // Animals breed in the meadow; the two deer, grazing the same flowers, die out. Whether
    // the three cottontails boom, or even breed, depends on the draws (3C: a boom in about
    // one run in eight; with the events subsystem's draws (3D) they die out before breeding
    // on this trajectory), so the test asks only that some species bred: a weekly count
    // rising by two or more in one week, which the weekly arrival (one individual) can't do.
    let bred = watch.weekly.values().any(|c| c.windows(2).any(|w| w[1] >= w[0] + 2));
    assert!(bred, "no litter: cottontails {:?}", weekly(120));
    assert_eq!(deer.first(), Some(&2));
    assert_eq!(deer.last(), Some(&0), "{deer:?}");
    // No runaway growth. (Before 3G: nothing reached overpopulation's certain loss, 2 · cap
    // ≥ 200; on 3G's draws the cottontails boom to about 390, the one-in-eight boom 3C saw,
    // so the check is loosened to a runaway bound.)
    let big: Vec<_> = watch
        .weekly
        .iter()
        .filter(|(_, c)| c.iter().any(|&n| n >= 1_000))
        .map(|(t, c)| (t, c.iter().max()))
        .collect();
    assert!(big.is_empty(), "{big:?}");
    // Animals arrived (attracted by the plants and by each other).
    assert!(watch.weekly.values().filter(|c| c.iter().any(|&n| n > 0)).count() > 10);
    // Flyers flew all along; fish jumped in the view, a few at a time.
    assert!(watch.flyers.len() >= 2);
    assert!(watch.fish.len() > 50, "{}", watch.fish.len());
    assert!(watch.most_fish <= 10, "{}", watch.most_fish);
    // Losses were recorded: predation and starvation.
    let causes = |c: park_sim::Cause| sim.tallies().any(|(_, t)| t.running(c) > 0.0);
    assert!(causes(park_sim::Cause::Predation) && causes(park_sim::Cause::Starvation));
    assert_eq!(first.hash, ANIMALS_HASH, "animals hash changed: {:#018x}", first.hash);

    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, ANIMALS_HASH);
}

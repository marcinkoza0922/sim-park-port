//! The hazards scenario (`scripts/hazards.sim`, task 3E) over the player's data: stable, equal
//! to the recorded hash, replayable, and plausible against `hazards.md`, each disaster watched
//! from the state just before it: the fire spreads through the grove without crossing water,
//! paths or the hydrant's full reach and burns out to Charred Ground; the dump is a 5 × 5 heap
//! with 20–39 rats off it; kudzu starts; the aliens lay one of the ten menu
//! pictures. The checks hold for any run the rules allow, not just this one. Skipped when no
//! game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::{
    Command, DisasterKind, Event, Level, ObjectType, Sim, TICKS_PER_WEEK, Tables, Tile,
};
use sim_harness::{DumpMode, Options, run_source};

const SCRIPT: &str = include_str!("../scripts/hazards.sim");

/// The state hash at the end of the hazards scenario. Update it (saying why in the commit) only
/// when a rule change is meant to change the scenario's outcome.
/// Updated for R14: Garbage Dump marks `GARBAGE_BIT` only on its anchor tile and vanishes at 0.
const HAZARDS_HASH: u64 = 0xb44a_51bd_2d63_af38;

/// The Fire Hydrant of the script.
const HYDRANT: (i32, i32) = (55, 42);
const RAT: ObjectType = ObjectType(122);

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

/// The script up to (not including) a `# -- NAME --` marker, run.
#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn before(marker: &str, tables: &Tables) -> Sim {
    let prefix = SCRIPT.split(&format!("# -- {marker} --")).next().unwrap();
    run_source(prefix, tables.clone(), &Options::default()).unwrap().sim.unwrap()
}

fn count(sim: &Sim, t: ObjectType) -> usize {
    sim.view().of_type(t).count()
}

fn fires(sim: &Sim) -> Vec<Tile> {
    ObjectType::FIRES
        .iter()
        .flat_map(|&t| sim.view().of_type(t))
        .filter_map(|id| sim.view().object(id).map(|o| o.anchor))
        .collect()
}

#[expect(clippy::unwrap_used, reason = "test: failing is the point")]
fn check_fire(tables: &Tables) {
    let mut sim = before("fire", tables);
    let events = sim.apply(Command::StartDisaster(DisasterKind::Fire));
    assert!(events.contains(&Event::DisasterStarted(DisasterKind::Fire)));
    assert_eq!(sim.disaster_note(), Some(DisasterKind::Fire));
    let mut most = 0;
    let mut ticks = 0;
    while sim.any_fire() {
        assert!(ticks < 60 * TICKS_PER_WEEK, "the fire burns out within the phase");
        sim.tick();
        ticks += 1;
        let now = fires(&sim);
        most = most.max(now.len());
        for t in now {
            let (dx, dy) = (t.x() - HYDRANT.0, t.y() - HYDRANT.1);
            assert!(dx * dx + dy * dy >= 144, "a fire within the hydrant's full reach: {t:?}");
            assert_eq!(sim.view().level(t), Level::Land);
            assert!(t.x() != 38 || !(39..=47).contains(&t.y()), "the path doesn't burn");
        }
    }
    assert!(most >= 1);
    assert!(count(&sim, ObjectType::CHARRED_GROUND) >= 1);
    // The path firebreak and the hydrant stand.
    assert_eq!(count(&sim, ObjectType(185)), 1);
    let path = sim.view().object_at(Tile::new(38, 43).unwrap()).unwrap();
    assert_eq!(sim.view().object(path).unwrap().object_type, ObjectType::PATH);
}

#[expect(clippy::unwrap_used, reason = "test: failing is the point")]
fn check_dump(tables: &Tables) {
    let mut sim = before("dump", tables);
    let events = sim.apply(Command::StartDisaster(DisasterKind::GarbageDump));
    assert!(events.contains(&Event::DisasterStarted(DisasterKind::GarbageDump)));
    let id = sim.view().of_type(ObjectType::GARBAGE_DUMP).next().unwrap();
    let heap = sim.view().object(id).unwrap().clone();
    assert_eq!(heap.footprint, 5);
    let rats: Vec<Tile> =
        sim.view().of_type(RAT).filter_map(|r| sim.view().creature(r).map(|c| c.tile)).collect();
    let spawned = events
        .iter()
        .filter(|e| matches!(e, Event::Spawned { object_type, .. } if *object_type == RAT))
        .count();
    assert!((20..=39).contains(&spawned), "{spawned} rats");
    let (x0, y0) = (heap.anchor.x(), heap.anchor.y() - 4);
    for t in rats.iter().rev().take(spawned) {
        assert!(sim.view().object_at(*t) != Some(id), "a rat on the heap at {t:?}");
        assert!((x0 - 5..=x0 + 6).contains(&t.x()) && (y0 - 1..=y0 + 10).contains(&t.y()));
    }
}

fn check_kudzu(tables: &Tables) {
    let mut sim = before("kudzu", tables);
    let events = sim.apply(Command::StartDisaster(DisasterKind::Kudzu));
    assert!(events.contains(&Event::DisasterStarted(DisasterKind::Kudzu)));
    assert_eq!(sim.disaster_note(), Some(DisasterKind::Kudzu));
}

fn check_aliens(tables: &Tables) {
    let mut sim = before("aliens", tables);
    let events = sim.apply(Command::StartDisaster(DisasterKind::Aliens));
    assert!(events.contains(&Event::DisasterStarted(DisasterKind::Aliens)));
    let mut laid: Vec<Tile> = sim
        .view()
        .of_type(ObjectType::ALIEN_TILE)
        .filter_map(|id| sim.view().object(id).map(|o| o.anchor))
        .collect();
    laid.sort_by_key(|t| t.index());
    let picture = tables.alien_pictures.iter().take(10).position(|p| p.tiles == laid);
    assert!(picture.is_some(), "{} tiles, not one of pictures 0–9", laid.len());
    assert!(laid.len() > 400);
    // Again: refused while tiles exist.
    let again = sim.apply(Command::StartDisaster(DisasterKind::Aliens));
    assert!(!again.contains(&Event::DisasterStarted(DisasterKind::Aliens)));
}

#[test]
fn hazards_scenario_is_stable_plausible_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    assert_eq!(tables.alien_pictures.len(), 26);
    assert!(tables.alien_pictures.iter().all(|p| !p.tiles.is_empty()));
    let options = Options { dump: DumpMode::Week, ..Options::default() };
    let first = run_source(SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!((first.hash, &first.output), (second.hash, &second.output));

    check_fire(&tables);
    check_dump(&tables);
    check_kudzu(&tables);
    check_aliens(&tables);

    assert_eq!(first.hash, HAZARDS_HASH, "hazards hash changed: {:#018x}", first.hash);
    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, HAZARDS_HASH);
}

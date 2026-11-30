//! The M4 scenario over the player's data: stable across runs, equal to the recorded hash,
//! and replayable from its command log. Skipped when no game directory is found
//! (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::Tables;
use sim_harness::{DumpMode, M4_SCRIPT, Options, run_source};

/// The state hash at the end of the M4 scenario. Update it (saying why in the commit) only
/// when a rule change is meant to change the scenario's outcome.
const M4_HASH: u64 = 0x9b55_22b7_de02_3f0d;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

#[test]
fn m4_scenario_is_stable_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let options = Options { dump: DumpMode::Week, ..Options::default() };
    let first = run_source(M4_SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(M4_SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!(first.hash, second.hash);
    assert_eq!(first.output, second.output);
    assert_eq!(first.hash, M4_HASH, "M4 hash changed: {:#018x}", first.hash);
    // Past the first year-end.
    let sim = first.sim.as_ref().unwrap();
    assert_eq!(sim.view().calendar.step, 50);
    assert!(first.output.contains("YearEnd"));
    // $15,000 less the purchases, the $5,000 tax, and $10 if the bench's visitor was walking
    // at the year-end (O3a's reference run: walking; on 3G's draws it sits on the bench).
    assert!(matches!(sim.view().money.0, 19_370 | 19_380), "{:?}", sim.view().money);
    // The recorded log replays to the same state.
    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, M4_HASH);
    assert_eq!(replay.log, first.log);
}

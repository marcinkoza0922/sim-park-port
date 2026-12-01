//! The mail scenario (`scripts/mail.sim`, task 3D) over the player's data: stable, equal to
//! the recorded hash, replayable, and plausible against `events.md`: the census promotes the
//! park at the first evaluation, the promotion pays when read, general mail arrives at
//! evaluations. Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the
//! workspace root).

use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::{RangerClass, Tables};
use sim_harness::{DumpMode, Options, run_source};

const SCRIPT: &str = include_str!("../scripts/mail.sim");

/// The state hash at the end of the mail scenario. Update it (saying why in the commit) only
/// when a rule change is meant to change the scenario's outcome.
/// Updated for R14: Garbage and Garbage Dump are removed immediately when eaten to health 0.
const MAIL_HASH: u64 = 0xd942_d261_de40_825d;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

#[test]
fn mail_scenario_is_stable_plausible_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let options = Options { dump: DumpMode::Week, ..Options::default() };
    let first = run_source(SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!((first.hash, &first.output), (second.hash, &second.output));
    assert_eq!(first.hash, MAIL_HASH, "mail hash changed: {:#018x}", first.hash);
    let sim = first.sim.as_ref().unwrap();
    assert_eq!(sim.view().calendar.step, 209);
    // Duck at the first evaluation (26 or 27, read: $2,500). Owl once the second batch of
    // species and the identifications are in (29), if five per category are alive at an
    // evaluation: young plants may die first, which depends on the draws (3E's disaster roll
    // moved them and the park stayed Duck), so Owl isn't required.
    let class = sim.view().ranger_class;
    assert!(class >= RangerClass::Duck, "{class:?}");
    let mail = sim.mailbox().messages();
    let oldest = mail.last().unwrap();
    assert!(matches!(oldest.entry, 26 | 27) && oldest.read, "{oldest:?}");
    assert_eq!(class == RangerClass::Owl, mail.iter().any(|m| m.entry == 29));
    // General mail and gazebo requests over the four years, never the dead reminders. (3H
    // loosened "at least 6": on R13's draws the run keeps 5; across map seeds where the
    // scenario's park is promoted the mailbox ends with 3 to 5.)
    assert!(mail.len() >= 3, "{mail:?}");
    assert!(mail.iter().all(|m| !(9..=15).contains(&m.entry)));
    assert!(first.output.contains("evaluation count 10"));

    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, MAIL_HASH);
}

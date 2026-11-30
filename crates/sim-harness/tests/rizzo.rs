//! The Rizzo scenario (`scripts/rizzo.sim`, task 3G) over the player's data: stable, equal to
//! the recorded hash, replayable, and plausible against `rizzo.md`: ignored tries of six
//! peeks, a clicked peek bringing an appearance, the terrain hint's line, the microphone,
//! RIZME, and silence on the PDA and with Rizzo Off. Skipped when no game directory is found
//! (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::Tables;
use sim_harness::{DumpMode, Options, run_source};

const SCRIPT: &str = include_str!("../scripts/rizzo.sim");

/// The state hash at the end of the Rizzo scenario. Update it (saying why in the commit) only
/// when a rule change is meant to change the scenario's outcome.
const RIZZO_HASH: u64 = 0x8f51_7c51_9e6d_cb00;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

/// The events output cut at each command: (command line, the lines after it).
fn segments(output: &str) -> Vec<(&str, Vec<&str>)> {
    let mut out: Vec<(&str, Vec<&str>)> = vec![];
    for line in output.lines() {
        if let Some(cmd) = line.strip_prefix("> ") {
            out.push((cmd, vec![]));
        } else if let Some(last) = out.last_mut() {
            last.1.push(line);
        }
    }
    out
}

/// The lines after the `n`-th (from 0) command equal to `cmd`.
fn after<'a>(segs: &'a [(&str, Vec<&'a str>)], cmd: &str, n: usize) -> &'a [&'a str] {
    let found = segs.iter().filter(|(c, _)| *c == cmd).nth(n);
    found.map_or(&[], |(_, lines)| lines.as_slice())
}

fn count(lines: &[&str], what: &str) -> usize {
    lines.iter().filter(|l| l.contains(what)).count()
}

#[test]
fn rizzo_scenario_is_stable_plausible_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let options = Options { dump: DumpMode::Events, ..Options::default() };
    let first = run_source(SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!((first.hash, &first.output), (second.hash, &second.output));
    assert_eq!(first.hash, RIZZO_HASH, "rizzo hash changed: {:#018x}", first.hash);
    let segs = segments(&first.output);
    // The first try's six ignored peeks, then the second try's first peek (clicked).
    let before = after(&segs, "place 150 32 42", 0);
    assert_eq!(count(before, "RizzoPeek"), 7, "{before:?}");
    let first_appearance = after(&segs, "peek-ended clicked", 0);
    let line = first_appearance.iter().find(|l| l.contains("RizzoAppearance")).unwrap();
    assert!(line.contains("lines: [7005") || line.contains(", 7005"), "{line}");
    // The terrain hint: an evaluation and a peek at once, then the water plant's line first.
    assert_eq!(count(after(&segs, "place 91 40 40", 2), "RizzoPeek"), 1);
    let hint = after(&segs, "peek-ended clicked", 1);
    assert!(hint.iter().any(|l| l.contains("lines: [2100")), "{hint:?}");
    // The microphone: the elm's name, the deer's.
    assert!(after(&segs, "mic 30 30 1", 0).iter().any(|l| l.contains("MicReport([28003")));
    let deer = segs.iter().find(|(c, _)| c.starts_with("mic 36 39")).unwrap();
    assert!(deer.1.iter().any(|l| l.contains("MicReport([28111")), "{deer:?}");
    // RIZME: at once, from the bottom.
    assert!(after(&segs, "cheat RIZME", 0).iter().any(|l| l.contains("side: Bottom")));
    // No peeks on the PDA (that try fails) or with Rizzo Off; then a whole ignored try.
    assert_eq!(count(after(&segs, "screen pda", 0), "RizzoPeek"), 0);
    assert_eq!(count(after(&segs, "rizzo off", 0), "RizzoPeek"), 0);
    assert_eq!(count(after(&segs, "rizzo on", 0), "RizzoPeek"), 6);
    assert!(first.output.contains("try Idle k 3"), "the failed try on the PDA raised k");

    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, RIZZO_HASH);
}

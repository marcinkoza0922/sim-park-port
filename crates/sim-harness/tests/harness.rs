//! The harness on an empty object table: clock, terrain, cheats, dumps, record and replay.

use std::collections::BTreeMap;

use park_formats::object_table::ObjectTable;
use park_sim::Tables;
use sim_harness::{DumpMode, Options, run_source};

#[expect(clippy::unwrap_used, reason = "test helper: an empty table always parses")]
fn tables() -> Tables {
    let objects = ObjectTable::parse(std::iter::empty::<&[u8]>()).unwrap();
    Tables::new(objects, BTreeMap::default(), BTreeMap::default())
}

const SCRIPT: &str = r#"
seed 42
newmap
newpark "Harness" hard arid
tick 3
cheat WARBUCKS
expect money 100000
pause on
week 2          # paused: nothing moves
expect step 17
pause off
until 20
bulldoze 0 127
layers 0x3f
dump
"#;

#[test]
fn records_and_replays_exactly() {
    let options = Options { dump: DumpMode::Tick, ..Options::default() };
    let run = run_source(SCRIPT, tables(), &options).unwrap();
    assert!(run.log.starts_with("# sim-harness command log\nseed 42\nnewmap\n"), "{}", run.log);
    assert!(run.log.contains("tick 3\ncheat WARBUCKS\n"), "{}", run.log);
    assert!(run.log.trim_end().ends_with(&format!("expect-hash {:#018x}", run.hash)));
    let replay = run_source(&run.log, tables(), &Options::default()).unwrap();
    assert_eq!(replay.hash, run.hash);
    assert_eq!(replay.ticks, run.ticks);
    // Per-tick output: one summary line per tick, plus the dump.
    let summaries = run.output.lines().filter(|l| l.starts_with("tick ")).count();
    assert_eq!(u64::try_from(summaries).unwrap(), run.ticks);
    assert!(run.output.contains("layers 0x3f"));
    assert!(run.output.contains("date step 20 Jun '00"));
}

#[test]
fn species_dump_writes_one_population_line_per_week() {
    let options = Options { dump: DumpMode::Species, ..Options::default() };
    let run = run_source(SCRIPT, tables(), &options).unwrap();
    let lines: Vec<&str> = run.output.lines().filter(|l| l.starts_with("step ")).collect();
    // Steps 18, 19 and 20 (the `dump` statement's block adds no `step ` lines); no commands
    // or events.
    assert_eq!(lines.len(), 3, "{}", run.output);
    assert!(lines[0].starts_with("step 18 May '00"), "{}", lines[0]);
    assert!(lines[2].ends_with("| visitors 0 | in-use 0"), "{}", lines[2]);
    assert!(!run.output.contains("> "), "{}", run.output);
}

#[test]
fn checks_fail_with_the_line_number() {
    let err = run_source("newpark x easy arid\nexpect money 1\n", tables(), &Options::default())
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("line 2:"), "{err}");
    let err = run_source("newmap\nexpect-hash 0x1\n", tables(), &Options::default())
        .unwrap_err()
        .to_string();
    assert!(err.contains("state hash"), "{err}");
    let err = run_source("newmap\nseed 3\n", tables(), &Options::default()).unwrap_err();
    assert!(err.to_string().contains("seed must come before"), "{err}");
    let err = run_source("newmap\nuntil 30\n", tables(), &Options::default()).unwrap_err();
    assert!(err.to_string().contains("isn't running"), "{err}");
    let err =
        run_source("newpark x easy arid\nplace \"Nope\" 1 1\n", tables(), &Options::default())
            .unwrap_err();
    assert!(err.to_string().contains("no type"), "{err}");
}

#[test]
fn seed_override_changes_the_map() {
    let a = run_source(SCRIPT, tables(), &Options::default()).unwrap();
    let b = run_source(SCRIPT, tables(), &Options { seed: Some(7), ..Options::default() }).unwrap();
    assert_ne!(a.hash, b.hash);
    assert!(b.log.contains("seed 7\n"));
}

const WAVE3: &str = r#"
seed 5
newmap
newpark "W3" easy arid
tick 2
expect evaluations 1
pause on
elapse 180000   # three minutes paused
pause off
tick 1
expect evaluations 2
touch
screen pda
screen park
view 40 50 640 480
no-disasters on
rizzo off
rizzo on
disaster fire
peek-ended clicked
rizzo-done
mail 1 back
climate tropical
# 0 since 3G (Rizzo's ratings draw too); `mail 1 back` is then a no-op, still logged.
expect mail 0
expect identified 0
dump
"#;

#[test]
fn wave3_statements_record_replay_and_dump() {
    let run = run_source(WAVE3, tables(), &Options::default()).unwrap();
    for line in ["elapse 180000", "view 40 50 640 480", "disaster fire", "mail 1 back"] {
        assert!(run.log.contains(&format!("{line}\n")), "{line}: {}", run.log);
    }
    let replay = run_source(&run.log, tables(), &Options::default()).unwrap();
    assert_eq!(replay.hash, run.hash);
    for part in [
        "session ms 180375 identified-count 0 rizzo true screen ParkView view (40, 50) 640x480",
        "evaluation count 2 next 300375",
        "no-disasters true",
        "history samples 0",
        "tallies 0",
    ] {
        assert!(run.output.contains(part), "{part}: {}", run.output);
    }
}

#[test]
fn open_loads_synthetic_prk_and_spk_and_ticks_forward() {
    use park_formats::prk::build::Builder;

    let tmp = std::env::temp_dir();
    let pid = std::process::id();
    let prk_path = tmp.join(format!("sim-harness-test-{pid}.prk"));
    let spk_path = tmp.join(format!("sim-harness-test-{pid}.spk"));

    let b = Builder {
        climate: 4, // Continental Cool
        vegetation: 1,
        name: b"Ranger Harness".to_vec(),
        money: 12_345,
        step: 20,
        temperature: 96,
        difficulty: 0,
        visitors: vec![park_formats::prk::Individual {
            colour_set: 25,
            age: 3,
            health: 85,
            ..park_formats::prk::Individual::new(0, 40, 40)
        }],
        emails: vec![(16_093, b"May. '00".to_vec())],
        ..Builder::default()
    };
    std::fs::write(&prk_path, b.build()).unwrap();

    let script = format!(
        "open \"{}\"\nexpect money 12345\nexpect step 20\nexpect creatures 1\nexpect mail 1\n\
         week 2\nexpect step 22\ndump\n",
        prk_path.display()
    );
    let run = run_source(&script, tables(), &Options::default()).unwrap();
    assert!(run.output.contains("Ranger Harness"), "{}", run.output);
    assert!(run.output.contains("date step 22"), "{}", run.output);
    let replay = run_source(&run.log, tables(), &Options::default()).unwrap();
    assert_eq!(replay.hash, run.hash);
    assert_eq!(replay.ticks, run.ticks);

    // Save the resulting park as .spk and verify `open` auto-detects .spk too.
    let spk_bytes = run.sim.unwrap().save();
    std::fs::write(&spk_path, spk_bytes).unwrap();
    let spk_script =
        format!("open \"{}\"\nexpect step 22\nweek 1\nexpect step 23\n", spk_path.display());
    let spk_run = run_source(&spk_script, tables(), &Options::default()).unwrap();
    assert_eq!(spk_run.ticks, 40);

    drop(std::fs::remove_file(&prk_path));
    drop(std::fs::remove_file(&spk_path));
}

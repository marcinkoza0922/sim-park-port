//! Wave 3's combined scenario (`scripts/wave3.sim`, task 3H; `parallel-work.md`, "Wave 3 is
//! done when") over the player's data: every subsystem in one park for five years. Stable,
//! equal to the recorded hash, replayable, and plausible: each run, the pinned one and
//! variants whose draws are shifted by microphone reports at `# -- variants --`, is checked
//! for what any run satisfies (the promotion, the read-pay, Rizzo's ignored peeks, the menu
//! fire, the year-ends, nobody on water), and the variants together for what most runs show
//! (visits to the facilities, seeding, breeding, mail). Skipped when no game directory is
//! found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::{ObjectType, RangerClass, Sim, Tables};
use sim_harness::{DumpMode, Options, Outcome, run_source};

const SCRIPT: &str = include_str!("../scripts/wave3.sim");

/// The state hash at the end of the scenario. Update it (saying why in the commit and in
/// `docs/design/sim.md`) only when a rule change is meant to change the scenario's outcome.
/// Updated for R14: Garbage and Garbage Dump are removed immediately when eaten to health 0.
const WAVE3_HASH: u64 = 0x8bcf_7c6c_e1f4_b676;

/// The last calendar step.
const END: u32 = 250;
/// Draw-shifted variants: the scenario with 0, 1, … microphone reports on an elm (each one
/// coin) at `# -- variants --`.
const VARIANTS: usize = 8;
const ELM_HANDLE: u32 = 19;
const BLUEBELL: u16 = 77;
const DAISY: u16 = 81;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

/// The scenario with `shift` microphone reports at the variants marker.
fn variant(shift: usize) -> String {
    let mics = format!("mic 40 30 {ELM_HANDLE}\n").repeat(shift);
    SCRIPT.replacen("# -- variants --\n", &mics, 1)
}

/// One line of an events dump: the tick it came in (0 before the first), and the text.
struct Line<'a> {
    tick: u64,
    text: &'a str,
}

/// The events output split into lines with their ticks. Commands are `> …`, events are
/// indented, and `tick N` heads the events of a tick.
fn lines(output: &str) -> Vec<Line<'_>> {
    let mut tick = 0;
    let mut out = vec![];
    for text in output.lines() {
        if let Some(n) = text.strip_prefix("tick ").and_then(|n| n.parse().ok()) {
            tick = n;
        }
        out.push(Line { tick, text });
    }
    out
}

/// The events a command made: the indented lines right after `> command`.
fn after<'a>(lines: &'a [Line<'a>], command: &str) -> Vec<&'a str> {
    let start = lines.iter().position(|l| l.text == format!("> {command}"));
    let Some(start) = start else { return vec![] };
    lines.iter().skip(start + 1).take_while(|l| l.text.starts_with("  ")).map(|l| l.text).collect()
}

/// What most runs show, measured on one.
#[derive(Debug, Clone, Copy)]
struct Measure {
    /// Visitors that went into a facility.
    visits: usize,
    /// Seeds of the placed flowers.
    seeds: usize,
    /// Messages that arrived.
    mail: usize,
    /// Park revenue over the five year-ends.
    revenue: i64,
    /// A natural type's weekly count rose by two or more (breeding: arrivals come one a week).
    bred: bool,
}

/// Checks what any run satisfies; returns what is measured over several.
#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn check(outcome: &Outcome) -> Measure {
    let sim: &Sim = outcome.sim.as_ref().unwrap();
    let lines = lines(&outcome.output);
    let events = || lines.iter().filter(|l| l.text.starts_with("  "));
    assert_eq!(sim.view().calendar.step, END);

    // The first evaluation's census promotes the park to Duck; reading it pays $2,500.
    let first: Vec<&str> = events().filter(|l| l.tick == 1).map(|l| l.text).collect();
    assert!(first.contains(&"  Promoted(Duck)"), "{first:?}");
    assert!(sim.view().ranger_class >= RangerClass::Duck);
    let read = after(&lines, "mail 1 back");
    assert!(read.iter().any(|e| e.starts_with("  MoneyChanged")), "{read:?}");

    // Rizzo: peeks nobody answers, at least 49 ticks apart; never an appearance.
    let peeks: Vec<u64> =
        events().filter(|l| l.text.starts_with("  RizzoPeek")).map(|l| l.tick).collect();
    assert_ne!(peeks.len(), 0);
    assert!(peeks.windows(2).all(|w| matches!(w, [a, b] if *b >= a + 49)), "{peeks:?}");
    assert!(events().all(|l| !l.text.contains("RizzoAppearance")));

    // The menu fire starts and takes something; paths never burn.
    let fire = after(&lines, "disaster fire");
    assert!(fire.contains(&"  DisasterStarted(Fire)"), "{fire:?}");
    assert!(fire.iter().any(|e| e.ends_with("(Fire)")), "{fire:?}");
    assert!(events().all(|l| !(l.text.contains("Dirt Path") && l.text.ends_with("(Fire)"))));

    // Five year-ends, each paying 10 a walking visitor.
    let year_ends: Vec<&str> =
        events().filter(|l| l.text.starts_with("  YearEnd")).map(|l| l.text).collect();
    assert_eq!(year_ends.len(), 5);
    let revenue: Vec<i64> = year_ends
        .iter()
        .filter_map(|e| e.split("park_revenue: Money(").nth(1)?.split(')').next()?.parse().ok())
        .collect();
    assert_eq!(revenue.len(), 5);
    assert!(revenue.iter().all(|r| r % 10 == 0), "{revenue:?}");

    // Nobody walks on water; fires and Charred Ground only on land.
    let view = sim.view();
    for (_, c) in view.creatures().filter(|(_, c)| c.is_visitor()) {
        assert!(!view.level(c.tile).is_water(), "a visitor on water at {:?}", c.tile);
    }
    for (_, o) in view.objects() {
        if ObjectType::FIRES.contains(&o.object_type) || o.object_type == ObjectType(193) {
            assert!(!view.level(o.anchor).is_water(), "{:?} on water", o.object_type);
        }
    }

    let spawned = |t: u16| format!("object_type: ObjectType({t}) }}");
    let seeds = events()
        .filter(|l| l.tick > 1)
        .filter(|l| [BLUEBELL, DAISY].iter().any(|&t| l.text.ends_with(&spawned(t))))
        .count();
    Measure {
        visits: events().filter(|l| l.text.ends_with("Visitor (Sim)")).count(),
        seeds,
        mail: events().filter(|l| l.text.starts_with("  MailArrived")).count(),
        revenue: revenue.iter().sum(),
        bred: false,
    }
}

/// Whether some natural type's weekly count rose by two or more in one week, from a
/// `--dump species` output (`step N … | Name count+Nd | …`).
fn bred(species: &str) -> bool {
    let mut last: BTreeMap<String, u32> = BTreeMap::new();
    let mut bred = false;
    for line in species.lines().filter(|l| l.starts_with("step ")) {
        for part in line.split(" | ").skip(1) {
            let Some((name, count)) = part.rsplit_once(' ') else { continue };
            let Ok(n) = count.split('+').next().unwrap_or("").parse::<u32>() else { continue };
            if name == "visitors" || name == "in-use" {
                continue;
            }
            let before = last.insert(name.to_owned(), n).unwrap_or(n);
            bred |= n >= before + 2;
        }
    }
    bred
}

#[test]
fn wave3_scenario_is_stable_plausible_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let options = Options { dump: DumpMode::Events, ..Options::default() };
    let first = run_source(SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!((first.hash, &first.output), (second.hash, &second.output));
    check(&first);
    assert_eq!(first.hash, WAVE3_HASH, "wave 3 hash changed: {:#018x}", first.hash);

    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, WAVE3_HASH);
}

#[test]
fn wave3_variants_show_a_living_park() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let runs: Vec<(Measure, u64)> = std::thread::scope(|s| {
        #[expect(clippy::needless_collect, reason = "every run is spawned before any is joined")]
        let runs: Vec<_> = (0..VARIANTS)
            .map(|shift| {
                let tables = tables.clone();
                s.spawn(move || {
                    let script = variant(shift);
                    let events = Options { dump: DumpMode::Events, ..Options::default() };
                    let outcome = run_source(&script, tables.clone(), &events).unwrap();
                    let species = Options { dump: DumpMode::Species, ..Options::default() };
                    let counts = run_source(&script, tables, &species).unwrap();
                    assert_eq!(counts.hash, outcome.hash);
                    (Measure { bred: bred(&counts.output), ..check(&outcome) }, outcome.hash)
                })
            })
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let hashes: BTreeSet<u64> = runs.iter().map(|r| r.1).collect();
    assert_eq!(hashes.len(), VARIANTS, "the variants take different draws");
    assert!(hashes.contains(&WAVE3_HASH), "variant 0 is the scenario");
    let measures: Vec<Measure> = runs.into_iter().map(|r| r.0).collect();
    let all = |f: fn(&Measure) -> bool| measures.iter().all(f);
    let most =
        |f: fn(&Measure) -> bool| measures.iter().filter(|m| f(m)).count() * 4 >= VARIANTS * 3;
    // Every run: visitors use the facilities and pay, the flowers seed, mail comes.
    assert!(all(|m| m.visits >= 5), "{measures:?}");
    assert!(all(|m| m.revenue > 0), "{measures:?}");
    assert!(all(|m| m.seeds > 0), "{measures:?}");
    assert!(all(|m| m.mail >= 2), "{measures:?}");
    // Most runs: some species breeds (a weekly count up by two).
    assert!(most(|m| m.bred), "{measures:?}");
    let mean = measures.iter().map(|m| m.visits).sum::<usize>() / VARIANTS;
    assert!(mean >= 20, "{measures:?}");
}

//! The visitors scenario (`scripts/visitors.sim`, task 3C) over the player's data: stable,
//! equal to the recorded hash, replayable, and plausible: visitors use the facilities, pay 10
//! each at every year-end, litter away from the trash can and stand only where they may.
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace
//! root).

use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_sim::{Level, ObjectType, Sim, Tables, Tile};
use sim_harness::{DumpMode, Options, run_source};

const SCRIPT: &str = include_str!("../scripts/visitors.sim");

/// The state hash at the end of the scenario. Update it (saying why in the commit) only when
/// a rule change is meant to change the outcome.
const HASH: u64 = 0xecb8_63a9_951a_bddc;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<Tables> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Tables::from_game_data(&GameData::load(dir).unwrap()))
}

/// Whether a visitor may stand on `tile`: free land, or a path, Packed Earth or Garbage.
fn walkable(sim: &Sim, tile: Tile) -> bool {
    let view = sim.view();
    let covering = view
        .object_at(tile)
        .and_then(|id| view.object(id))
        .is_some_and(|o| matches!(o.object_type.0, 173 | 174 | 188));
    covering || (view.level(tile) == Level::Land && !sim.is_occupied(tile))
}

/// (visitors walking, park revenue) at each year-end, from the weekly summaries.
fn year_ends(output: &str) -> Vec<(u32, u32)> {
    let mut creatures = 0;
    let mut out = Vec::new();
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("tick ") {
            let words: Vec<&str> = rest.split_whitespace().collect();
            let at = words.iter().position(|w| *w == "creatures").unwrap_or(0);
            creatures = words.get(at + 1).and_then(|n| n.parse().ok()).unwrap_or(0);
        } else if let Some(rest) = line.split("park_revenue: Money(").nth(1) {
            let revenue = rest.split(')').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            out.push((creatures, revenue));
        }
    }
    out
}

#[test]
fn visitors_scenario_is_stable_plausible_and_replays() {
    let Some(tables) = load() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let options = Options { dump: DumpMode::Week, ..Options::default() };
    let first = run_source(SCRIPT, tables.clone(), &options).unwrap();
    let second = run_source(SCRIPT, tables.clone(), &options).unwrap();
    assert_eq!((first.hash, &first.output), (second.hash, &second.output));
    assert_eq!(first.hash, HASH, "visitors hash changed: {:#018x}", first.hash);
    let replay = run_source(&first.log, tables, &Options::default()).unwrap();
    assert_eq!(replay.hash, HASH);

    // Every year-end pays 10 per visitor walking the park (the scenario has no animals).
    let ends = year_ends(&first.output);
    assert_eq!(ends.len(), 3);
    for &(walking, revenue) in &ends {
        assert!(walking >= 15, "{ends:?}");
        assert_eq!(revenue, 10 * walking, "{ends:?}");
    }
    // Plenty of visits, the Merry-Go-Round's among them.
    let visits = first.output.matches("Visitor (Sim)").count();
    assert!(visits > 50, "{visits} visits");
    assert!(first.output.contains("FacilitySound { sound: 20085"));

    let sim = first.sim.as_ref().unwrap();
    let view = sim.view();
    for (_, c) in view.creatures() {
        assert!(c.is_visitor(), "no animals in this park");
        assert!(walkable(sim, c.tile), "a visitor on {:?}", c.tile);
    }
    // Litter, but none within 8 tiles of the trash can at (58, 66).
    let litter: Vec<Tile> = view
        .of_type(ObjectType::GARBAGE)
        .filter_map(|id| view.object(id))
        .map(|o| o.anchor)
        .collect();
    assert!(litter.len() > 10, "{} garbage", litter.len());
    for t in litter {
        let (dx, dy) = (t.x() - 58, t.y() - 66);
        assert!(dx * dx + dy * dy >= 64, "garbage at {t:?}, next to the can");
    }
}

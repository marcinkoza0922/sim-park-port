//! Loads the player's game files through `GameData`. Skipped when no game directory is found
//! (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_formats::spd::ResourceType;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn load() -> Option<GameData> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(GameData::load(dir).unwrap())
}

macro_rules! require_data {
    () => {
        match load() {
            Some(data) => data,
            None => {
                eprintln!("skipped: no SimPark files found");
                return;
            }
        }
    };
}

#[test]
fn every_sprite_decodes_by_flat_id() {
    let data = require_data!();
    let ids: Vec<u32> = data.index().ids(ResourceType::SPRITE).collect();
    let mut decoded = 0;
    for &id in &ids {
        if data.has_sprite(id) {
            assert!(data.sprite(id).is_some(), "sprite {id} doesn't decode");
            decoded += 1;
        }
    }
    assert!(decoded > 2000, "only {decoded} sprites");
}

#[test]
fn known_ids_resolve() {
    let data = require_data!();
    // Bare ground: 80 × 41, anchored at the bottom vertex (park-rendering.md §2).
    let ground = data.sprite(3001).unwrap();
    assert_eq!((ground.width, ground.height, ground.hotspot), (80, 41, (-40, -41)));
    // The compass (SIMPARK group 8) and the PDA body (COMPUTER group 300).
    assert_eq!(data.sprite(8).map(|s| (s.width, s.height)), Some((85, 85)));
    assert_eq!(data.sprite(300).map(|s| (s.width, s.height)), Some((576, 475)));
    // The three 768-byte entries are sprites, not palettes.
    for id in [38251 + 5, 38351 + 1, 38401 + 8] {
        assert!(data.sprite(id).is_some(), "sprite {id}");
    }
    assert_eq!(data.objects().len(), 207);
    assert!(data.anim_def_for(0).is_some(), "visitor animation");
    assert!(data.anim_def_for(173).is_some(), "path animation");
    assert!(data.sound(20023).is_some());
    assert!(data.rizzo_voice(28000 + 101).is_some() || data.rizzo_voice(28000 + 3).is_some());
}

#[test]
fn palette_has_system_colours_and_bgr_order() {
    let data = require_data!();
    let palette = data.palette();
    assert_eq!(palette.color(251), [255, 255, 0]);
    assert_eq!(palette.color(0), [0, 0, 0]);
    // Entries 10–245 come from the file; land on the overview map (116) is brownish: red > blue.
    let [r, _, b] = palette.color(116);
    assert!(r > b, "land colour {:?}", palette.color(116));
}

#[test]
fn cursors_loaded_from_simpark_exe() {
    let data = require_data!();
    if data.dir().and_then(|d| d.resolve("SIMPARK.EXE")).is_none() {
        eprintln!("skipped: SIMPARK.EXE not found");
        return;
    }
    let expected = [30, 31, 32, 50, 51, 52, 53, 54, 55, 56, 57];
    assert_eq!(data.cursors().len(), expected.len());
    for id in expected {
        let cur = data.cursor(id).expect("missing cursor");
        assert_eq!((cur.width, cur.height), (32, 32), "cursor {id}");
        let hotspot = if id == 57 { (15, 15) } else { (0, 31) };
        assert_eq!((cur.hotspot_x, cur.hotspot_y), hotspot, "cursor {id}");
    }
}

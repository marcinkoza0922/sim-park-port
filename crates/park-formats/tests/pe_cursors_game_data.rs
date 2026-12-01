//! Checks the PE cursor parser against the player's `SIMPARK.EXE`.
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_formats::game_dir::GameDir;
use park_formats::pe_cursor;

#[test]
fn simpark_exe_has_expected_cursors() {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let Ok(dir) = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)) else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let Some(path) = dir.resolve("SIMPARK.EXE") else {
        eprintln!("skipped: SIMPARK.EXE not found in game directory");
        return;
    };
    let cursors = pe_cursor::open(&path).unwrap();

    let expected_ids: Vec<u16> = [30, 31, 32, 50, 51, 52, 53, 54, 55, 56, 57].into();
    let found_ids: Vec<u16> = cursors.keys().copied().collect();
    assert_eq!(found_ids, expected_ids);

    for id in expected_ids {
        let cur = &cursors[&id];
        assert_eq!((cur.width, cur.height), (32, 32), "cursor {id} dimensions");
        assert_eq!(cur.rgba.len(), 32 * 32 * 4, "cursor {id} rgba length");
        let expected_hotspot = if id == 57 { (15, 15) } else { (0, 31) };
        assert_eq!((cur.hotspot_x, cur.hotspot_y), expected_hotspot, "cursor {id} hotspot");
        // Every cursor has both transparent and opaque pixels.
        let pixels = cur.rgba.as_chunks::<4>().0;
        assert!(pixels.iter().any(|px| px[3] == 0), "cursor {id} has no transparency");
        assert!(pixels.iter().any(|px| px[3] == 255), "cursor {id} is all transparent");
    }
}

//! Checks the BMP reader against the player's `DATA/SIMPARK.SMK` (a BMP despite its name).
//! Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_formats::bmp::Bmp;
use park_formats::game_dir::GameDir;

#[test]
fn simpark_smk_is_an_8_bit_bmp() {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let Ok(dir) = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)) else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let path = dir.resolve("DATA/SIMPARK.SMK").unwrap();
    let bmp = Bmp::parse(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!((bmp.width, bmp.height, bmp.colors_used), (476, 282, 256));
    assert_eq!(bmp.pixels.len(), 476 * 282);
}

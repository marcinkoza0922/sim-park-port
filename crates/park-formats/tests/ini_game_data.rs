//! Checks the INI reader against the player's `SIMPARK.INI`. Skipped when no game directory is
//! found (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::ini::{self, Ini, PathError, Unresolvable};

#[test]
fn simpark_ini_names_the_archives() {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let Ok(dir) = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)) else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let path = dir.resolve(ini::FILE_NAME).unwrap();
    let bytes = std::fs::read(path).unwrap();
    let parsed = Ini::from_bytes(&bytes);
    assert_eq!(parsed.to_bytes().unwrap(), bytes, "unchanged file must round-trip");

    for name in ArchiveName::ALL {
        let value = parsed.archive(name).unwrap();
        assert_eq!(ini::resolve(&dir, value).unwrap(), dir.archive(name).unwrap());
    }
    assert_eq!(ini::resolve(&dir, parsed.video_dir().unwrap()), Ok(dir.resolve("DATA").unwrap()));
    // The tutorial is an absolute path on the original developer's drive.
    let tutorial = parsed.get("tutorial", "path").unwrap();
    assert!(matches!(
        ini::resolve(&dir, tutorial),
        Err(PathError::Unresolvable { reason: Unresolvable::Drive, .. })
    ));
}

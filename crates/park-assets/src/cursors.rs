//! Optional loading of tool cursor resources from `SIMPARK.EXE`.
//!
//! Data-only installs (such as Android) and synthetic archives in tests have no executable,
//! so a missing or unreadable `SIMPARK.EXE` leaves the cursor table empty instead of failing
//! [`crate::GameData::load`].

use std::collections::BTreeMap;

use park_formats::game_dir::GameDir;
use park_formats::pe_cursor::{self, CursorImage};

const EXECUTABLE: &str = "SIMPARK.EXE";

/// Loads all `RT_GROUP_CURSOR` cursors from `SIMPARK.EXE` under `dir`, or returns an empty
/// map if the executable is absent or unreadable.
pub(crate) fn load_cursors(dir: &GameDir) -> BTreeMap<u16, CursorImage> {
    let Some(path) = dir.resolve(EXECUTABLE) else {
        return BTreeMap::new();
    };
    pe_cursor::open(&path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::{env, fs};

    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let root =
            env::temp_dir().join(format!("park-assets-cursors-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("DATA")).unwrap();
        fs::write(root.join("DATA/SIMPARK.SPD"), b"").unwrap();
        root
    }

    #[test]
    fn missing_executable_yields_empty_map() {
        let root = temp_dir("missing");
        let dir = GameDir::new(&root).unwrap();
        assert!(load_cursors(&dir).is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn corrupt_executable_yields_empty_map() {
        let root = temp_dir("corrupt");
        fs::write(root.join("simpark.exe"), b"not a PE file").unwrap();
        let dir = GameDir::new(&root).unwrap();
        assert!(load_cursors(&dir).is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}

//! Saving and opening parks in the port's own format (`Sim::save`, roadmap D5). The original
//! uses Windows file dialogs; this wave has none, so Save writes `<park name>.spk` into the
//! save directory and Open takes the most recently saved park there (or the file given on the
//! command line).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use park_sim::{Sim, Tables};

use crate::common::Common;

/// Extension of the port's saved parks.
pub const EXTENSION: &str = "spk";
/// The original's message when saving fails.
pub const FAILED: &str =
    "Your park could not be saved to disk.  It is probably write-protected or full.";

/// A file name from the park's name: letters, digits, space, '-' and '_' kept.
pub fn file_name(park: &str) -> String {
    let base: String = park
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let base = base.trim();
    format!("{}.{EXTENSION}", if base.is_empty() { "park" } else { base })
}

/// Writes the park into the save directory.
pub fn save(c: &Common) -> io::Result<PathBuf> {
    let dir = c.save_dir();
    fs::create_dir_all(&dir)?;
    let path = dir.join(file_name(&c.sim.view().name));
    fs::write(&path, c.sim.save())?;
    Ok(path)
}

/// The most recently modified saved park in `dir`.
pub fn latest(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)))
        .filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max()
        .map(|(_, p)| p)
}

/// Loads a saved park, replacing the sim. Returns a message for the player on failure.
pub fn open(c: &mut Common, path: &Path) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let sim = Sim::load(Tables::from_game_data(&c.data), &bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    c.sim = sim;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names() {
        assert_eq!(file_name("Ranger Tess"), "Ranger Tess.spk");
        assert_eq!(file_name("a/b\\c:d"), "abcd.spk");
        assert_eq!(file_name("  "), "park.spk");
    }
}

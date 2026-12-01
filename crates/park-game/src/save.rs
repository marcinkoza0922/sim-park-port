//! Saving and opening parks (`Sim::save` / `Sim::open_any`, roadmap D5). Both `.spk` (port
//! format) and `.prk` (original format) are listed in the portable file picker and opened.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::common::Common;

/// Extension of the port's saved parks.
pub const EXTENSION: &str = "spk";
/// Extension of original SimPark saved parks.
pub const PRK_EXTENSION: &str = "prk";
/// Filename written automatically when Android suspends the activity during play.
pub const AUTOSAVE_NAME: &str = "autosave.spk";
/// The original's message when saving fails.
pub const FAILED: &str =
    "Your park could not be saved to disk.  It is probably write-protected or full.";

/// One entry listed in the Save / Open file picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParkEntry {
    pub name: String,
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

/// A file name from the park's name: letters, digits, space, '-' and '_' kept.
pub fn file_name(park: &str) -> String {
    let base: String = park
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let base = base.trim();
    format!("{}.{EXTENSION}", if base.is_empty() { "park" } else { base })
}

/// Sanitises a user-typed save filename and appends `.spk` if not already present.
pub fn ensure_extension(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        return format!("park.{EXTENSION}");
    }
    if Path::new(trimmed).extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) {
        trimmed.to_owned()
    } else {
        format!("{trimmed}.{EXTENSION}")
    }
}

/// Lists saved parks in `dir`, sorted newest first (tie-break by name ascending).
/// When `include_prk` is true, both `.spk` and `.prk` files are included; otherwise only `.spk`.
pub fn list_parks(dir: &Path, include_prk: bool) -> Vec<ParkEntry> {
    let Ok(read) = fs::read_dir(dir) else { return Vec::new() };
    let mut entries: Vec<ParkEntry> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && has_park_extension(p, include_prk))
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let modified = fs::metadata(&path).ok().and_then(|m| m.modified().ok());
            Some(ParkEntry { name, path, modified })
        })
        .collect();
    entries.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    entries
}

fn has_park_extension(path: &Path, include_prk: bool) -> bool {
    path.extension().is_some_and(|e| {
        e.eq_ignore_ascii_case(EXTENSION) || (include_prk && e.eq_ignore_ascii_case(PRK_EXTENSION))
    })
}

/// Writes the park to `path`, creating parent directories if needed.
pub fn save_to(c: &Common, path: &Path) -> io::Result<PathBuf> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, c.sim.save())?;
    Ok(path.to_path_buf())
}

/// Writes the park into the save directory under its default filename.
pub fn save(c: &Common) -> io::Result<PathBuf> {
    let path = c.save_dir().join(file_name(&c.sim.view().name));
    save_to(c, &path)
}

/// Writes an automatic suspend snapshot (`autosave.spk`) into the save directory.
pub fn autosave(c: &Common) -> io::Result<PathBuf> {
    let path = c.save_dir().join(AUTOSAVE_NAME);
    save_to(c, &path)
}

/// The most recently modified saved park in `dir`.
pub fn latest(dir: &Path) -> Option<PathBuf> {
    list_parks(dir, false).into_iter().next().map(|e| e.path)
}

/// Loads a saved park (`.spk` or original `.PRK`) into the session's sim (`Sim::open_any`:
/// the session's free units carry over, as in the original). Returns a message for the player
/// on failure.
pub fn open(c: &mut Common, path: &Path) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    c.sim.open_any(&bytes).map_err(|e| format!("{}: {e}", path.display()))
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

    #[test]
    fn ensure_extension_sanitises_and_appends_spk() {
        assert_eq!(ensure_extension("My Park"), "My Park.spk");
        assert_eq!(ensure_extension("My Park.spk"), "My Park.spk");
        assert_eq!(ensure_extension("My Park.SPK"), "My Park.SPK");
        assert_eq!(ensure_extension("../evil/park"), "evilpark.spk");
        assert_eq!(ensure_extension("   "), "park.spk");
    }

    #[test]
    fn list_parks_filters_extensions_and_sorts() {
        let dir = std::env::temp_dir().join(format!("simpark-save-list-{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("alpha.spk"), b"a").unwrap();
        fs::write(dir.join("beta.prk"), b"FFIM").unwrap();
        fs::write(dir.join("notes.txt"), b"x").unwrap();

        let spk_only = list_parks(&dir, false);
        assert_eq!(spk_only.len(), 1);
        assert_eq!(spk_only[0].name, "alpha.spk");

        let both = list_parks(&dir, true);
        let mut names: Vec<&str> = both.iter().map(|e| e.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["alpha.spk", "beta.prk"]);
        drop(fs::remove_dir_all(&dir));
    }
}

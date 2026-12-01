//! Locating the player's SimPark files, with case-insensitive lookup.
//!
//! The original runs on case-insensitive file systems and refers to its files in mixed case
//! (`.\data\simpark.spd` for `DATA/SIMPARK.SPD`), so every lookup ignores ASCII case.

use std::env;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Environment variable naming the game directory.
pub const ENV_VAR: &str = "SIMPARK_DIR";

/// Directory tried last, relative to the working directory.
pub const DEFAULT_DIR: &str = "SIMPARK";

/// The file whose presence identifies a game directory.
const MARKER: &str = "DATA/SIMPARK.SPD";

/// The four resource archives, by their `SIMPARK.INI` `[spud]` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArchiveName {
    /// `main`: sprites, palettes, animation definitions, the object table.
    Main,
    /// `soundz`: sound effects and music.
    Sounds,
    /// `pda`: the in-game computer's screens, encyclopedia and email.
    Pda,
    /// `rizzo`: Rizzo's scripts and voice.
    Rizzo,
}

impl ArchiveName {
    pub const ALL: [Self; 4] = [Self::Main, Self::Sounds, Self::Pda, Self::Rizzo];

    /// Path relative to the game directory (case-insensitive).
    pub fn path(self) -> &'static str {
        match self {
            Self::Main => "DATA/SIMPARK.SPD",
            Self::Sounds => "DATA/SOUNDZ.SPD",
            Self::Pda => "DATA/COMPUTER.SPD",
            Self::Rizzo => "DATA/RIZZO.SPD",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LocateError {
    #[error("no SimPark files found (looked in: {}); pass the directory or set {ENV_VAR}", Tried(.0))]
    NotFound(Vec<PathBuf>),
    #[error("{} is not a SimPark directory (no {MARKER})", .0.display())]
    NotGameDir(PathBuf),
}

struct Tried<'a>(&'a [PathBuf]);

impl fmt::Display for Tried<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, path) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{}", path.display())?;
        }
        Ok(())
    }
}

/// A directory holding the original game files (`SIMPARK.EXE`, `DATA/`, …).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDir {
    root: PathBuf,
}

impl GameDir {
    /// Uses `root`, which must contain the game's main archive.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, LocateError> {
        let dir = Self { root: root.into() };
        if dir.resolve(MARKER).is_some() { Ok(dir) } else { Err(LocateError::NotGameDir(dir.root)) }
    }

    /// Uses `explicit` if given; otherwise `$SIMPARK_DIR`, `./SIMPARK`, `.`, `<exe_dir>/SIMPARK`,
    /// then `<exe_dir>`.
    pub fn locate(explicit: Option<&Path>) -> Result<Self, LocateError> {
        if let Some(path) = explicit {
            return Self::new(path);
        }
        let mut candidates: Vec<PathBuf> =
            env::var_os(ENV_VAR).map(PathBuf::from).into_iter().collect();
        candidates.push(DEFAULT_DIR.into());
        candidates.push(PathBuf::from("."));
        if let Some(exe_dir) =
            env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf))
        {
            candidates.push(exe_dir.join(DEFAULT_DIR));
            candidates.push(exe_dir);
        }
        candidates
            .iter()
            .find_map(|c| Self::new(c.clone()).ok())
            .ok_or(LocateError::NotFound(candidates))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Finds `relative` (separated by `/` or `\`, optionally starting with `.\`) under the
    /// root, ignoring ASCII case. `None` if it doesn't exist.
    pub fn resolve(&self, relative: &str) -> Option<PathBuf> {
        let mut path = self.root.clone();
        for part in relative.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
            let exact = path.join(part);
            path = if exact.exists() {
                exact
            } else {
                fs::read_dir(&path)
                    .ok()?
                    .filter_map(Result::ok)
                    .map(|e| e.file_name())
                    .filter(|name| name.to_str().is_some_and(|n| n.eq_ignore_ascii_case(part)))
                    .min()
                    .map(|name| path.join(name))?
            };
        }
        Some(path)
    }

    pub fn archive(&self, name: ArchiveName) -> Option<PathBuf> {
        self.resolve(name.path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_game_dir(name: &str) -> PathBuf {
        let root = env::temp_dir().join(format!("park-formats-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join("Data")).unwrap();
        fs::write(root.join("Data/SimPark.spd"), b"").unwrap();
        root
    }

    #[test]
    fn resolves_ignoring_case_and_separators() {
        let root = temp_game_dir("resolve");
        let dir = GameDir::new(&root).unwrap();
        let expected = root.join("Data/SimPark.spd");
        assert_eq!(dir.resolve(".\\data\\simpark.spd"), Some(expected.clone()));
        assert_eq!(dir.archive(ArchiveName::Main), Some(expected));
        assert_eq!(dir.resolve("DATA/MISSING.SPD"), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_directories_without_the_main_archive() {
        let root = env::temp_dir();
        assert!(matches!(GameDir::new(&root), Err(LocateError::NotGameDir(_))));
    }
}

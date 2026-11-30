//! Windows paths from INI values, mapped onto the game directory.

use std::fmt;
use std::path::PathBuf;

use crate::game_dir::GameDir;

/// Why a path can't be mapped onto the game directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unresolvable {
    Empty,
    /// `C:\…` or drive-relative `C:…`: the player's drive layout is unknown here.
    Drive,
    /// `\\server\share\…`.
    Unc,
    /// `\…`: the root of the current drive.
    Rooted,
    /// Contains `..`, which would leave the game directory.
    ParentDir,
}

impl fmt::Display for Unresolvable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "empty path",
            Self::Drive => "absolute path on a drive",
            Self::Unc => "network (UNC) path",
            Self::Rooted => "path from the drive root",
            Self::ParentDir => "path leaves the game directory",
        })
    }
}

/// A classified path value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinPath<'a> {
    /// Relative to the game directory (`.\data`, `data\simpark.spd`), as given.
    Relative(&'a str),
    Unresolvable(Unresolvable),
}

/// Classifies a Windows path; `/` and `\` are both separators.
pub fn classify(value: &str) -> WinPath<'_> {
    let value = value.trim();
    let is_sep = |c: char| c == '\\' || c == '/';
    let mut chars = value.chars();
    let (first, second) = (chars.next(), chars.next());
    let reason = if value.is_empty() {
        Unresolvable::Empty
    } else if first.is_some_and(is_sep) && second.is_some_and(is_sep) {
        Unresolvable::Unc
    } else if first.is_some_and(is_sep) {
        Unresolvable::Rooted
    } else if first.is_some_and(|c| c.is_ascii_alphabetic()) && second == Some(':') {
        Unresolvable::Drive
    } else if value.split(is_sep).any(|part| part.trim() == "..") {
        Unresolvable::ParentDir
    } else {
        return WinPath::Relative(value);
    };
    WinPath::Unresolvable(reason)
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PathError {
    #[error("{value:?}: {reason}")]
    Unresolvable { value: String, reason: Unresolvable },
    #[error("{value:?}: not found in the game directory")]
    NotFound { value: String },
}

/// Finds a relative path value under the game directory, ignoring case.
pub fn resolve(dir: &GameDir, value: &str) -> Result<PathBuf, PathError> {
    match classify(value) {
        WinPath::Relative(relative) => {
            dir.resolve(relative).ok_or_else(|| PathError::NotFound { value: value.to_owned() })
        }
        WinPath::Unresolvable(reason) => {
            Err(PathError::Unresolvable { value: value.to_owned(), reason })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_windows_paths() {
        assert_eq!(classify(" .\\data "), WinPath::Relative(".\\data"));
        assert_eq!(classify("data/x.spd"), WinPath::Relative("data/x.spd"));
        assert_eq!(classify("a..b\\c"), WinPath::Relative("a..b\\c"));
        let cases = [
            ("", Unresolvable::Empty),
            ("C:\\WAREZ\\S\\tutorial\\RizzTut.exe", Unresolvable::Drive),
            ("d:x", Unresolvable::Drive),
            ("\\\\server\\share", Unresolvable::Unc),
            ("\\data", Unresolvable::Rooted),
            (".\\data\\..\\..\\etc", Unresolvable::ParentDir),
        ];
        for (value, reason) in cases {
            assert_eq!(classify(value), WinPath::Unresolvable(reason), "{value}");
        }
    }

    #[test]
    fn resolves_relative_paths_in_the_game_dir() {
        let root = std::env::temp_dir().join(format!("park-formats-ini-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Data")).unwrap();
        std::fs::write(root.join("Data/SimPark.spd"), b"").unwrap();
        let dir = GameDir::new(&root).unwrap();
        assert_eq!(resolve(&dir, ".\\data\\simpark.spd"), Ok(root.join("Data/SimPark.spd")));
        assert_eq!(resolve(&dir, ".\\data"), Ok(root.join("Data")));
        assert!(matches!(resolve(&dir, ".\\data\\none.spd"), Err(PathError::NotFound { .. })));
        let err = resolve(&dir, "C:\\x").unwrap_err();
        assert_eq!(err.to_string(), "\"C:\\\\x\": absolute path on a drive");
        std::fs::remove_dir_all(root).unwrap();
    }
}

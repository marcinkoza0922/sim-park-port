//! Where the reference install lives and how it is laid out.
//!
//! ```text
//! ~/simpark-reference/            ($SIMPARK_REF overrides)
//!   prefix/                       Wine prefix (WINEPREFIX)
//!     drive_c/SIMPARK/            game copy, patched SIMPARK.EXE  (C:\SIMPARK)
//!     drive_c/windows/simpark.ini INI with C:\SIMPARK paths and RunInWindow=1
//!   logs/                         the last session: gamescope and Wine output (session.log),
//!                                 actions with times (actions.log), the sound guard
//!                                 (guard.log), the background recorder (record.log)
//!   shots/                        default place for screenshots
//!   bursts/<unix ms>/             default place for `burst` series (burst.csv, NNNN.png)
//!   recordings/<unix ms>.wav      default place for `record`
//!   samples/<unix ms>/            default place for `sample` runs (samples.csv, NNNNNN.png)
//!   font.txt                      glyph templates for `read`, learned with `learn`
//!   session                       state of the running session (absent when stopped)
//!   recording                     the background recording's pid and file (while it runs)
//! ```
//!
//! Everything a session uses is per root: the Wine prefix (and with it the wineserver), the
//! session file, the logs, the sound sink ([`Layout::sink_name`]) and, headless, gamescope's
//! own X display. So installs under different roots can run at the same time.

use std::env;
use std::path::PathBuf;

use anyhow::{Context as _, Result};

/// Name of the game directory inside the prefix's `C:` drive.
pub const GAME_DIR_NAME: &str = "SIMPARK";

/// Paths of one reference install.
#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    /// `$SIMPARK_REF`, else `~/simpark-reference`.
    pub fn from_env() -> Result<Self> {
        if let Some(root) = env::var_os("SIMPARK_REF") {
            return Ok(Self { root: root.into() });
        }
        let home = env::var_os("HOME").context("HOME is not set; set SIMPARK_REF instead")?;
        Ok(Self { root: PathBuf::from(home).join("simpark-reference") })
    }

    pub fn prefix(&self) -> PathBuf {
        self.root.join("prefix")
    }

    pub fn drive_c(&self) -> PathBuf {
        self.prefix().join("drive_c")
    }

    pub fn game(&self) -> PathBuf {
        self.drive_c().join(GAME_DIR_NAME)
    }

    pub fn ini(&self) -> PathBuf {
        self.drive_c().join("windows").join("simpark.ini")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn shots(&self) -> PathBuf {
        self.root.join("shots")
    }

    pub fn samples(&self) -> PathBuf {
        self.root.join("samples")
    }

    /// Glyph templates learned from screenshots (game-derived; stays out of the repository).
    pub fn font(&self) -> PathBuf {
        self.root.join("font.txt")
    }

    /// Every action command of the current session with its start and end time.
    pub fn actions_log(&self) -> PathBuf {
        self.logs().join("actions.log")
    }

    pub fn session_file(&self) -> PathBuf {
        self.root.join("session")
    }

    /// The `PulseAudio` null sink this install's sessions play into, unique per root.
    pub fn sink_name(&self) -> String {
        crate::audio::sink_name(&self.root)
    }
}

//! Builds the reference install: Wine prefix, game copy, patched executable, INI.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail, ensure};
use park_formats::game_dir::GameDir;

use crate::paths::{GAME_DIR_NAME, Layout};
use crate::wine;

/// Options for [`run`].
#[derive(Debug)]
pub struct Options {
    /// The player's game files.
    pub source: GameDir,
    /// The display patcher, run as a black box: `python3 <patcher> <in.exe> <out.exe>`.
    pub patcher: PathBuf,
    /// Rewrite the INI even if one exists (it holds the game's saved options).
    pub reset_ini: bool,
}

/// Files from the player's directory that are not copied: the executable is written patched,
/// the INI is generated, and the error log belongs to the player's runs.
const SKIPPED: [&str; 3] = ["SIMPARK.EXE", "SIMPARK.INI", "PARKERR.TXT"];

pub fn run(layout: &Layout, opts: &Options, log: &mut dyn std::io::Write) -> Result<()> {
    let exe = opts.source.resolve("SIMPARK.EXE").context("no SIMPARK.EXE in the game directory")?;
    ensure!(opts.patcher.is_file(), "display patcher not found at {}", opts.patcher.display());
    for dir in [layout.root.clone(), layout.logs(), layout.shots()] {
        fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    }

    if layout.drive_c().join("windows").is_dir() {
        writeln!(log, "prefix: {} (exists)", layout.prefix().display())?;
    } else {
        writeln!(log, "prefix: creating {}", layout.prefix().display())?;
        create_prefix(layout)?;
    }

    let game = layout.game();
    let copied = copy_tree(opts.source.root(), &game, true)?;
    writeln!(log, "game: copied {copied} files to {}", game.display())?;

    let status = Command::new("python3")
        .arg(&opts.patcher)
        .arg(&exe)
        .arg(game.join("SIMPARK.EXE"))
        .stdout(Stdio::null())
        .status()
        .context("running the display patcher with python3")?;
    ensure!(status.success(), "display patcher failed ({status})");
    writeln!(log, "exe: patched copy written")?;

    let ini = layout.ini();
    if ini.exists() && !opts.reset_ini {
        writeln!(log, "ini: {} (kept; --reset-ini rewrites it)", ini.display())?;
    } else {
        fs::write(&ini, ini_text()).with_context(|| format!("writing {}", ini.display()))?;
        writeln!(log, "ini: wrote {}", ini.display())?;
    }
    Ok(())
}

/// Runs `wineboot -i` without any display, so no window appears anywhere.
fn create_prefix(layout: &Layout) -> Result<()> {
    let mut cmd = Command::new("wineboot");
    cmd.arg("-i").stdout(Stdio::null()).stderr(Stdio::null());
    wine::configure(&mut cmd, layout);
    cmd.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    let status = cmd.status().context("running wineboot (is Wine installed?)")?;
    if !status.success() {
        bail!("wineboot -i failed ({status})");
    }
    // wineboot returns before the server has written the registry; wait for it.
    let status = wine::wineserver(layout, "-w")?;
    ensure!(status.success(), "wineserver -w failed ({status})");
    Ok(())
}

/// The INI the game reads from the Windows directory. Paths are absolute so the working
/// directory doesn't matter; the tutorial path is kept for completeness (the rip lacks it).
pub fn ini_text() -> String {
    let lines = [
        "[smacker]".to_owned(),
        format!("path=C:\\{GAME_DIR_NAME}\\DATA"),
        String::new(),
        "[spud]".to_owned(),
        format!("main=C:\\{GAME_DIR_NAME}\\DATA\\SIMPARK.SPD"),
        format!("soundz=C:\\{GAME_DIR_NAME}\\DATA\\SOUNDZ.SPD"),
        format!("pda=C:\\{GAME_DIR_NAME}\\DATA\\COMPUTER.SPD"),
        format!("rizzo=C:\\{GAME_DIR_NAME}\\DATA\\RIZZO.SPD"),
        String::new(),
        "[TUTORIAL]".to_owned(),
        format!("path=C:\\{GAME_DIR_NAME}\\TUTORIAL\\RizzTut.exe"),
        String::new(),
        "[Options]".to_owned(),
        "RunInWindow=1".to_owned(),
        String::new(),
    ];
    lines.join("\r\n")
}

/// Copies `from` into `to` recursively, overwriting files. At the top level, skips
/// [`SKIPPED`]. Returns the number of files copied.
fn copy_tree(from: &Path, to: &Path, top: bool) -> Result<usize> {
    fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let mut entries: Vec<_> = fs::read_dir(from)
        .with_context(|| format!("reading {}", from.display()))?
        .collect::<Result<_, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut count = 0;
    for entry in entries {
        let name = entry.file_name();
        let skip =
            top && name.to_str().is_some_and(|n| SKIPPED.iter().any(|s| s.eq_ignore_ascii_case(n)));
        if skip {
            continue;
        }
        let (src, dst) = (entry.path(), to.join(&name));
        if entry.file_type()?.is_dir() {
            count += copy_tree(&src, &dst, false)?;
        } else {
            fs::copy(&src, &dst).with_context(|| format!("copying {}", src.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_has_crlf_absolute_paths_and_window_mode() {
        let ini = ini_text();
        assert!(ini.contains("main=C:\\SIMPARK\\DATA\\SIMPARK.SPD\r\n"));
        assert!(ini.contains("[Options]\r\nRunInWindow=1\r\n"));
        assert!(!ini.contains("WAREZ"));
    }
}

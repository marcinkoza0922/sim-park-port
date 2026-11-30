//! Running Wine against the reference prefix.

use std::process::{Command, ExitStatus, Stdio};

use anyhow::{Context as _, Result};

use crate::paths::Layout;

/// Points `cmd` at the reference prefix, quiets Wine's debug output (unless
/// `$REF_DRIVER_WINEDEBUG` asks for some, e.g. `+event` to see X focus events in the session
/// log) and keeps Wine from touching the player's desktop (no menu entries, no Mono or Gecko
/// install prompts).
pub fn configure(cmd: &mut Command, layout: &Layout) {
    let debug = std::env::var_os("REF_DRIVER_WINEDEBUG").unwrap_or_else(|| "-all".into());
    cmd.env("WINEPREFIX", layout.prefix())
        .env("WINEDEBUG", debug)
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe=d;mscoree=d;mshtml=d");
}

/// Runs `wineserver <arg>` for the reference prefix (`-k` kills, `-w` waits).
pub fn wineserver(layout: &Layout, arg: &str) -> Result<ExitStatus> {
    let mut cmd = Command::new("wineserver");
    cmd.arg(arg).stdout(Stdio::null()).stderr(Stdio::null());
    configure(&mut cmd, layout);
    cmd.status().context("running wineserver")
}

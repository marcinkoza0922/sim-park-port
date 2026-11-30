//! Keeping the game's sound off the player's speakers.
//!
//! The game needs a working audio device: with Wine's audio driver disabled it stalls on the
//! first sound effect. So instead of disabling audio, a session gets a temporary null sink
//! (loaded with `pactl`, so `PulseAudio` or `PipeWire` with its Pulse server) and the game is
//! pointed at it with `PULSE_SINK`. The sink is clocked in real time, so sound-paced waits
//! behave as with speakers, and its monitor source can be recorded to observe sounds.

use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, ensure};

/// Name of the null sink sessions play into.
pub const SINK: &str = "simpark_ref";

/// Loads a null sink named [`SINK`]; returns the module index to unload later.
pub fn load_null_sink() -> Result<u32> {
    let out = Command::new("pactl")
        .args([
            "load-module",
            "module-null-sink",
            &format!("sink_name={SINK}"),
            "sink_properties=device.description=SimPark-reference",
        ])
        .stderr(Stdio::null())
        .output()
        .context("running pactl")?;
    ensure!(out.status.success(), "pactl load-module failed ({})", out.status);
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().parse().with_context(|| format!("unexpected pactl output '{}'", text.trim()))
}

/// Unloads the module loaded by [`load_null_sink`]. Best effort: false if it failed.
pub fn unload(module: u32) -> bool {
    Command::new("pactl")
        .args(["unload-module", &module.to_string()])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

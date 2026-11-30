//! Keeping the game's sound off the player's speakers.
//!
//! The game needs a working audio device: with Wine's audio driver disabled it stalls on the
//! first sound effect. So instead of disabling audio, a session gets a temporary null sink
//! (loaded with `pactl`, so `PulseAudio` or `PipeWire` with its Pulse server) and the game is
//! pointed at it with `PULSE_SINK`. The sink is clocked in real time, so sound-paced waits
//! behave as with speakers, and its monitor source can be recorded to observe sounds.
//!
//! Each install root gets its own sink ([`sink_name`]), so sessions of different roots can
//! run at the same time without sharing a sound device.

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, ensure};

/// Prefix of every sink name.
pub const SINK_PREFIX: &str = "simpark_ref";

/// Longest root-name part kept in a sink name (the hash keeps names unique anyway).
const MAX_NAME_PART: usize = 24;

/// The null sink name for the install at `root`: `simpark_ref_<name>_<hash>`, where `<name>`
/// is the root's last path component reduced to `[a-z0-9_]` and `<hash>` is 8 hex digits of
/// the root's absolute path (FNV-1a, so it is stable across builds and machines). Valid as a
/// `PulseAudio` sink name and as `PULSE_SINK`.
pub fn sink_name(root: &Path) -> String {
    let absolute = std::fs::canonicalize(root)
        .or_else(|_| std::path::absolute(root))
        .unwrap_or_else(|_| root.to_path_buf());
    let name: String = absolute
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .take(MAX_NAME_PART)
        .collect();
    let name = name.trim_matches('_');
    let hash = fnv1a(absolute.as_os_str().as_encoded_bytes());
    if name.is_empty() {
        format!("{SINK_PREFIX}_{hash:08x}")
    } else {
        format!("{SINK_PREFIX}_{name}_{hash:08x}")
    }
}

/// 32-bit FNV-1a.
fn fnv1a(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// Loads a null sink named `sink`; returns the module index to unload later. Modules left
/// behind by a session of the same root that wasn't stopped cleanly are unloaded first, so
/// the name always refers to exactly one sink.
pub fn load_null_sink(sink: &str) -> Result<u32> {
    unload_sink(sink);
    let out = Command::new("pactl")
        .args([
            "load-module",
            "module-null-sink",
            &format!("sink_name={sink}"),
            &format!("sink_properties=device.description=SimPark-reference-{sink}"),
        ])
        .stderr(Stdio::null())
        .output()
        .context("running pactl")?;
    ensure!(out.status.success(), "pactl load-module failed ({})", out.status);
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim().parse().with_context(|| format!("unexpected pactl output '{}'", text.trim()))
}

/// Indices of loaded null-sink modules whose sink is named `sink`.
fn modules_for(sink: &str) -> Vec<u32> {
    let Ok(out) = Command::new("pactl")
        .args(["list", "short", "modules"])
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    parse_modules(&String::from_utf8_lossy(&out.stdout), sink)
}

/// Parses `pactl list short modules` (`index<TAB>name<TAB>arguments`).
fn parse_modules(listing: &str, sink: &str) -> Vec<u32> {
    let wanted = format!("sink_name={sink}");
    listing
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let index = fields.next()?.trim().parse().ok()?;
            (fields.next()? == "module-null-sink").then_some(())?;
            let args = fields.next().unwrap_or_default();
            args.split_whitespace().any(|a| a == wanted).then_some(index)
        })
        .collect()
}

/// Unloads every null sink named `sink`. Best effort; returns how many were unloaded.
pub fn unload_sink(sink: &str) -> usize {
    modules_for(sink).into_iter().filter(|&m| unload(m)).count()
}

/// Unloads one module. Best effort: false if it failed.
pub fn unload(module: u32) -> bool {
    Command::new("pactl")
        .args(["unload-module", &module.to_string()])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sink_names_are_per_root_stable_and_pactl_safe() {
        let a = sink_name(Path::new("/nonexistent/simpark-reference-2e-a"));
        let b = sink_name(Path::new("/nonexistent/simpark-reference-2e-b"));
        assert_ne!(a, b);
        assert_eq!(a, sink_name(Path::new("/nonexistent/simpark-reference-2e-a")));
        assert!(a.starts_with("simpark_ref_simpark_reference_2e_a_"), "{a}");
        for name in [&a, &b, &sink_name(Path::new("/")), &sink_name(Path::new("/x/Ü ber.d"))] {
            assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "{name}");
            assert!(name.len() <= SINK_PREFIX.len() + 1 + MAX_NAME_PART + 9, "{name}");
        }
        // Same last component, different parents: still different sinks.
        assert_ne!(sink_name(Path::new("/p/ref")), sink_name(Path::new("/q/ref")));
    }

    #[test]
    fn finds_only_this_roots_modules() {
        let listing = "7\tmodule-null-sink\tsink_name=simpark_ref_a_1 sink_properties=x\n\
                       8\tmodule-null-sink\tsink_name=simpark_ref_a_12\n\
                       9\tmodule-loopback\tsink_name=simpark_ref_a_1\n\
                       10\tmodule-null-sink\tsink_name=simpark_ref_a_1\n";
        assert_eq!(parse_modules(listing, "simpark_ref_a_1"), [7, 10]);
        assert_eq!(parse_modules("", "x"), Vec::<u32>::new());
    }
}

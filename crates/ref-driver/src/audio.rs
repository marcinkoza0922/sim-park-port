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
//!
//! Keeping the sound there takes more than `PULSE_SINK` under `PipeWire` with `WirePlumber`:
//!
//! - The sink gets a negative priority ([`SINK_PROPERTIES`]), so `WirePlumber` doesn't pick it
//!   as the desktop's default sink while any other sink exists. `start` also checks the
//!   default before and after loading it and sets it back if it changed anyway. When the
//!   desktop has no real output (an HDMI monitor asleep), `WirePlumber`'s "Dummy Output" goes
//!   away as soon as any sink exists, so a reference sink is then the default until the real
//!   output returns. Nothing is audible, but desktop sounds play into that sink.
//! - The game's stream gets properties ([`STREAM_PROPERTIES`], passed with `PULSE_PROP`) that
//!   pin it to its target: `WirePlumber` otherwise marks a stream that lands on the default
//!   sink (as above) as "follow the default" and moves it to the speakers when the default
//!   changes back.
//! - The sink is unmuted and set to 100 % after loading: a sink with a name seen before can
//!   come up muted, and its monitor then records silence.
//!
//! The session's guard ([`crate::guard`]) keeps checking all of this while the game runs.

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, ensure};

/// Prefix of every sink name.
pub const SINK_PREFIX: &str = "simpark_ref";

/// Properties of the null sink besides its description: a session priority below every other
/// sink's (real outputs, the dummy output and sinks of older `ref-driver` builds, which have
/// 0), so it doesn't become the default sink, and no restored volume or mute.
pub const SINK_PROPERTIES: &str = "priority.session=-1000 state.restore-props=false";

/// Properties of the game's stream, for `PULSE_PROP` (libpulse adds them to the client, and
/// pipewire-pulse copies them onto its streams). `node.dont-reconnect` stops `WirePlumber`
/// from re-linking the stream when the default sink changes, `node.dont-move` makes it ignore
/// moves through metadata (which is how "follow the default" is stored; pipewire-pulse then
/// refuses `move-sink-input` too), `node.dont-fallback` keeps it off the default sink if its
/// own is missing, and the `state.*` keys keep it from restoring a target, volume or mute
/// saved under the game's name.
pub const STREAM_PROPERTIES: &str = "node.dont-reconnect=true node.dont-move=true \
                                     node.dont-fallback=true state.restore-target=false \
                                     state.restore-props=false";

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

/// Loads a null sink named `sink`, unmuted at 100 %; returns the module index to unload
/// later. Modules left behind by a session of the same root that wasn't stopped cleanly are
/// unloaded first, so the name always refers to exactly one sink.
pub fn load_null_sink(sink: &str) -> Result<u32> {
    unload_sink(sink);
    let description = format!("device.description=SimPark-reference-{sink}");
    let out = pactl()
        .args([
            "load-module",
            "module-null-sink",
            &format!("sink_name={sink}"),
            &format!("sink_properties={description} {SINK_PROPERTIES}"),
        ])
        .stderr(Stdio::null())
        .output()
        .context("running pactl")?;
    ensure!(out.status.success(), "pactl load-module failed ({})", out.status);
    let text = String::from_utf8_lossy(&out.stdout);
    let module = text
        .trim()
        .parse()
        .with_context(|| format!("unexpected pactl output '{}'", text.trim()))?;
    unmute(sink)?;
    Ok(module)
}

/// Unmutes `sink` and sets its volume to 100 %.
pub fn unmute(sink: &str) -> Result<()> {
    run(&["set-sink-mute", sink, "0"])?;
    run(&["set-sink-volume", sink, "100%"])
}

/// Whether `sink` is muted, if `pactl` can tell.
pub fn sink_muted(sink: &str) -> Option<bool> {
    let out = pactl().args(["get-sink-mute", sink]).stderr(Stdio::null()).output().ok()?;
    match String::from_utf8_lossy(&out.stdout).trim() {
        "Mute: yes" => Some(true),
        "Mute: no" => Some(false),
        _ => None,
    }
}

/// The desktop's current default sink, if `pactl` can tell.
pub fn default_sink() -> Option<String> {
    let out = pactl().arg("get-default-sink").stderr(Stdio::null()).output().ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// Names of all sinks, by index.
pub fn sinks() -> Result<Vec<(u32, String)>> {
    let out = pactl().args(["list", "short", "sinks"]).stderr(Stdio::null()).output()?;
    ensure!(out.status.success(), "pactl list sinks failed ({})", out.status);
    Ok(parse_short_sinks(&String::from_utf8_lossy(&out.stdout)))
}

/// Parses `pactl list short sinks` (`index<TAB>name<TAB>...`).
fn parse_short_sinks(listing: &str) -> Vec<(u32, String)> {
    listing
        .lines()
        .filter_map(|l| {
            let mut fields = l.split('\t');
            let index = fields.next()?.trim().parse().ok()?;
            Some((index, fields.next()?.to_owned()))
        })
        .collect()
}

/// Whether `default` must be set back to `before`: it became a reference sink (of any root),
/// and `before` still exists among `sinks`.
pub fn needs_restore(before: &str, default: &str, sinks: &[(u32, String)]) -> bool {
    default != before
        && default.starts_with(SINK_PREFIX)
        && !before.starts_with(SINK_PREFIX)
        && sinks.iter().any(|(_, s)| s == before)
}

/// If the default sink became a reference sink while `before` still exists, makes `before`
/// the default again. Returns the default that was replaced, if any.
pub fn restore_default(before: &str) -> Result<Option<String>> {
    let Some(now) = default_sink() else { return Ok(None) };
    if !needs_restore(before, &now, &sinks()?) {
        return Ok(None);
    }
    run(&["set-default-sink", before])?;
    Ok(Some(now))
}

/// A `pactl` command with untranslated output.
pub fn pactl() -> Command {
    let mut cmd = Command::new("pactl");
    cmd.env("LC_ALL", "C");
    cmd
}

/// Runs `pactl args`, failing on a non-zero status.
pub fn run(args: &[&str]) -> Result<()> {
    let status = pactl().args(args).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
    ensure!(status.success(), "pactl {} failed ({status})", args.join(" "));
    Ok(())
}

/// Indices of loaded null-sink modules whose sink is named `sink`.
fn modules_for(sink: &str) -> Vec<u32> {
    let Ok(out) = pactl().args(["list", "short", "modules"]).stderr(Stdio::null()).output() else {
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
    pactl()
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

    #[test]
    fn restores_only_a_default_taken_by_a_reference_sink() {
        let sinks = parse_short_sinks(
            "11037\talsa_output.hdmi\tPipeWire\ts32le 2ch 48000Hz\tRUNNING\n\
             11098\tsimpark_ref_x_1\tPipeWire\tfloat32le 2ch 48000Hz\tIDLE\n",
        );
        assert_eq!(sinks[1], (11098, "simpark_ref_x_1".to_owned()));
        assert!(needs_restore("alsa_output.hdmi", "simpark_ref_x_1", &sinks));
        assert!(!needs_restore("alsa_output.hdmi", "alsa_output.hdmi", &sinks));
        // The user picked another real sink: leave it.
        assert!(!needs_restore("alsa_output.hdmi", "bluez_output.x", &sinks));
        // The old default is gone: nothing to go back to.
        assert!(!needs_restore("usb_output", "simpark_ref_x_1", &sinks));
    }
}

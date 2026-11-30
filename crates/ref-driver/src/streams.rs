//! The game's playback streams (Pulse "sink inputs") and where they actually go.
//!
//! A stream belongs to a session when the process that opened it runs in the session's Wine
//! prefix (`WINEPREFIX` in its environment), so streams of other roots, and other programs,
//! are never touched.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;

use anyhow::{Result, ensure};

use crate::audio;

/// One playback stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinkInput {
    pub index: u32,
    /// Index of the sink it plays into.
    pub sink: u32,
    pub mute: bool,
    pub props: HashMap<String, String>,
}

impl SinkInput {
    /// The process that opened the stream.
    pub fn pid(&self) -> Option<u32> {
        self.props.get("application.process.id")?.parse().ok()
    }

    /// Whether the pinning properties ([`audio::STREAM_PROPERTIES`]) are on the stream.
    pub fn pinned(&self) -> bool {
        ["node.dont-reconnect", "node.dont-move"]
            .iter()
            .all(|k| self.props.get(*k).is_some_and(|v| v == "true"))
    }
}

/// All playback streams.
pub fn sink_inputs() -> Result<Vec<SinkInput>> {
    let out = audio::pactl().args(["list", "sink-inputs"]).stderr(Stdio::null()).output()?;
    ensure!(out.status.success(), "pactl list sink-inputs failed ({})", out.status);
    Ok(parse_sink_inputs(&String::from_utf8_lossy(&out.stdout)))
}

/// Parses `pactl list sink-inputs` (with `LC_ALL=C`).
fn parse_sink_inputs(listing: &str) -> Vec<SinkInput> {
    let mut all = Vec::new();
    let mut current: Option<SinkInput> = None;
    for line in listing.lines() {
        if let Some(n) = line.strip_prefix("Sink Input #") {
            all.extend(current.take());
            let index = n.trim().parse().unwrap_or(u32::MAX);
            current = Some(SinkInput { index, sink: u32::MAX, mute: false, props: HashMap::new() });
            continue;
        }
        let Some(input) = current.as_mut() else { continue };
        let trimmed = line.trim();
        if let Some(v) = trimmed.strip_prefix("Sink:") {
            input.sink = v.trim().parse().unwrap_or(u32::MAX);
        } else if let Some(v) = trimmed.strip_prefix("Mute:") {
            input.mute = v.trim() == "yes";
        } else if line.starts_with("\t\t")
            && let Some((key, value)) = trimmed.split_once(" = ")
        {
            input.props.insert(key.to_owned(), value.trim_matches('"').to_owned());
        }
    }
    all.extend(current);
    all
}

/// Whether process `pid` runs in the Wine prefix `prefix`.
fn in_prefix(pid: u32, prefix: &Path) -> bool {
    let Ok(env) = std::fs::read(format!("/proc/{pid}/environ")) else { return false };
    let wanted = [b"WINEPREFIX=".as_slice(), prefix.as_os_str().as_encoded_bytes()].concat();
    env.split(|&b| b == 0).any(|var| var == wanted.as_slice())
}

/// The streams opened by processes of the Wine prefix `prefix`.
pub fn game_streams(prefix: &Path) -> Result<Vec<SinkInput>> {
    Ok(sink_inputs()?
        .into_iter()
        .filter(|s| s.pid().is_some_and(|p| in_prefix(p, prefix)))
        .collect())
}

/// Streams on `sink` that asked for another sink that exists: (stream, the sink it asked
/// for). Typically another reference session's game, started by an older `ref-driver` without
/// pinning: when `sink` became the default, `WirePlumber` moved that stream here.
pub fn intruders(inputs: &[SinkInput], sinks: &[(u32, String)], sink: &str) -> Vec<(u32, String)> {
    let Some(&(index, _)) = sinks.iter().find(|(_, n)| n == sink) else { return Vec::new() };
    inputs
        .iter()
        .filter(|s| s.sink == index)
        .filter_map(|s| {
            let target = s.props.get("target.object")?;
            (target != sink && sinks.iter().any(|(_, n)| n == target))
                .then(|| (s.index, target.clone()))
        })
        .collect()
}

/// Where one game stream goes, for `status` and the guard's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub stream: u32,
    /// Name of the sink it plays into (or its index if unknown).
    pub sink: String,
    pub on_session_sink: bool,
    pub pinned: bool,
    pub muted: bool,
}

impl std::fmt::Display for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "stream #{} -> {}", self.stream, self.sink)?;
        if !self.on_session_sink {
            write!(f, " (NOT the session's sink)")?;
        }
        if self.pinned {
            write!(f, ", pinned")?;
        } else {
            write!(f, ", not pinned")?;
        }
        if self.muted {
            write!(f, ", stream muted")?;
        }
        Ok(())
    }
}

/// Where each of `streams` goes, given the sinks by index and the session's sink name.
pub fn routes(streams: &[SinkInput], sinks: &[(u32, String)], session_sink: &str) -> Vec<Route> {
    streams
        .iter()
        .map(|s| {
            let name = sinks.iter().find(|(i, _)| *i == s.sink).map(|(_, n)| n.clone());
            Route {
                stream: s.index,
                on_session_sink: name.as_deref() == Some(session_sink),
                sink: name.unwrap_or_else(|| format!("sink #{}", s.sink)),
                pinned: s.pinned(),
                muted: s.mute,
            }
        })
        .collect()
}

/// The current routes of the game streams of `prefix`.
pub fn current_routes(prefix: &Path, session_sink: &str) -> Result<Vec<Route>> {
    Ok(routes(&game_streams(prefix)?, &audio::sinks()?, session_sink))
}

/// Brings a stream that went elsewhere back to `sink`; if it can't be moved, mutes it so it
/// is never heard on the desktop. Returns what was done.
pub fn bring_back(route: &Route, sink: &str) -> String {
    let index = route.stream.to_string();
    if audio::run(&["move-sink-input", &index, sink]).is_ok() {
        // A pinned stream ignores moves; check that it took.
        std::thread::sleep(std::time::Duration::from_millis(200));
        if let Ok(streams) = sink_inputs()
            && let Ok(sinks) = audio::sinks()
            && let Some(now) = routes(
                &streams.into_iter().filter(|s| s.index == route.stream).collect::<Vec<_>>(),
                &sinks,
                sink,
            )
            .first()
            && now.on_session_sink
        {
            return format!("moved stream #{index} from {} back to {sink}", route.sink);
        }
    }
    match audio::run(&["set-sink-input-mute", &index, "1"]) {
        Ok(()) => format!("stream #{index} stuck on {}: muted it", route.sink),
        Err(e) => format!("stream #{index} stuck on {} and could not be muted: {e:#}", route.sink),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "Sink Input #11166\n\
        \tDriver: PipeWire\n\
        \tSink: 11098\n\
        \tMute: no\n\
        \tVolume: mono: 65536 / 100% / 0.00 dB\n\
        \tProperties:\n\
        \t\tapplication.name = \"Maxis SimPark\"\n\
        \t\tapplication.process.id = \"3723863\"\n\
        \t\tnode.dont-reconnect = \"true\"\n\
        \t\tnode.dont-move = \"true\"\n\
        \t\tmodule-stream-restore.id = \"sink-input-by-application-name:Maxis SimPark\"\n\
        \n\
        Sink Input #2010\n\
        \tSink: 11037\n\
        \tMute: yes\n\
        \tProperties:\n\
        \t\tapplication.name = \"Firefox\"\n";

    #[test]
    fn parses_sink_inputs() {
        let all = parse_sink_inputs(LISTING);
        assert_eq!(all.len(), 2);
        let game = &all[0];
        assert_eq!((game.index, game.sink, game.mute), (11166, 11098, false));
        assert_eq!(game.pid(), Some(3_723_863));
        assert!(game.pinned());
        assert_eq!(
            game.props["module-stream-restore.id"],
            "sink-input-by-application-name:Maxis SimPark"
        );
        assert_eq!((all[1].index, all[1].sink, all[1].mute), (2010, 11037, true));
        assert!(!all[1].pinned());
        assert_eq!(all[1].pid(), None);
    }

    #[test]
    fn finds_other_sessions_streams_on_our_sink() {
        let listing = "Sink Input #1\n\tSink: 20\n\tProperties:\n\
                       \t\ttarget.object = \"simpark_ref_b\"\n\
                       Sink Input #2\n\tSink: 20\n\tProperties:\n\
                       \t\ttarget.object = \"simpark_ref_a\"\n\
                       Sink Input #3\n\tSink: 20\n\tProperties:\n\
                       \t\tapplication.name = \"KWin\"\n\
                       Sink Input #4\n\tSink: 20\n\tProperties:\n\
                       \t\ttarget.object = \"gone\"\n\
                       Sink Input #5\n\tSink: 30\n\tProperties:\n\
                       \t\ttarget.object = \"simpark_ref_a\"\n";
        let inputs = parse_sink_inputs(listing);
        let sinks = [(20, "simpark_ref_a".to_owned()), (30, "simpark_ref_b".to_owned())];
        assert_eq!(intruders(&inputs, &sinks, "simpark_ref_a"), [(1, "simpark_ref_b".to_owned())]);
        assert_eq!(intruders(&inputs, &sinks, "missing"), []);
    }

    #[test]
    fn routes_name_the_sink_and_flag_strays() {
        let all = parse_sink_inputs(LISTING);
        let sinks = [(11037, "hdmi".to_owned()), (11098, "simpark_ref_x".to_owned())];
        let r = routes(&all, &sinks, "simpark_ref_x");
        assert!(r[0].on_session_sink);
        assert_eq!(r[0].to_string(), "stream #11166 -> simpark_ref_x, pinned");
        assert!(!r[1].on_session_sink);
        assert_eq!(
            r[1].to_string(),
            "stream #2010 -> hdmi (NOT the session's sink), not pinned, stream muted"
        );
        let gone = routes(&all[..1], &[], "simpark_ref_x");
        assert_eq!(gone[0].sink, "sink #11098");
    }
}

//! The session's sound guard: a small background process (`ref-driver guard`, started by
//! `start`) that keeps the game's sound on its null sink while the session runs.
//!
//! It listens to `pactl subscribe` and also checks once a second. A game stream found on
//! another sink is moved back, or muted if it can't be moved, so it is never heard on the
//! desktop. A stream of another session that asked for its own sink but was moved onto this
//! one (an unpinned stream following the default) is moved back to the sink it asked for. If
//! the desktop's default sink became a reference sink while the default from before `start`
//! still exists, that default is set back. Every change is written to `logs/guard.log` with
//! its Unix time.
//!
//! The guard joins the session's process group, so `stop` ends it with the game. It also exits
//! by itself when the session's leader process is gone.

use std::fs::{File, OpenOptions};
use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::process::CommandExt as _;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context as _, Result};

use crate::audio;
use crate::paths::Layout;
use crate::session::{pid_alive, unix_millis};
use crate::streams;

/// How often the guard checks without an event.
const POLL: Duration = Duration::from_secs(1);

/// What the guard watches.
#[derive(Debug, Clone)]
pub struct Options {
    /// The session's sink.
    pub sink: String,
    /// The session's process group leader; the guard exits when it is gone.
    pub leader: u32,
    /// The desktop's default sink when the session started.
    pub default_before: Option<String>,
}

/// Starts the guard for a session of `layout` as a member of process group `opts.leader`.
pub fn spawn(layout: &Layout, opts: &Options) -> Result<()> {
    let exe = std::env::current_exe().context("locating ref-driver")?;
    let log = log_file(layout)?;
    let mut cmd = Command::new(exe);
    cmd.args(["guard", "--sink", &opts.sink, "--leader", &opts.leader.to_string()]);
    if let Some(d) = &opts.default_before {
        cmd.args(["--default-before", d]);
    }
    cmd.env("SIMPARK_REF", &layout.root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .process_group(i32::try_from(opts.leader)?);
    // The guard outlives us; `stop` ends it with the session's process group.
    drop(cmd.spawn().context("starting the sound guard")?);
    Ok(())
}

fn log_file(layout: &Layout) -> Result<File> {
    let path = layout.logs().join("guard.log");
    OpenOptions::new().create(true).append(true).open(&path).context(path.display().to_string())
}

/// Runs the guard until the session's leader is gone.
pub fn run(layout: &Layout, opts: &Options) -> Result<()> {
    let mut log = log_file(layout)?;
    let mut note = |text: &str| {
        // Nowhere to report a failed log write; keep guarding.
        let _unlogged = writeln!(log, "{} {text}", unix_millis());
    };
    note(&format!("guard: watching {} for pid {}", opts.sink, opts.leader));
    let (tx, rx) = mpsc::channel();
    let mut subscribe = subscribe(tx).ok();
    let prefix = layout.prefix();
    let mut last = String::new();
    while pid_alive(opts.leader) {
        let state = check(&prefix, opts, &mut note);
        if state != last {
            note(&format!("state: {state}"));
            last = state;
        }
        match rx.recv_timeout(POLL) {
            // Let a burst of events settle, then check once.
            Ok(()) => {
                std::thread::sleep(Duration::from_millis(50));
                while rx.try_recv().is_ok() {}
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // `pactl subscribe` ended (the sound server restarted?): poll only.
                std::thread::sleep(POLL);
            }
        }
    }
    note("guard: session ended");
    if let Some(child) = subscribe.as_mut() {
        end(child);
    }
    Ok(())
}

/// One check: fixes what it can and returns a one-line description of the routing.
fn check(prefix: &std::path::Path, opts: &Options, note: &mut dyn FnMut(&str)) -> String {
    let mut state = Vec::new();
    match streams::current_routes(prefix, &opts.sink) {
        Ok(routes) if routes.is_empty() => state.push("no game stream".to_owned()),
        Ok(routes) => {
            for route in routes {
                if route.on_session_sink || route.muted {
                    // A stray that is muted was dealt with already (or is silent anyway).
                    state.push(route.to_string());
                } else {
                    note(&format!("stray: {route}"));
                    note(&streams::bring_back(&route, &opts.sink));
                    state.push(format!("{route} (fixed)"));
                }
            }
        }
        Err(e) => state.push(format!("streams unknown ({e:#})")),
    }
    if let (Ok(inputs), Ok(sinks)) = (streams::sink_inputs(), audio::sinks()) {
        for (stream, target) in streams::intruders(&inputs, &sinks, &opts.sink) {
            let index = stream.to_string();
            let done = match audio::run(&["move-sink-input", &index, &target]) {
                Ok(()) => "moved it back",
                Err(_) => "could not move it",
            };
            note(&format!("stream #{stream} asked for {target} but plays here: {done}"));
        }
    }
    if let Some(before) = &opts.default_before {
        match audio::restore_default(before) {
            Ok(Some(taken)) => note(&format!("default sink was {taken}; set back to {before}")),
            Ok(None) => {}
            Err(e) => note(&format!("could not restore the default sink: {e:#}")),
        }
    }
    state.join("; ")
}

/// Kills and reaps a helper process. Best effort: it may have exited already.
pub fn end(child: &mut Child) {
    let _gone = child.kill();
    let _status = child.wait();
}

/// Starts `pactl subscribe` and a thread that sends `()` for every sink, sink-input or
/// server event.
fn subscribe(tx: mpsc::Sender<()>) -> Result<Child> {
    let mut child = audio::pactl()
        .arg("subscribe")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("running pactl subscribe")?;
    let stdout = child.stdout.take().context("pactl subscribe has no output")?;
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            let relevant = [" on sink-input ", " on sink ", " on server"]
                .iter()
                .any(|kind| line.contains(kind));
            if relevant && tx.send(()).is_err() {
                break;
            }
        }
    });
    Ok(child)
}

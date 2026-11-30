//! Starting and stopping the game, and remembering the running session between commands.

use std::fs::{self, File};
use std::io::Write as _;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail, ensure};

use crate::display::{self, GameWindow};
use crate::paths::Layout;
use crate::wine;
use crate::{audio, guard};

/// Where the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Inside `gamescope --backend headless`: its own Xwayland, nothing on the desktop.
    Headless,
    /// Directly on the desktop's X display (`$DISPLAY`). Fallback only.
    Desktop,
}

/// A running session, as saved in the session file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub mode: Mode,
    /// Process group leader: gamescope (headless) or wine (desktop).
    pub pid: u32,
    pub display: String,
    /// The null sink module the game's sound goes to, if one was loaded.
    pub pulse_module: Option<u32>,
    /// That sink's name (per install root), if one was loaded.
    pub sink: Option<String>,
    /// The desktop's default sink when the session started.
    pub default_sink: Option<String>,
}

impl Session {
    fn to_text(&self) -> String {
        let mode = match self.mode {
            Mode::Headless => "headless",
            Mode::Desktop => "desktop",
        };
        let module = self.pulse_module.map_or_else(String::new, |m| format!("pulse_module={m}\n"));
        let sink = self.sink.as_ref().map_or_else(String::new, |s| format!("sink={s}\n"));
        let default =
            self.default_sink.as_ref().map_or_else(String::new, |s| format!("default_sink={s}\n"));
        format!("mode={mode}\npid={}\ndisplay={}\n{module}{sink}{default}", self.pid, self.display)
    }

    fn parse(text: &str) -> Result<Self> {
        let optional =
            |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
        let field =
            |key: &str| optional(key).with_context(|| format!("session file lacks '{key}'"));
        let mode = match field("mode")? {
            "headless" => Mode::Headless,
            "desktop" => Mode::Desktop,
            other => bail!("unknown session mode '{other}'"),
        };
        Ok(Self {
            mode,
            pid: field("pid")?.parse()?,
            display: field("display")?.to_owned(),
            pulse_module: optional("pulse_module").map(str::parse).transpose()?,
            sink: optional("sink").map(str::to_owned),
            default_sink: optional("default_sink").map(str::to_owned),
        })
    }

    /// The saved session, if any.
    pub fn load(layout: &Layout) -> Result<Option<Self>> {
        match fs::read_to_string(layout.session_file()) {
            Ok(text) => Ok(Some(Self::parse(&text)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// The saved session, or an error telling the user to start one.
    pub fn require(layout: &Layout) -> Result<Self> {
        Self::load(layout)?.context("no session running; use `ref-driver start`")
    }

    /// Whether the session's leader process still exists.
    pub fn alive(&self) -> bool {
        pid_alive(self.pid)
    }

    /// Connects to the game window.
    pub fn window(&self) -> Result<GameWindow> {
        GameWindow::find(&self.display)
    }
}

/// Options for [`start`].
#[derive(Debug)]
pub struct StartOptions {
    pub mode: Mode,
    /// Size of gamescope's virtual screen (headless only). Larger than 640×480 so the
    /// window's frame can't push the game surface off-screen.
    pub screen: (u16, u16),
    pub timeout: Duration,
    /// Play sound on the default output instead of a silent null sink.
    pub sound: bool,
}

/// Starts the game and waits until its window is visible.
pub fn start(layout: &Layout, opts: &StartOptions) -> Result<Session> {
    if let Some(old) = Session::load(layout)?
        && old.alive()
    {
        bail!("a session is already running (pid {}); `ref-driver stop` first", old.pid);
    }
    let game = layout.game();
    ensure!(game.join("SIMPARK.EXE").is_file(), "no reference install; run `ref-driver setup`");
    if opts.mode == Mode::Desktop {
        // The desktop is shared: a second game window there would be indistinguishable.
        let display = std::env::var("DISPLAY").context("DISPLAY is not set")?;
        ensure!(
            GameWindow::find(&display).is_err(),
            "a SimPark window is already on {display}; only one desktop session at a time"
        );
    }
    fs::create_dir_all(layout.logs())?;
    let mut log = File::create(layout.logs().join("session.log"))?;

    let sink = layout.sink_name();
    let default_sink = audio::default_sink();
    let pulse_module = if opts.sound {
        None
    } else {
        match audio::load_null_sink(&sink) {
            Ok(m) => Some(m),
            Err(e) => {
                writeln!(log, "ref-driver: no null sink ({e:#}); sound is audible")?;
                None
            }
        }
    };
    let sink = pulse_module.map(|_| sink);
    if sink.is_some()
        && let Some(before) = &default_sink
    {
        // Give the sound server a moment to pick a default, then undo it if it took ours.
        sleep(Duration::from_millis(300));
        if let Some(taken) = audio::restore_default(before)? {
            writeln!(log, "ref-driver: default sink became {taken}; set back to {before}")?;
        }
    }

    let mut cmd = match opts.mode {
        Mode::Headless => {
            let mut c = Command::new("gamescope");
            let (w, h) = (opts.screen.0.to_string(), opts.screen.1.to_string());
            c.args(["--backend", "headless", "-W", &w, "-H", &h, "-w", &w, "-h", &h, "--"]);
            c.arg("wine");
            c
        }
        Mode::Desktop => Command::new("wine"),
    };
    cmd.arg("SIMPARK.EXE")
        .current_dir(&game)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log.try_clone()?)
        .process_group(0);
    wine::configure(&mut cmd, layout);
    if let Some(sink) = &sink {
        cmd.env("PULSE_SINK", sink).env("PULSE_PROP", audio::STREAM_PROPERTIES);
    }
    let child = cmd.spawn().context("spawning the game (is gamescope/wine installed?)")?;
    let pid = child.id();
    // The child is a group leader that outlives us; `stop` reaps it by process group.
    drop(child);
    if let Some(sink) = &sink {
        let guard = guard::Options {
            sink: sink.clone(),
            leader: pid,
            default_before: default_sink.clone(),
        };
        if let Err(e) = guard::spawn(layout, &guard) {
            writeln!(log, "ref-driver: no sound guard ({e:#})")?;
        }
    }

    let deadline = Instant::now() + opts.timeout;
    let display = match opts.mode {
        Mode::Desktop => std::env::var("DISPLAY").context("DISPLAY is not set")?,
        Mode::Headless => loop {
            if let Some(d) = display::find_gamescope_display(pid)? {
                break d;
            }
            if Instant::now() > deadline || !pid_alive(pid) {
                let _ = signal_group(pid, "TERM");
                let _ = sink.as_deref().map(audio::unload_sink);
                bail!("gamescope did not come up; see {}", layout.logs().display());
            }
            sleep(Duration::from_millis(200));
        },
    };
    let session = Session { mode: opts.mode, pid, display, pulse_module, sink, default_sink };
    fs::write(layout.session_file(), session.to_text())?;
    loop {
        if session.window().is_ok() {
            return Ok(session);
        }
        if Instant::now() > deadline || !session.alive() {
            bail!("the game window did not appear; see {}", layout.logs().display());
        }
        sleep(Duration::from_millis(250));
    }
}

/// Stops the session (if any) and every Wine process in the reference prefix.
pub fn stop(layout: &Layout) -> Result<()> {
    let session = Session::load(layout)?;
    // End a background recording cleanly before its sink goes away. Best effort: the group
    // kill below ends it anyway, and its file is valid either way.
    let _stopped = crate::record::stop_background(layout);
    if let Some(s) = &session {
        let _ = signal_group(s.pid, "TERM");
    }
    // A non-zero status just means no server was running.
    let _ = wine::wineserver(layout, "-k")?;
    if let Some(s) = &session {
        let deadline = Instant::now() + Duration::from_secs(10);
        while s.alive() && Instant::now() < deadline {
            sleep(Duration::from_millis(100));
        }
        if s.alive() {
            let _ = signal_group(s.pid, "KILL");
        }
        if s.sink.is_none() {
            // A session started before sinks were per root: its module is all we know.
            let _ = s.pulse_module.map(audio::unload);
        }
    }
    // This root's sink only, also when the session file was lost.
    audio::unload_sink(&layout.sink_name());
    match fs::remove_file(layout.session_file()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Whether process `pid` exists.
pub fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Milliseconds since the Unix epoch.
pub fn unix_millis() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Sends `signal` to process group `pid`. Best effort: false if the group was already gone.
fn signal_group(pid: u32, signal: &str) -> bool {
    Command::new("kill")
        .args([format!("-{signal}"), "--".to_owned(), format!("-{pid}")])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_round_trip() {
        let mut s = Session {
            mode: Mode::Headless,
            pid: 42,
            display: ":3".to_owned(),
            pulse_module: None,
            sink: None,
            default_sink: None,
        };
        assert_eq!(Session::parse(&s.to_text()).unwrap(), s);
        s.pulse_module = Some(536_870_916);
        s.sink = Some("simpark_ref_x_0123abcd".to_owned());
        s.default_sink = Some("alsa_output.pci-0000_04_00.1.hdmi-stereo".to_owned());
        assert_eq!(Session::parse(&s.to_text()).unwrap(), s);
        Session::parse("mode=other\npid=1\ndisplay=:0").unwrap_err();
    }
}

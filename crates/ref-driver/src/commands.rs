//! The longer command bodies of `ref-driver`, and the action log.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use ref_driver::display::GameWindow;
use ref_driver::image::Rgb;
use ref_driver::input::Button;
use ref_driver::menu::{self, Step};
use ref_driver::paths::Layout;
use ref_driver::session::{Session, unix_millis};
use ref_driver::{audio, capture, record, streams};

/// Header of `logs/actions.log`.
const ACTIONS_HEADER: &str = "# start_unix_ms\tend_unix_ms\tresult\tcommand";

/// Starts a fresh `logs/actions.log` (at `start`).
pub fn new_action_log(layout: &Layout) -> Result<()> {
    fs::create_dir_all(layout.logs())?;
    fs::write(layout.actions_log(), format!("{ACTIONS_HEADER}\n"))?;
    Ok(())
}

/// Appends one line to `logs/actions.log`.
fn append_action(layout: &Layout, line: &str) -> Result<()> {
    let path = layout.actions_log();
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(file, "{line}")?;
    Ok(())
}

/// Logs this command (its arguments as given) with its start and end time.
pub fn log_action(layout: &Layout, start: u128, end: u128, ok: bool) -> Result<()> {
    let args: Vec<String> = std::env::args()
        .skip(1)
        .map(|a| if a.contains(char::is_whitespace) { format!("'{a}'") } else { a })
        .collect();
    let result = if ok { "ok" } else { "failed" };
    append_action(layout, &format!("{start}\t{end}\t{result}\t{}", args.join(" ")))
}

/// `status`: the session, its window, where its sound goes and where the focus is.
pub fn status(layout: &Layout, out: &mut dyn Write) -> Result<()> {
    let s = match Session::load(layout)? {
        None => return Ok(writeln!(out, "stopped")?),
        Some(s) if !s.alive() => {
            return Ok(writeln!(out, "dead session (pid {}); run stop", s.pid)?);
        }
        Some(s) => s,
    };
    writeln!(out, "running: {:?}, pid {}, display {}", s.mode, s.pid, s.display)?;
    let win = s.window();
    match &win {
        Ok(w) => writeln!(
            out,
            "window: {:#x} at {:?} size {}x{}",
            w.window, w.origin, w.width, w.height
        )?,
        Err(e) => writeln!(out, "window: none ({e})")?,
    }
    match &s.sink {
        None => writeln!(out, "sink: none (sound goes to the default output)")?,
        Some(sink) => {
            let mute = match audio::sink_muted(sink) {
                Some(true) => "MUTED",
                Some(false) => "unmuted",
                None => "NOT LOADED",
            };
            writeln!(out, "sink: {sink} ({mute})")?;
            match streams::current_routes(&layout.prefix(), sink) {
                Ok(routes) if routes.is_empty() => writeln!(out, "sound: no game stream")?,
                Ok(routes) => {
                    for r in routes {
                        writeln!(out, "sound: {r}")?;
                    }
                }
                Err(e) => writeln!(out, "sound: unknown ({e:#})")?,
            }
        }
    }
    let now = audio::default_sink().unwrap_or_else(|| "unknown".to_owned());
    match &s.default_sink {
        Some(before) if *before == now => writeln!(out, "default sink: {now} (as at start)")?,
        Some(before) => writeln!(out, "default sink: {now} (CHANGED; was {before} at start)")?,
        None => writeln!(out, "default sink: {now}")?,
    }
    if let Ok(w) = &win {
        writeln!(out, "focus: {}", w.focus()?)?;
    }
    Ok(())
}

/// The options of `record`.
#[derive(Debug)]
pub struct RecordArgs {
    pub duration: Option<f64>,
    pub path: Option<PathBuf>,
    pub rate: u32,
    pub channels: u16,
    pub stop_file: Option<PathBuf>,
}

impl RecordArgs {
    fn path(&self, layout: &Layout) -> PathBuf {
        self.path.clone().unwrap_or_else(|| {
            layout.root.join("recordings").join(format!("{}.wav", unix_millis()))
        })
    }
}

/// `record` in the foreground.
pub fn record(layout: &Layout, args: &RecordArgs, out: &mut dyn Write) -> Result<()> {
    let (_, sink) = record::session_sink(layout)?;
    let opts = record::Options {
        out: args.path(layout),
        rate: args.rate,
        channels: args.channels,
        duration: args.duration.map(|d| seconds(d, "--duration")).transpose()?,
        stop_file: args.stop_file.clone(),
    };
    let summary = record::run(&sink, &opts, out)?;
    let line = format!(
        "{}\t-\tnote\trecording {} starts (sample 0)",
        summary.start_unix_ms,
        opts.out.display()
    );
    append_action(layout, &line)?;
    writeln!(
        out,
        "recorded {:.2} s to {}, peak {} ({:.1} dBFS)",
        summary.frames as f64 / f64::from(args.rate),
        opts.out.display(),
        summary.peak,
        summary.peak_dbfs()
    )?;
    Ok(())
}

/// `record --background`.
pub fn record_background(layout: &Layout, args: &RecordArgs, out: &mut dyn Write) -> Result<()> {
    let path = args.path(layout);
    let mut pass = vec![format!("--rate={}", args.rate), format!("--channels={}", args.channels)];
    if let Some(d) = args.duration {
        pass.push(format!("--duration={d}"));
    }
    let pid = record::start_background(layout, &path, &pass)?;
    writeln!(out, "recording in the background to {} (pid {pid})", path.display())?;
    Ok(())
}

/// `record --stop`.
pub fn record_stop(layout: &Layout, out: &mut dyn Write) -> Result<()> {
    match record::stop_background(layout)? {
        None => writeln!(out, "no background recording")?,
        Some(path) => {
            let log = fs::read_to_string(layout.logs().join("record.log")).unwrap_or_default();
            for line in log.lines() {
                writeln!(out, "{line}")?;
            }
            writeln!(out, "stopped {}", path.display())?;
        }
    }
    Ok(())
}

/// Polls the screen until it stays unchanged for `quiet`. False if `timeout` passes first.
pub fn settle(win: &GameWindow, quiet: Duration, timeout: Duration) -> Result<bool> {
    let start = Instant::now();
    let mut last = capture::game_area(win)?;
    let mut since = Instant::now();
    while start.elapsed() < timeout {
        sleep(Duration::from_millis(100));
        let now = capture::game_area(win)?;
        if now == last {
            if since.elapsed() >= quiet {
                return Ok(true);
            }
        } else {
            last = now;
            since = Instant::now();
        }
    }
    Ok(false)
}

/// The saved screenshot `image`, or the live game screen.
pub fn screen(layout: &Layout, image: Option<PathBuf>) -> Result<Rgb> {
    match image {
        Some(p) => Rgb::load_png(&p),
        None => capture::game_area(&Session::require(layout)?.window()?),
    }
}

/// `s` seconds as a duration, or an error naming the option.
pub fn seconds(s: f64, what: &str) -> Result<Duration> {
    Duration::try_from_secs_f64(s).with_context(|| format!("bad {what}: {s}"))
}

/// Runs a click plan of [`menu`] on the game window.
pub fn run_plan(win: &GameWindow, plan: &[Step]) -> Result<()> {
    for step in plan {
        match step {
            Step::Click(x, y) => win.click(*x, *y, Button::Left, 1, Duration::ZERO)?,
            Step::Move(x, y) => win.move_to(*x, *y)?,
            Step::Type(text) => win.type_text(text)?,
            Step::Key(chord) => win.key(chord)?,
            Step::Wait(d) => sleep(*d),
        }
    }
    Ok(())
}

/// `save`: Park > Save… as `name`; waits until the file is written and returns its path
/// (or the copy's, with `copy_to`).
pub fn save(
    layout: &Layout,
    name: &str,
    at: menu::Computer,
    copy_to: Option<&std::path::Path>,
) -> Result<PathBuf> {
    let path = menu::save_path(layout, name);
    anyhow::ensure!(
        !path.exists(),
        "{} exists; the game would ask to replace it",
        path.display()
    );
    let plan = menu::save_plan(name, at)?;
    run_plan(&Session::require(layout)?.window()?, &plan)?;
    let deadline = Instant::now() + Duration::from_secs(10);
    // The game writes the file in one go; wait until its size stops changing.
    let mut last = None;
    loop {
        let size = fs::metadata(&path).ok().map(|m| m.len());
        if size.is_some() && size == last {
            break;
        }
        anyhow::ensure!(Instant::now() < deadline, "{} was not written", path.display());
        last = size;
        sleep(Duration::from_millis(300));
    }
    let Some(dir) = copy_to else { return Ok(path) };
    fs::create_dir_all(dir)?;
    let copy = dir.join(path.file_name().context("save path has no file name")?);
    fs::copy(&path, &copy).with_context(|| format!("copying to {}", copy.display()))?;
    Ok(copy)
}

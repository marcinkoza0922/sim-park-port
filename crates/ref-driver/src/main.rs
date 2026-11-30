//! `ref-driver`: set up, run and drive the original SimPark for observation.

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use park_formats::game_dir::GameDir;
use ref_driver::font::Font;
use ref_driver::image::Rgb;
use ref_driver::input::Button;
use ref_driver::paths::Layout;
use ref_driver::session::{self, Mode, Session, StartOptions};
use ref_driver::{capture, readout, sample, setup};

#[derive(Debug, Parser)]
#[command(about, version)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ButtonArg {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Create or refresh the reference install (`$SIMPARK_REF`, default `~/simpark-reference`).
    Setup {
        /// The player's game files [default: `$SIMPARK_DIR`, then `./SIMPARK`]
        #[arg(long)]
        game_dir: Option<PathBuf>,
        /// Display patcher script [default: ~/simpark-research/display-patch/patch_simpark.py]
        #[arg(long)]
        patcher: Option<PathBuf>,
        /// Overwrite the INI (and with it the game's saved options)
        #[arg(long)]
        reset_ini: bool,
    },
    /// Start the game and wait for its window.
    Start {
        /// Run on the real desktop ($DISPLAY) instead of a headless gamescope
        #[arg(long)]
        desktop: bool,
        /// Seconds to wait for the window
        #[arg(long, default_value_t = 60)]
        timeout: u64,
        /// Play sound on the default output (default: a silent null sink)
        #[arg(long)]
        sound: bool,
    },
    /// Stop the game and every Wine process in the reference prefix.
    Stop,
    /// Show whether a session runs, and where the game window is.
    Status,
    /// Save the 640×480 game screen as PNG [default: shots/<unix time>.png].
    Shot {
        out: Option<PathBuf>,
        /// Draw the mouse pointer into the picture
        #[arg(long)]
        cursor: bool,
    },
    /// Click at game coordinates.
    Click {
        x: u16,
        y: u16,
        #[arg(long, value_enum, default_value_t = ButtonArg::Left)]
        button: ButtonArg,
        /// Number of clicks (2 = double click)
        #[arg(long, default_value_t = 1)]
        count: u8,
        /// Keep the button down this many milliseconds
        #[arg(long, default_value_t = 0)]
        hold: u64,
    },
    /// Move the pointer to game coordinates.
    Move { x: u16, y: u16 },
    /// Drag with the left button from (x1, y1) to (x2, y2).
    Drag { x1: u16, y1: u16, x2: u16, y2: u16 },
    /// Press key chords in turn, e.g. `Return`, `Escape`, `a`, `ctrl+s`.
    Key {
        #[arg(required = true)]
        chords: Vec<String>,
    },
    /// Type ASCII text.
    Type { text: String },
    /// Read the date and money from the park view (screen, or a saved PNG).
    Read {
        /// Read this screenshot instead of the live screen
        #[arg(long)]
        image: Option<PathBuf>,
    },
    /// Learn glyph templates from a park-view screen whose date and money texts you know.
    Learn {
        /// Learn from this screenshot instead of the live screen
        #[arg(long)]
        image: Option<PathBuf>,
        /// The date as shown, e.g. "May '00"
        #[arg(long)]
        date: Option<String>,
        /// The money as shown, e.g. "$10,000"
        #[arg(long)]
        money: Option<String>,
        /// Learn from a list of `screenshot|date|money` lines instead (paths relative to it)
        #[arg(long, conflicts_with_all = ["image", "date", "money"])]
        labels: Option<PathBuf>,
    },
    /// For long runs: a screenshot plus the date and money every `--every` seconds, logged as
    /// CSV to `<out>/samples.csv` [default out: samples/<unix ms>/].
    Sample {
        /// Seconds between samples
        #[arg(long, default_value_t = 15.0)]
        every: f64,
        /// Stop after this many samples
        #[arg(long)]
        count: Option<u64>,
        /// Stop after this many seconds [default: run until the game exits or Ctrl+C]
        #[arg(long)]
        duration: Option<f64>,
        /// Keep every screenshot as <out>/NNNNNN.png (default: log only)
        #[arg(long)]
        shots: bool,
        /// Output directory
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Wait a number of milliseconds (handy in scripts).
    Sleep { ms: u64 },
    /// Wait until the screen stops changing for `quiet` ms (or `timeout` ms passes).
    Settle {
        #[arg(long, default_value_t = 500)]
        quiet: u64,
        #[arg(long, default_value_t = 10_000)]
        timeout: u64,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let layout = Layout::from_env()?;
    let mut out = io::stdout().lock();
    match cli.command {
        Cmd::Setup { game_dir, patcher, reset_ini } => {
            let source = GameDir::locate(game_dir.as_deref())?;
            let patcher = match patcher {
                Some(p) => p,
                None => default_patcher()?,
            };
            let opts = setup::Options { source, patcher, reset_ini };
            setup::run(&layout, &opts, &mut out)?;
        }
        Cmd::Start { desktop, timeout, sound } => {
            let mode = if desktop { Mode::Desktop } else { Mode::Headless };
            let timeout = Duration::from_secs(timeout);
            let opts = StartOptions { mode, screen: (800, 600), timeout, sound };
            let s = session::start(&layout, &opts)?;
            writeln!(out, "started: pid {} on {}", s.pid, s.display)?;
        }
        Cmd::Stop => session::stop(&layout)?,
        Cmd::Status => match Session::load(&layout)? {
            None => writeln!(out, "stopped")?,
            Some(s) if !s.alive() => writeln!(out, "dead session (pid {}); run stop", s.pid)?,
            Some(s) => {
                write!(out, "running: {:?}, pid {}, display {}", s.mode, s.pid, s.display)?;
                write!(out, ", sink {}", s.sink.as_deref().unwrap_or("none"))?;
                match s.window() {
                    Ok(w) => writeln!(
                        out,
                        ", window {:#x} at {:?} size {}x{}",
                        w.window, w.origin, w.width, w.height
                    )?,
                    Err(e) => writeln!(out, ", no window: {e}")?,
                }
            }
        },
        Cmd::Shot { out: path, cursor } => {
            let path = match path {
                Some(p) => p,
                None => layout.shots().join(format!("{}.png", unix_millis())),
            };
            let win = Session::require(&layout)?.window()?;
            let mut img = capture::game_area(&win)?;
            if cursor {
                capture::draw_cursor(&win, &mut img)?;
            }
            img.save_png(&path)?;
            writeln!(out, "{}", path.display())?;
        }
        Cmd::Click { x, y, button, count, hold } => {
            let button = match button {
                ButtonArg::Left => Button::Left,
                ButtonArg::Middle => Button::Middle,
                ButtonArg::Right => Button::Right,
            };
            let hold = Duration::from_millis(hold);
            Session::require(&layout)?.window()?.click(x, y, button, count, hold)?;
        }
        Cmd::Move { x, y } => Session::require(&layout)?.window()?.move_to(x, y)?,
        Cmd::Drag { x1, y1, x2, y2 } => {
            Session::require(&layout)?.window()?.drag((x1, y1), (x2, y2), Button::Left)?;
        }
        Cmd::Key { chords } => {
            let win = Session::require(&layout)?.window()?;
            for chord in &chords {
                win.key(chord)?;
            }
        }
        Cmd::Type { text } => Session::require(&layout)?.window()?.type_text(&text)?,
        Cmd::Read { image } => {
            let font = Font::load(&layout.font())?;
            ensure!(
                !font.glyphs.is_empty(),
                "no glyphs in {}; see `learn`",
                layout.font().display()
            );
            let r = readout::read(&screen(&layout, image)?, &font);
            writeln!(out, "date: {}", r.raw_date)?;
            match r.money {
                Some(m) => writeln!(out, "money: {m}")?,
                None => writeln!(out, "money: ? ({})", r.raw_money)?,
            }
        }
        Cmd::Learn { image, date, money, labels } => {
            let mut font = Font::load(&layout.font())?;
            let added = if let Some(list) = labels {
                readout::learn_list(&mut font, &list)?
            } else {
                let img = screen(&layout, image)?;
                readout::learn(&mut font, &img, date.as_deref(), money.as_deref())?
            };
            font.save(&layout.font())?;
            writeln!(
                out,
                "{added} new glyphs, {} in {}",
                font.glyphs.len(),
                layout.font().display()
            )?;
        }
        Cmd::Sample { every, count, duration, shots, out: dir } => {
            let seconds = |s: f64, what: &str| {
                Duration::try_from_secs_f64(s).with_context(|| format!("bad {what}: {s}"))
            };
            let session = Session::require(&layout)?;
            let font = Font::load(&layout.font())?;
            let mut err = io::stderr().lock();
            if font.glyphs.is_empty() {
                let path = layout.font();
                writeln!(err, "no glyphs in {}; dates and money stay empty", path.display())?;
            }
            let opts = sample::Options {
                interval: seconds(every, "--every")?,
                count,
                duration: duration.map(|d| seconds(d, "--duration")).transpose()?,
                out: dir.unwrap_or_else(|| layout.samples().join(unix_millis().to_string())),
                keep_shots: shots,
            };
            let (rows, end) = sample::run(&session, &font, &opts, &mut out)?;
            let log = opts.out.join("samples.csv");
            writeln!(err, "{rows} samples in {} ({end:?})", log.display())?;
        }
        Cmd::Sleep { ms } => sleep(Duration::from_millis(ms)),
        Cmd::Settle { quiet, timeout } => {
            let win = Session::require(&layout)?.window()?;
            let settled =
                settle(&win, Duration::from_millis(quiet), Duration::from_millis(timeout))?;
            writeln!(out, "{}", if settled { "settled" } else { "still changing" })?;
        }
    }
    Ok(())
}

/// Polls the screen until it stays unchanged for `quiet`. False if `timeout` passes first.
fn settle(
    win: &ref_driver::display::GameWindow,
    quiet: Duration,
    timeout: Duration,
) -> Result<bool> {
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
fn screen(layout: &Layout, image: Option<PathBuf>) -> Result<Rgb> {
    match image {
        Some(p) => Rgb::load_png(&p),
        None => capture::game_area(&Session::require(layout)?.window()?),
    }
}

fn default_patcher() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME is not set; pass --patcher")?;
    Ok(PathBuf::from(home).join("simpark-research/display-patch/patch_simpark.py"))
}

fn unix_millis() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

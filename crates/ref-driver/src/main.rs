//! `ref-driver`: set up, run and drive the original SimPark for observation.

mod cli;
mod commands;

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context as _, Result, ensure};
use clap::Parser as _;
use park_formats::game_dir::GameDir;
use ref_driver::font::Font;
use ref_driver::input::{Button, Drag};
use ref_driver::paths::Layout;
use ref_driver::session::{self, Mode, Session, StartOptions, unix_millis};
use ref_driver::{burst, guard, menu, origin, readout, sample, setup};

use crate::cli::{ButtonArg, Cli, Cmd};
use crate::commands::{screen, seconds};

fn main() -> Result<()> {
    let cli = Cli::parse();
    let layout = Layout::from_env()?;
    let started = unix_millis();
    let action = cli.command.is_action();
    let result = run(cli.command, &layout);
    if action {
        // Best effort: a missing log directory (no install yet) is not worth an error.
        let _unlogged = commands::log_action(&layout, started, unix_millis(), result.is_ok());
    }
    result
}

fn button(b: ButtonArg) -> Button {
    match b {
        ButtonArg::Left => Button::Left,
        ButtonArg::Middle => Button::Middle,
        ButtonArg::Right => Button::Right,
    }
}

fn run(command: Cmd, layout: &Layout) -> Result<()> {
    let mut out = io::stdout().lock();
    match command {
        Cmd::Setup { game_dir, patcher, reset_ini } => {
            let source = GameDir::locate(game_dir.as_deref())?;
            let patcher = match patcher {
                Some(p) => p,
                None => default_patcher()?,
            };
            let opts = setup::Options { source, patcher, reset_ini };
            setup::run(layout, &opts, &mut out)?;
        }
        Cmd::Start { desktop, timeout, sound } => {
            let mode = if desktop { Mode::Desktop } else { Mode::Headless };
            let timeout = Duration::from_secs(timeout);
            let opts = StartOptions { mode, screen: (800, 600), timeout, sound };
            commands::new_action_log(layout)?;
            let s = session::start(layout, &opts)?;
            writeln!(out, "started: pid {} on {}", s.pid, s.display)?;
        }
        Cmd::Stop => session::stop(layout)?,
        Cmd::Status => commands::status(layout, &mut out)?,
        Cmd::Shot { out: path, cursor } => {
            let path = match path {
                Some(p) => p,
                None => layout.shots().join(format!("{}.png", unix_millis())),
            };
            let win = Session::require(layout)?.window()?;
            let mut img = ref_driver::capture::game_area(&win)?;
            if cursor {
                ref_driver::capture::draw_cursor(&win, &mut img)?;
            }
            img.save_png(&path)?;
            writeln!(out, "{}", path.display())?;
        }
        Cmd::Burst { count, fps, interval, cursor, out: dir } => {
            let interval = if let Some(ms) = interval {
                Duration::from_millis(ms)
            } else {
                ensure!(fps > 0.0, "--fps must be positive");
                seconds(1.0 / fps, "--fps")?
            };
            let dir =
                dir.unwrap_or_else(|| layout.root.join("bursts").join(unix_millis().to_string()));
            let opts = burst::Options { count, interval, out: dir, cursor };
            let csv = burst::run(&Session::require(layout)?.window()?, &opts)?;
            writeln!(out, "{}", csv.display())?;
        }
        Cmd::Click { x, y, button: b, count, hold } => {
            let hold = Duration::from_millis(hold);
            Session::require(layout)?.window()?.click(x, y, button(b), count, hold)?;
        }
        Cmd::Move { x, y } => Session::require(layout)?.window()?.move_to(x, y)?,
        Cmd::Drag { x1, y1, x2, y2, step, delay, button: b } => {
            let opts = Drag { button: button(b), step, delay: Duration::from_millis(delay) };
            Session::require(layout)?.window()?.drag((x1, y1), (x2, y2), &opts)?;
        }
        Cmd::Key { chords } => {
            let win = Session::require(layout)?.window()?;
            for chord in &chords {
                win.key(chord)?;
            }
        }
        Cmd::Type { text } => Session::require(layout)?.window()?.type_text(&text)?,
        Cmd::FocusOut => {
            let win = Session::require(layout)?.window()?;
            win.focus_out()?;
            writeln!(out, "focus: {}", win.focus()?)?;
        }
        Cmd::FocusIn => {
            let win = Session::require(layout)?.window()?;
            win.focus_in()?;
            writeln!(out, "focus: {}", win.focus()?)?;
        }
        Cmd::Record { duration, out: path, rate, channels, background, stop, stop_file } => {
            let opts = commands::RecordArgs { duration, path, rate, channels, stop_file };
            if stop {
                commands::record_stop(layout, &mut out)?;
            } else if background {
                commands::record_background(layout, &opts, &mut out)?;
            } else {
                commands::record(layout, &opts, &mut out)?;
            }
        }
        Cmd::Read { image } => {
            let font = Font::load(&layout.font())?;
            ensure!(
                !font.glyphs.is_empty(),
                "no glyphs in {}; see `learn`",
                layout.font().display()
            );
            let r = readout::read(&screen(layout, image)?, &font);
            writeln!(out, "date: {}", r.raw_date)?;
            match r.money {
                Some(m) => writeln!(out, "money: {m}")?,
                None => writeln!(out, "money: ? ({})", r.raw_money)?,
            }
        }
        Cmd::Origin { image, map_size } => {
            let img = screen(layout, image)?;
            let (left, top, right, bottom) =
                origin::find_rect(&img).context("no magenta rectangle: is the park map open?")?;
            let (ox, oy) = origin::origin(left, top, map_size);
            writeln!(out, "rectangle: ({left}, {top})-({right}, {bottom})")?;
            match origin::origin_tile(left, top, map_size) {
                Some((tx, ty)) => writeln!(out, "origin: ({tx}, {ty})")?,
                None => writeln!(out, "origin: about ({ox:.1}, {oy:.1}), off by one somewhere")?,
            }
        }
        Cmd::Learn { image, date, money, labels } => {
            let mut font = Font::load(&layout.font())?;
            let added = if let Some(list) = labels {
                readout::learn_list(&mut font, &list)?
            } else {
                let img = screen(layout, image)?;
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
        Cmd::Sample { every, count, duration, shots, regions, changed_shots, out: dir } => {
            let session = Session::require(layout)?;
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
                shots: if changed_shots {
                    sample::Shots::Changed
                } else if shots {
                    sample::Shots::All
                } else {
                    sample::Shots::None
                },
                regions,
            };
            let (rows, end) = sample::run(&session, &font, &opts, &mut out)?;
            let log = opts.out.join("samples.csv");
            writeln!(err, "{rows} samples in {} ({end:?})", log.display())?;
        }
        Cmd::Save { name, in_computer, stay, copy_to } => {
            let at = menu::Computer { in_computer, stay };
            let path = commands::save(layout, &name, at, copy_to.as_deref())?;
            writeln!(out, "{}", path.display())?;
        }
        Cmd::Menu { item, in_computer, stay } => {
            let plan = menu::menu_plan(&item, menu::Computer { in_computer, stay })?;
            commands::run_plan(&Session::require(layout)?.window()?, &plan)?;
        }
        Cmd::Sleep { ms } => sleep(Duration::from_millis(ms)),
        Cmd::Settle { quiet, timeout } => {
            let win = Session::require(layout)?.window()?;
            let settled = commands::settle(
                &win,
                Duration::from_millis(quiet),
                Duration::from_millis(timeout),
            )?;
            writeln!(out, "{}", if settled { "settled" } else { "still changing" })?;
        }
        Cmd::Guard { sink, leader, default_before } => {
            guard::run(layout, &guard::Options { sink, leader, default_before })?;
        }
    }
    Ok(())
}

fn default_patcher() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME is not set; pass --patcher")?;
    Ok(PathBuf::from(home).join("simpark-research/display-patch/patch_simpark.py"))
}

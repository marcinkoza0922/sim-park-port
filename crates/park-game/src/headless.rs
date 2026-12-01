//! Running the shell without a window: scripted input, frames written to PNG. Tests use it,
//! and so does `park-game --script`, to compare screens with the original under `ref-driver`.
//!
//! Script lines (`#` starts a comment), the same verbs as `ref-driver`:
//!
//! | Line | Does |
//! |---|---|
//! | `sleep MS` | runs the shell for MS milliseconds |
//! | `move X Y` | moves the pointer |
//! | `click X Y [hold MS]` | move, 40 ms, press, hold (default 40 ms), release, 40 ms: 120 ms in all by default |
//! | `drag X0 Y0 X1 Y1` | press at the start, move in 8 px steps, release at the end |
//! | `key NAME` | `Return`, `BackSpace`, `Escape`, `ctrl+v` or one character |
//! | `type TEXT` | types the rest of the line |
//! | `shot FILE` | writes the frame as PNG (relative to the output directory) |
//! | `expect SCREEN` | fails unless the screen is `SCREEN` (e.g. `park`, `main-menu`) |
//! | `trace [LABEL]` | adds a [trace line](Headless::trace_line) to [`Headless::trace`] |
//! | `focus out` / `focus in` | the window loses or regains activation (the park view's frames stop meanwhile) |
//!
//! Each input is followed by 40 ms of shell time, like `ref-driver`'s pause between events
//! (a `click` holds the press instead of pausing after it).
//!
//! [`Headless::trace_every`] adds a trace line every so many milliseconds of shell time too
//! (`park-game --trace-every MS`), so comparisons with the original can read the date, money
//! and sim events without reading glyphs from frames.

use std::path::{Path, PathBuf};

use park_platform::{Framebuffer, Palette, Size, convert};

use crate::input::{BACKSPACE, CTRL_V, ESCAPE, Input};
use crate::park::status::{date_text, money_text};
use crate::shell::{Shell, UPDATE_MS};

/// Shell time after each input event.
pub const EVENT_GAP_MS: u64 = 40;

#[derive(Debug)]
pub struct Headless {
    pub shell: Shell,
    fb: Framebuffer,
    palette: Palette,
    /// Time not yet run (below one update).
    pending_ms: u64,
    /// Trace lines from `trace` script lines and [`Self::trace_every`], in order.
    pub trace: Vec<String>,
    /// Adds a trace line whenever this many milliseconds of shell time have passed.
    pub trace_every: Option<u64>,
    next_trace: u64,
    /// Events and sounds already shown in a trace line.
    traced_events: usize,
    traced_sounds: usize,
}

/// A script that can't run to its end.
#[derive(Debug)]
pub enum ScriptError {
    Syntax { line: usize, text: String },
    Expect { line: usize, wanted: String, got: String },
    Io { path: PathBuf, error: String },
}

impl std::error::Error for ScriptError {}

impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax { line, text } => write!(f, "line {line}: can't read {text:?}"),
            Self::Expect { line, wanted, got } => {
                write!(f, "line {line}: expected screen {wanted}, got {got}")
            }
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl Headless {
    pub fn new(mut shell: Shell, size: Size) -> Self {
        shell.set_window_size(Some(size));
        Self {
            shell,
            fb: Framebuffer::new(size),
            palette: Palette::default(),
            pending_ms: 0,
            trace: Vec::new(),
            trace_every: None,
            next_trace: 0,
            traced_events: 0,
            traced_sounds: 0,
        }
    }

    /// Runs the shell for `ms` milliseconds of shell time.
    pub fn sleep(&mut self, ms: u64) {
        self.pending_ms += ms;
        while self.pending_ms >= UPDATE_MS && !self.shell.quit_requested() {
            self.pending_ms -= UPDATE_MS;
            self.shell.step();
            if let Some(every) = self.trace_every.filter(|&e| e > 0)
                && self.shell.common.now >= self.next_trace
            {
                self.next_trace = self.shell.common.now + every;
                let line = self.trace_line();
                self.trace.push(line);
            }
        }
    }

    /// One line of the shell's state: shell time in seconds, the screen, and with a park
    /// open the date (step and week within the month), money, vegetation and cold level;
    /// then the sim events (each with its shell time, when [`crate::common::Options`] logs
    /// them) and the sounds started since the previous line.
    pub fn trace_line(&mut self) -> String {
        let c = &self.shell.common;
        let secs = |ms: u64| format!("{}.{:03}s", ms / 1000, ms % 1000);
        let mut parts = vec![format!("{} {}", secs(c.now), self.shell.screen.name())];
        if c.sim.park_open() {
            let v = c.sim.view();
            let cal = v.calendar;
            parts.push(format!("{} s{} w{}", date_text(cal), cal.step, cal.week()));
            parts.push(money_text(v.money));
            parts.push(format!("{:?} cold {}", v.vegetation, v.cold_level));
        }
        if let Some(log) = &c.event_log {
            let new = log.get(self.traced_events..).unwrap_or_default();
            if !new.is_empty() {
                let events: Vec<String> =
                    new.iter().map(|(t, e)| format!("{} {e:?}", secs(*t))).collect();
                parts.push(format!("events: {}", events.join("; ")));
            }
            self.traced_events = log.len();
        }
        let sounds = c.sounds.log();
        let new = sounds.get(self.traced_sounds..).unwrap_or_default();
        if !new.is_empty() {
            let numbers: Vec<String> = new.iter().map(u32::to_string).collect();
            parts.push(format!("sounds: {}", numbers.join(" ")));
        }
        self.traced_sounds = sounds.len();
        parts.join("  ")
    }

    /// Sends one input, then lets 40 ms pass.
    pub fn send(&mut self, input: Input) {
        self.shell.input(input);
        self.sleep(EVENT_GAP_MS);
    }

    pub fn click(&mut self, x: i32, y: i32, hold_ms: u64) {
        self.send(Input::Move(x, y));
        self.shell.input(Input::Press(x, y));
        self.sleep(hold_ms);
        self.send(Input::Release(x, y));
    }

    pub fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.send(Input::Move(from.0, from.1));
        self.send(Input::Press(from.0, from.1));
        let steps = ((to.0 - from.0).abs().max((to.1 - from.1).abs()) / 8).max(1);
        for i in 1..=steps {
            let x = from.0 + (to.0 - from.0) * i / steps;
            let y = from.1 + (to.1 - from.1) * i / steps;
            self.send(Input::Move(x, y));
        }
        self.send(Input::Release(to.0, to.1));
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.send(Input::Char(c));
        }
    }

    /// Draws the current frame.
    pub fn frame(&mut self) -> (&Framebuffer, &Palette) {
        self.shell.render(&mut self.fb, &mut self.palette);
        (&self.fb, &self.palette)
    }

    /// Draws the frame and writes it as a PNG at 1:1.
    pub fn shot(&mut self, path: &Path) -> Result<(), ScriptError> {
        self.frame();
        let rgba = convert::to_rgba(&self.fb, &self.palette);
        park_platform::headless::write_png(path, self.fb.size(), &rgba)
            .map_err(|e| ScriptError::Io { path: path.to_owned(), error: e.to_string() })
    }

    /// Runs a script; `shot` files go under `out`.
    pub fn run_script(&mut self, script: &str, out: &Path) -> Result<(), ScriptError> {
        for (n, raw) in script.lines().enumerate() {
            let line = n + 1;
            let text = raw.split('#').next().unwrap_or("").trim();
            if text.is_empty() {
                continue;
            }
            let syntax = || ScriptError::Syntax { line, text: raw.to_owned() };
            let (verb, rest) = text.split_once(' ').unwrap_or((text, ""));
            let nums: Vec<i64> = rest
                .split_whitespace()
                .filter(|w| *w != "hold" && *w != "--hold")
                .map(str::parse)
                .collect::<Result<_, _>>()
                .unwrap_or_default();
            let int = |i: usize| -> Result<i32, ScriptError> {
                nums.get(i).and_then(|&v| i32::try_from(v).ok()).ok_or_else(syntax)
            };
            match verb {
                "sleep" => self.sleep(u64::try_from(int(0)?).ok().ok_or_else(syntax)?),
                "move" => self.send(Input::Move(int(0)?, int(1)?)),
                "click" => {
                    let hold = nums.get(2).map_or(Some(EVENT_GAP_MS), |&h| u64::try_from(h).ok());
                    self.click(int(0)?, int(1)?, hold.ok_or_else(syntax)?);
                }
                "drag" => self.drag((int(0)?, int(1)?), (int(2)?, int(3)?)),
                "key" => {
                    let c = match rest.trim() {
                        "Return" | "Enter" => '\r',
                        "BackSpace" => BACKSPACE,
                        "Escape" => ESCAPE,
                        "ctrl+v" => CTRL_V,
                        "space" => ' ',
                        k if k.chars().count() == 1 => k.chars().next().ok_or_else(syntax)?,
                        _ => return Err(syntax()),
                    };
                    self.send(Input::Char(c));
                }
                "type" => self.type_text(rest.trim_matches('"')),
                "shot" => self.shot(&out.join(rest.trim()))?,
                "trace" => {
                    let mut entry = self.trace_line();
                    if !rest.trim().is_empty() {
                        entry = format!("{}: {entry}", rest.trim());
                    }
                    self.trace.push(entry);
                }
                // `ref-driver focus-out` / `focus-in`: the window loses or regains activation.
                "focus" => match rest.trim() {
                    "out" => self.shell.set_active(false),
                    "in" => self.shell.set_active(true),
                    _ => return Err(syntax()),
                },
                "expect" => {
                    let got = self.shell.screen.name();
                    if got != rest.trim() {
                        let wanted = rest.trim().to_owned();
                        return Err(ScriptError::Expect { line, wanted, got: got.to_owned() });
                    }
                }
                _ => return Err(syntax()),
            }
        }
        Ok(())
    }
}

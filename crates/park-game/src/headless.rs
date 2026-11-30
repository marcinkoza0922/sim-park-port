//! Running the shell without a window: scripted input, frames written to PNG. Tests use it,
//! and so does `park-game --script`, to compare screens with the original under `ref-driver`.
//!
//! Script lines (`#` starts a comment), the same verbs as `ref-driver`:
//!
//! | Line | Does |
//! |---|---|
//! | `sleep MS` | runs the shell for MS milliseconds |
//! | `move X Y` | moves the pointer |
//! | `click X Y [hold MS]` | press, hold (default 40 ms), release, then 40 ms |
//! | `drag X0 Y0 X1 Y1` | press at the start, move in 8 px steps, release at the end |
//! | `key NAME` | `Return`, `BackSpace`, `Escape`, `ctrl+v` or one character |
//! | `type TEXT` | types the rest of the line |
//! | `shot FILE` | writes the frame as PNG (relative to the output directory) |
//! | `expect SCREEN` | fails unless the screen is `SCREEN` (e.g. `park`, `main-menu`) |
//!
//! Each input is followed by 40 ms of shell time, like `ref-driver`'s pause between events.

use std::path::{Path, PathBuf};

use park_platform::{Framebuffer, Palette, Size, convert};

use crate::input::{BACKSPACE, CTRL_V, ESCAPE, Input};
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
    pub fn new(shell: Shell, size: Size) -> Self {
        Self { shell, fb: Framebuffer::new(size), palette: Palette::default(), pending_ms: 0 }
    }

    /// Runs the shell for `ms` milliseconds of shell time.
    pub fn sleep(&mut self, ms: u64) {
        self.pending_ms += ms;
        while self.pending_ms >= UPDATE_MS && !self.shell.quit_requested() {
            self.pending_ms -= UPDATE_MS;
            self.shell.step();
        }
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

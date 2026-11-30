//! Mouse and keyboard input through the XTEST extension.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, Keycode, MOTION_NOTIFY_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;

use crate::display::GameWindow;

/// Pause between synthetic events, so the game's message loop sees each one separately.
const STEP: Duration = Duration::from_millis(40);

/// Mouse buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left = 1,
    Middle = 2,
    Right = 3,
}

impl GameWindow {
    fn fake(&self, kind: u8, detail: u8, x: i16, y: i16) -> Result<()> {
        self.conn.xtest_fake_input(kind, detail, 0, self.root, x, y, 0)?;
        self.conn.flush()?;
        sleep(STEP);
        Ok(())
    }

    /// Moves the pointer to game coordinate (`x`, `y`).
    pub fn move_to(&self, x: u16, y: u16) -> Result<()> {
        let (rx, ry) = self.to_root(x, y)?;
        self.fake(MOTION_NOTIFY_EVENT, 0, rx, ry)
    }

    /// Moves to (`x`, `y`) and clicks `button` `count` times, holding it down for `hold`
    /// each time (on top of the usual short pause).
    pub fn click(&self, x: u16, y: u16, button: Button, count: u8, hold: Duration) -> Result<()> {
        self.move_to(x, y)?;
        for _ in 0..count {
            self.fake(BUTTON_PRESS_EVENT, button as u8, 0, 0)?;
            sleep(hold);
            self.fake(BUTTON_RELEASE_EVENT, button as u8, 0, 0)?;
        }
        Ok(())
    }

    /// Presses `button` at `from`, moves to `to` along [`drag_path`] with `opts.delay` after
    /// each step, releases.
    pub fn drag(&self, from: (u16, u16), to: (u16, u16), opts: &Drag) -> Result<()> {
        self.move_to(from.0, from.1)?;
        self.fake(BUTTON_PRESS_EVENT, opts.button as u8, 0, 0)?;
        for (x, y) in drag_path(from, to, opts.step) {
            let (rx, ry) = self.to_root(x, y)?;
            self.conn.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, 0, self.root, rx, ry, 0)?;
            self.conn.flush()?;
            sleep(opts.delay);
        }
        self.fake(BUTTON_RELEASE_EVENT, opts.button as u8, 0, 0)
    }

    /// Presses and releases a key chord such as `Return`, `a`, `F1` or `ctrl+s`.
    pub fn key(&self, chord: &str) -> Result<()> {
        let mut codes = Vec::new();
        for name in chord.split('+') {
            let sym = keysym(name).with_context(|| format!("unknown key name '{name}'"))?;
            let (code, shift) = self.keycode(sym)?;
            if shift {
                codes.push(self.keycode(keysym("shift").unwrap_or_default())?.0);
            }
            codes.push(code);
        }
        for &code in &codes {
            self.fake(KEY_PRESS_EVENT, code, 0, 0)?;
        }
        for &code in codes.iter().rev() {
            self.fake(KEY_RELEASE_EVENT, code, 0, 0)?;
        }
        Ok(())
    }

    /// Types ASCII `text` one key at a time.
    pub fn type_text(&self, text: &str) -> Result<()> {
        for c in text.chars() {
            let name = c.to_string();
            self.key(if c == '+' { "plus" } else { &name })?;
        }
        Ok(())
    }

    /// The keycode producing `sym`, and whether Shift is needed for it.
    fn keycode(&self, sym: u32) -> Result<(Keycode, bool)> {
        let setup = self.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let map = self.conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
        let per = usize::from(map.keysyms_per_keycode).max(1);
        for (i, syms) in map.keysyms.chunks(per).enumerate() {
            if let Some(col) = syms.iter().take(2).position(|&s| s == sym) {
                let code = min.saturating_add(u8::try_from(i)?);
                return Ok((code, col == 1));
            }
        }
        bail!("no keycode produces keysym {sym:#x}")
    }
}

/// How [`GameWindow::drag`] moves.
#[derive(Debug, Clone, Copy)]
pub struct Drag {
    pub button: Button,
    /// Longest move between two motion events, in game pixels (along the longer axis).
    pub step: u16,
    /// Pause after each motion event.
    pub delay: Duration,
}

impl Default for Drag {
    /// 4-pixel steps 20 ms apart: about 200 pixels a second, slow enough that the game sees
    /// every tile a path drag crosses.
    fn default() -> Self {
        Self { button: Button::Left, step: 4, delay: Duration::from_millis(20) }
    }
}

/// The points a drag from `from` to `to` passes after `from`, ending at `to`: evenly spaced,
/// at most `step` pixels apart along each axis (a step of 0 counts as 1).
pub fn drag_path(from: (u16, u16), to: (u16, u16), step: u16) -> Vec<(u16, u16)> {
    let (dx, dy) = (i32::from(to.0) - i32::from(from.0), i32::from(to.1) - i32::from(from.1));
    let longest = dx.abs().max(dy.abs());
    let step = i32::from(step.max(1));
    let n = (longest + step - 1) / step;
    if n == 0 {
        return vec![to];
    }
    let lerp = |a: u16, d: i32, i: i32| {
        // Rounded to the nearest pixel.
        let v = i32::from(a) + (2 * d * i + n * d.signum()) / (2 * n);
        u16::try_from(v).unwrap_or(a)
    };
    (1..=n).map(|i| (lerp(from.0, dx, i), lerp(from.1, dy, i))).collect()
}

/// X keysym for a key name: a single printable ASCII character, or a name from the table.
pub fn keysym(name: &str) -> Option<u32> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && (' '..='~').contains(&c)
    {
        return Some(u32::from(c));
    }
    let lower = name.to_ascii_lowercase();
    if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=12).contains(&n)
    {
        return Some(0xffbe + n - 1);
    }
    let sym = match lower.as_str() {
        "return" | "enter" => 0xff0d,
        "escape" | "esc" => 0xff1b,
        "backspace" => 0xff08,
        "tab" => 0xff09,
        "space" => 0x20,
        "plus" => 0x2b,
        "minus" => 0x2d,
        "left" => 0xff51,
        "up" => 0xff52,
        "right" => 0xff53,
        "down" => 0xff54,
        "home" => 0xff50,
        "end" => 0xff57,
        "pageup" | "page_up" => 0xff55,
        "pagedown" | "page_down" => 0xff56,
        "insert" => 0xff63,
        "delete" => 0xffff,
        "pause" => 0xff13,
        "shift" => 0xffe1,
        "ctrl" | "control" => 0xffe3,
        "alt" => 0xffe9,
        _ => return None,
    };
    Some(sym)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_paths_take_small_even_steps() {
        assert_eq!(drag_path((10, 10), (10, 10), 4), [(10, 10)]);
        assert_eq!(drag_path((0, 0), (8, 2), 4), [(4, 1), (8, 2)]);
        assert_eq!(drag_path((0, 0), (9, 0), 4), [(3, 0), (6, 0), (9, 0)]);
        assert_eq!(drag_path((10, 5), (7, 5), 0), [(9, 5), (8, 5), (7, 5)]);
        // Backwards with rounding, ending exactly at the target.
        assert_eq!(drag_path((3, 3), (0, 0), 2), [(1, 1), (0, 0)]);
        let across = drag_path((20, 240), (620, 300), 4);
        assert_eq!(across.len(), 150);
        assert_eq!(across.last(), Some(&(620, 300)));
        let mut prev = (20_u16, 240_u16);
        for &p in &across {
            assert!(p.0.abs_diff(prev.0) <= 4 && p.1.abs_diff(prev.1) <= 4, "{prev:?} {p:?}");
            prev = p;
        }
    }

    #[test]
    fn keysyms() {
        assert_eq!(keysym("a"), Some(0x61));
        assert_eq!(keysym("A"), Some(0x41));
        assert_eq!(keysym("Return"), Some(0xff0d));
        assert_eq!(keysym("F1"), Some(0xffbe));
        assert_eq!(keysym("f12"), Some(0xffc9));
        assert_eq!(keysym("F13"), None);
        assert_eq!(keysym("ctrl"), Some(0xffe3));
        assert_eq!(keysym("nonsense"), None);
    }
}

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

    /// Presses `button` at `from`, moves to `to` in a few steps, releases.
    pub fn drag(&self, from: (u16, u16), to: (u16, u16), button: Button) -> Result<()> {
        const STEPS: i32 = 8;
        self.move_to(from.0, from.1)?;
        self.fake(BUTTON_PRESS_EVENT, button as u8, 0, 0)?;
        for i in 1..=STEPS {
            let lerp = |a: u16, b: u16| {
                let v = i32::from(a) + (i32::from(b) - i32::from(a)) * i / STEPS;
                u16::try_from(v).unwrap_or(a)
            };
            self.move_to(lerp(from.0, to.0), lerp(from.1, to.1))?;
        }
        self.fake(BUTTON_RELEASE_EVENT, button as u8, 0, 0)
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

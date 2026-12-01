//! The input the screens see: the pointer, the left button, typed characters (`interface.md`:
//! "Only typed characters reach the game from the keyboard"), and held viewport-scroll keys
//! (Arrow keys and WASD, a port UX addition). Touch is mapped to the pointer and the left button.

use park_platform::{Event, Key, KeyEvent, MouseButton, TouchPhase};

/// Backspace as a typed character.
pub const BACKSPACE: char = '\u{8}';
/// Ctrl+V as a typed character (the version box).
pub const CTRL_V: char = '\u{16}';
pub const ESCAPE: char = '\u{1b}';

/// Keys that can pan the park viewport while held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollKey {
    Up,
    Down,
    Left,
    Right,
    W,
    A,
    S,
    D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Move(i32, i32),
    Press(i32, i32),
    Release(i32, i32),
    /// A typed character, as Windows would deliver it (Backspace is `'\u{8}'`, Enter `'\r'`).
    Char(char),
    /// A viewport-scroll key was pressed (`true`) or released (`false`).
    ScrollKey(ScrollKey, bool),
    /// Mouse wheel scroll in list rows (positive scrolls down, negative scrolls up).
    Wheel(i32),
    /// Direct map pan delta in framebuffer pixels (e.g. two-finger touch drag).
    Pan {
        dx: i32,
        dy: i32,
    },
    /// Cancels an active pointer drag or tap (e.g. when a second finger lands for panning).
    CancelPointer,
}

/// Converts a platform event; one event may produce multiple inputs (e.g. W/A/S/D emits both
/// [`Input::Char`] for text/cheats and [`Input::ScrollKey`] for panning).
pub fn convert(event: &Event) -> Vec<Input> {
    let pos = |p: park_platform::Point| (p.x, p.y);
    match event {
        Event::PointerMoved { pos: p, .. } => {
            let (x, y) = pos(*p);
            vec![Input::Move(x, y)]
        }
        Event::PointerButton { pos: p, button: MouseButton::Left, pressed } => {
            let (x, y) = pos(*p);
            vec![if *pressed { Input::Press(x, y) } else { Input::Release(x, y) }]
        }
        Event::Touch { phase, pos: p, .. } => {
            let (x, y) = pos(*p);
            match phase {
                TouchPhase::Started => vec![Input::Move(x, y), Input::Press(x, y)],
                TouchPhase::Moved => vec![Input::Move(x, y)],
                TouchPhase::Ended | TouchPhase::Cancelled => vec![Input::Release(x, y)],
            }
        }
        Event::Key(key) => {
            let mut out: Vec<Input> = typed(key).into_iter().map(Input::Char).collect();
            if let Some(sk) = scroll_key(key) {
                out.push(Input::ScrollKey(sk, key.pressed));
            }
            out
        }
        Event::ImeCommit(text) => {
            text.chars().filter(|c| !c.is_control()).map(Input::Char).collect()
        }
        Event::Wheel { y, .. } => wheel_rows(*y).into_iter().map(Input::Wheel).collect(),
        _ => Vec::new(),
    }
}

fn wheel_rows(y: f32) -> Option<i32> {
    if !y.is_finite() || y == 0.0 {
        return None;
    }
    #[expect(clippy::cast_possible_truncation, reason = "clamped scroll lines fit in i32")]
    let mag = y.abs().round().clamp(1.0, 20.0) as i32;
    Some(if y > 0.0 { -mag } else { mag })
}

fn scroll_key(key: &KeyEvent) -> Option<ScrollKey> {
    let sk = match key.key {
        Key::Up => ScrollKey::Up,
        Key::Down => ScrollKey::Down,
        Key::Left => ScrollKey::Left,
        Key::Right => ScrollKey::Right,
        Key::Character('w' | 'W') => ScrollKey::W,
        Key::Character('a' | 'A') => ScrollKey::A,
        Key::Character('s' | 'S') => ScrollKey::S,
        Key::Character('d' | 'D') => ScrollKey::D,
        _ => return None,
    };
    if key.pressed
        && (key.repeat || key.modifiers.control || key.modifiers.alt || key.modifiers.logo)
    {
        return None;
    }
    Some(sk)
}

fn typed(key: &KeyEvent) -> Vec<char> {
    if !key.pressed {
        return Vec::new();
    }
    match key.key {
        Key::Backspace => vec![BACKSPACE],
        Key::Enter => vec!['\r'],
        Key::Escape | Key::Back => vec![ESCAPE],
        Key::Character('v') if key.modifiers.control => vec![CTRL_V],
        _ if key.modifiers.control || key.modifiers.alt || key.modifiers.logo => Vec::new(),
        _ => key.text.as_deref().unwrap_or_default().chars().filter(|c| !c.is_control()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use park_platform::{Modifiers, Point};

    use super::*;

    fn key_full(key: Key, text: Option<&str>, pressed: bool, repeat: bool, control: bool) -> Event {
        Event::Key(KeyEvent {
            key,
            pressed,
            repeat,
            modifiers: Modifiers { control, ..Modifiers::default() },
            text: text.map(str::to_owned),
        })
    }

    fn key(k: Key, text: Option<&str>, control: bool) -> Event {
        key_full(k, text, true, false, control)
    }

    #[test]
    fn keys_become_typed_characters_and_scroll_keys() {
        assert_eq!(
            convert(&key(Key::Character('a'), Some("A"), false)),
            [Input::Char('A'), Input::ScrollKey(ScrollKey::A, true)]
        );
        assert_eq!(convert(&key(Key::Backspace, Some("\u{8}"), false)), [Input::Char(BACKSPACE)]);
        assert_eq!(convert(&key(Key::Character('v'), Some("v"), true)), [Input::Char(CTRL_V)]);
        assert_eq!(convert(&key(Key::Up, None, false)), [Input::ScrollKey(ScrollKey::Up, true)]);
        assert_eq!(convert(&key(Key::Space, Some(" "), false)), [Input::Char(' ')]);
        // Repeat presses ignore ScrollKey but keep typed chars; Ctrl suppresses ScrollKey press.
        assert_eq!(convert(&key_full(Key::Up, None, true, true, false)), []);
        assert_eq!(
            convert(&key_full(Key::Character('w'), Some("w"), true, true, false)),
            [Input::Char('w')]
        );
        assert_eq!(convert(&key_full(Key::Character('w'), Some("w"), true, false, true)), []);
        // Release always clears ScrollKey even if a modifier is held.
        assert_eq!(
            convert(&key_full(Key::Character('w'), None, false, false, true)),
            [Input::ScrollKey(ScrollKey::W, false)]
        );
    }

    #[test]
    fn pointer_and_touch() {
        let p = Point { x: 10, y: 3 };
        assert_eq!(convert(&Event::PointerMoved { pos: p, inside: true }), [Input::Move(10, 3)]);
        let press = Event::PointerButton { pos: p, button: MouseButton::Left, pressed: true };
        assert_eq!(convert(&press), [Input::Press(10, 3)]);
        let right = Event::PointerButton { pos: p, button: MouseButton::Right, pressed: true };
        assert_eq!(convert(&right), []);
        let touch = Event::Touch { id: 1, phase: TouchPhase::Started, pos: p };
        assert_eq!(convert(&touch), [Input::Move(10, 3), Input::Press(10, 3)]);
        assert_eq!(convert(&Event::Wheel { x: 0.0, y: 1.0 }), [Input::Wheel(-1)]);
        assert_eq!(convert(&Event::Wheel { x: 0.0, y: -3.0 }), [Input::Wheel(3)]);
        assert_eq!(convert(&Event::Wheel { x: 0.0, y: 0.2 }), [Input::Wheel(-1)]);
        assert_eq!(convert(&Event::Wheel { x: 0.0, y: 0.0 }), []);
        assert_eq!(convert(&Event::Wheel { x: 0.0, y: f32::NAN }), []);
    }
}

//! The input the screens see, reduced to what the original reacts to: the pointer, the left
//! button and typed characters (`interface.md`: "Only typed characters reach the game from the
//! keyboard"). Touch is mapped to the pointer and the left button.

use park_platform::{Event, Key, KeyEvent, MouseButton, TouchPhase};

/// Backspace as a typed character.
pub const BACKSPACE: char = '\u{8}';
/// Ctrl+V as a typed character (the version box).
pub const CTRL_V: char = '\u{16}';
pub const ESCAPE: char = '\u{1b}';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Move(i32, i32),
    Press(i32, i32),
    Release(i32, i32),
    /// A typed character, as Windows would deliver it (Backspace is `'\u{8}'`, Enter `'\r'`).
    Char(char),
}

/// Converts a platform event; one event may type several characters.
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
        Event::Key(key) => typed(key).into_iter().map(Input::Char).collect(),
        _ => Vec::new(),
    }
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

    fn key(key: Key, text: Option<&str>, control: bool) -> Event {
        Event::Key(KeyEvent {
            key,
            pressed: true,
            repeat: false,
            modifiers: Modifiers { control, ..Modifiers::default() },
            text: text.map(str::to_owned),
        })
    }

    #[test]
    fn keys_become_typed_characters() {
        assert_eq!(convert(&key(Key::Character('a'), Some("A"), false)), [Input::Char('A')]);
        assert_eq!(convert(&key(Key::Backspace, Some("\u{8}"), false)), [Input::Char(BACKSPACE)]);
        assert_eq!(convert(&key(Key::Character('v'), Some("v"), true)), [Input::Char(CTRL_V)]);
        assert_eq!(convert(&key(Key::Up, None, false)), []);
        assert_eq!(convert(&key(Key::Space, Some(" "), false)), [Input::Char(' ')]);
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
    }
}

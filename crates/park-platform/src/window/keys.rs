//! Translating winit's input types into the platform's own.

use winit::event::{ElementState, MouseScrollDelta};
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};

use crate::input::{Key, KeyEvent, Modifiers, MouseButton, TouchPhase};

/// Pixels per line when a touchpad reports pixel deltas.
const PIXELS_PER_LINE: f64 = 20.0;

const FUNCTION_KEYS: [NamedKey; 24] = [
    NamedKey::F1,
    NamedKey::F2,
    NamedKey::F3,
    NamedKey::F4,
    NamedKey::F5,
    NamedKey::F6,
    NamedKey::F7,
    NamedKey::F8,
    NamedKey::F9,
    NamedKey::F10,
    NamedKey::F11,
    NamedKey::F12,
    NamedKey::F13,
    NamedKey::F14,
    NamedKey::F15,
    NamedKey::F16,
    NamedKey::F17,
    NamedKey::F18,
    NamedKey::F19,
    NamedKey::F20,
    NamedKey::F21,
    NamedKey::F22,
    NamedKey::F23,
    NamedKey::F24,
];

pub(super) fn modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        control: state.control_key(),
        alt: state.alt_key(),
        logo: state.super_key(),
    }
}

pub(super) fn key_event(event: &winit::event::KeyEvent, modifiers: Modifiers) -> KeyEvent {
    KeyEvent {
        key: key(&event.logical_key),
        pressed: event.state == ElementState::Pressed,
        repeat: event.repeat,
        modifiers,
        text: event.text.as_ref().map(ToString::to_string),
    }
}

pub(super) fn key(logical: &WKey) -> Key {
    match logical {
        WKey::Named(named) => named_key(*named),
        WKey::Character(s) => {
            let mut chars = s.chars();
            match (chars.next(), chars.next()) {
                (Some(' '), None) => Key::Space,
                (Some(c), None) => Key::Character(c.to_lowercase().next().unwrap_or(c)),
                _ => Key::Unknown,
            }
        }
        WKey::Unidentified(_) | WKey::Dead(_) => Key::Unknown,
    }
}

fn named_key(named: NamedKey) -> Key {
    if let Some(n) = FUNCTION_KEYS.iter().position(|&f| f == named) {
        return Key::Function(u8::try_from(n + 1).unwrap_or(u8::MAX));
    }
    match named {
        NamedKey::Escape => Key::Escape,
        NamedKey::Enter => Key::Enter,
        NamedKey::Tab => Key::Tab,
        NamedKey::Space => Key::Space,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::Insert => Key::Insert,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::Shift => Key::Shift,
        NamedKey::Control => Key::Control,
        NamedKey::Alt | NamedKey::AltGraph => Key::Alt,
        NamedKey::Super | NamedKey::Meta => Key::Logo,
        NamedKey::GoBack | NamedKey::BrowserBack => Key::Back,
        _ => Key::Unknown,
    }
}

pub(super) fn mouse_button(button: winit::event::MouseButton) -> MouseButton {
    use winit::event::MouseButton as W;
    match button {
        W::Left => MouseButton::Left,
        W::Right => MouseButton::Right,
        W::Middle => MouseButton::Middle,
        W::Back => MouseButton::Other(3),
        W::Forward => MouseButton::Other(4),
        W::Other(n) => MouseButton::Other(n),
    }
}

/// Scroll amount in lines.
pub(super) fn wheel(delta: MouseScrollDelta) -> (f32, f32) {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => (x, y),
        MouseScrollDelta::PixelDelta(p) => {
            #[expect(clippy::cast_possible_truncation, reason = "scroll deltas are small")]
            let lines = ((p.x / PIXELS_PER_LINE) as f32, (p.y / PIXELS_PER_LINE) as f32);
            lines
        }
    }
}

pub(super) fn touch_phase(phase: winit::event::TouchPhase) -> TouchPhase {
    use winit::event::TouchPhase as W;
    match phase {
        W::Started => TouchPhase::Started,
        W::Moved => TouchPhase::Moved,
        W::Ended => TouchPhase::Ended,
        W::Cancelled => TouchPhase::Cancelled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_logical_keys() {
        assert_eq!(key(&WKey::Character("A".into())), Key::Character('a'));
        assert_eq!(key(&WKey::Character("!".into())), Key::Character('!'));
        assert_eq!(key(&WKey::Character(" ".into())), Key::Space);
        assert_eq!(key(&WKey::Character("ab".into())), Key::Unknown);
        assert_eq!(key(&WKey::Named(NamedKey::F12)), Key::Function(12));
        assert_eq!(key(&WKey::Named(NamedKey::ArrowUp)), Key::Up);
        assert_eq!(key(&WKey::Named(NamedKey::GoBack)), Key::Back);
        assert_eq!(key(&WKey::Named(NamedKey::Hibernate)), Key::Unknown);
    }

    #[test]
    fn pixel_scroll_becomes_lines() {
        let delta = MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, -40.0));
        assert_eq!(wheel(delta), (0.0, -2.0));
    }
}

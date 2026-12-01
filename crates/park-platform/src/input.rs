//! Backend-agnostic input and lifecycle events. Positions are in framebuffer pixels.

use crate::framebuffer::Size;
use crate::scaling::Point;

/// Something the game may react to.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The mouse moved. `inside` is false over the letterbox border or outside the window.
    PointerMoved {
        pos: Point,
        inside: bool,
    },
    /// The mouse left the window.
    PointerLeft,
    /// A mouse button changed state at `pos`.
    PointerButton {
        pos: Point,
        button: MouseButton,
        pressed: bool,
    },
    /// Scrolling, in lines (positive `y` scrolls up / away from the user).
    Wheel {
        x: f32,
        y: f32,
    },
    /// A touch contact; `id` distinguishes simultaneous fingers.
    Touch {
        id: u64,
        phase: TouchPhase,
        pos: Point,
    },
    Key(KeyEvent),
    /// Text committed by an input method or mobile soft keyboard.
    ImeCommit(String),
    /// The window gained or lost keyboard focus.
    Focus(bool),
    /// The window's size (physical pixels) changed, e.g. to pick a larger framebuffer.
    Resized(Size),
    /// The app went to the background (Android) or its surface was taken away; pause audio.
    Suspended,
    /// The app came back after [`Event::Suspended`].
    Resumed,
    /// The user asked to close the window. The platform quits after delivering this.
    CloseRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

/// A key press or release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub pressed: bool,
    /// Auto-repeat while held.
    pub repeat: bool,
    pub modifiers: Modifiers,
    /// Text this press produces under the current layout, if any.
    pub text: Option<String>,
}

/// Modifier keys held during an event.
#[expect(clippy::struct_excessive_bools, reason = "four independent flags, as on every platform")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    /// Windows / Command / Super.
    pub logo: bool,
}

/// A key by meaning under the current layout (not by physical position).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A printable key; letters are lowercase whatever the shift state.
    Character(char),
    Escape,
    Enter,
    Tab,
    Space,
    Backspace,
    Delete,
    Insert,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// F1 = `Function(1)`, up to F24.
    Function(u8),
    Shift,
    Control,
    Alt,
    Logo,
    /// The Android back button and similar.
    Back,
    /// Anything else.
    Unknown,
}

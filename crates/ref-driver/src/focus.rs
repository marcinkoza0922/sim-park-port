//! Taking keyboard focus away from the game and giving it back, to observe how the game
//! behaves in the background.
//!
//! Headless gamescope has no other window to switch to, so `focus-out` moves the X input
//! focus to nothing (`None`). Wine sees the focus leave for a window that isn't its own and
//! deactivates the game, as when the player switches to another program. `focus-in` sets the
//! focus back on the game window. The focus stays where it was put until the next change.

use anyhow::Result;
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ConnectionExt as _, InputFocus, Window};

use crate::display::GameWindow;

/// Where the X input focus is, relative to the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The game window or one of its children.
    Game,
    /// No window (`None`).
    Nothing,
    /// The pointer's window (`PointerRoot`).
    PointerRoot,
    /// Some other window.
    Other(Window),
}

impl std::fmt::Display for Focus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Game => write!(f, "game"),
            Self::Nothing => write!(f, "none"),
            Self::PointerRoot => write!(f, "pointer root"),
            Self::Other(w) => write!(f, "window {w:#x}"),
        }
    }
}

impl GameWindow {
    /// Takes the input focus away from the game.
    pub fn focus_out(&self) -> Result<()> {
        self.conn.set_input_focus(InputFocus::NONE, x11rb::NONE, CURRENT_TIME)?.check()?;
        self.set_active_window(self.root)?;
        self.conn.flush()?;
        Ok(())
    }

    /// Sets the root window's `_NET_ACTIVE_WINDOW`, as a window manager does on a focus change.
    fn set_active_window(&self, window: Window) -> Result<()> {
        use x11rb::protocol::xproto::{AtomEnum, PropMode};
        use x11rb::wrapper::ConnectionExt as _;
        let atom = self.conn.intern_atom(false, b"_NET_ACTIVE_WINDOW")?.reply()?.atom;
        self.conn
            .change_property32(PropMode::REPLACE, self.root, atom, AtomEnum::WINDOW, &[window])?
            .check()?;
        Ok(())
    }

    /// Gives the input focus back to the game window.
    pub fn focus_in(&self) -> Result<()> {
        self.conn.set_input_focus(InputFocus::PARENT, self.window, CURRENT_TIME)?.check()?;
        self.set_active_window(self.window)?;
        self.conn.flush()?;
        Ok(())
    }

    /// Where the input focus is now.
    pub fn focus(&self) -> Result<Focus> {
        let focus = self.conn.get_input_focus()?.reply()?.focus;
        Ok(match focus {
            x11rb::NONE => Focus::Nothing,
            1 => Focus::PointerRoot,
            w if self.is_game_or_child(w)? => Focus::Game,
            w => Focus::Other(w),
        })
    }

    /// Whether `w` is the game window or below it.
    fn is_game_or_child(&self, mut w: Window) -> Result<bool> {
        while w != x11rb::NONE && w != self.root {
            if w == self.window {
                return Ok(true);
            }
            w = self.conn.query_tree(w)?.reply()?.parent;
        }
        Ok(false)
    }
}

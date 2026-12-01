//! Keyboard viewport panning (Arrow keys and optional WASD) on the park view's 125 ms frame
//! tick. Silent (no scroll loop sound) and mapped to the exact 8 directions of [`Dir8`].

use super::compass::{self, Dir8};
use super::{MAP, Overlay, ParkScreen};
use crate::common::Common;
use crate::input::ScrollKey;

/// Currently held viewport-scroll keys, stored as an 8-bit mask.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KbScroll {
    mask: u8,
}

impl KbScroll {
    const fn bit(key: ScrollKey) -> u8 {
        match key {
            ScrollKey::Up => 1 << 0,
            ScrollKey::Down => 1 << 1,
            ScrollKey::Left => 1 << 2,
            ScrollKey::Right => 1 << 3,
            ScrollKey::W => 1 << 4,
            ScrollKey::A => 1 << 5,
            ScrollKey::S => 1 << 6,
            ScrollKey::D => 1 << 7,
        }
    }

    fn held(self, key: ScrollKey) -> bool {
        self.mask & Self::bit(key) != 0
    }

    /// Updates whether `key` is held.
    pub fn set(&mut self, key: ScrollKey, pressed: bool) {
        let bit = Self::bit(key);
        if pressed {
            self.mask |= bit;
        } else {
            self.mask &= !bit;
        }
    }

    /// Releases every held key (focus loss, modal dialog, overlay, menu, Rizzo).
    pub fn clear(&mut self) {
        self.mask = 0;
    }

    pub fn is_empty(self) -> bool {
        self.mask == 0
    }

    /// Net 8-way screen direction from currently held keys; `wasd` enables W/A/S/D.
    pub fn direction(self, wasd: bool) -> Option<Dir8> {
        let up = self.held(ScrollKey::Up) || (wasd && self.held(ScrollKey::W));
        let down = self.held(ScrollKey::Down) || (wasd && self.held(ScrollKey::S));
        let left = self.held(ScrollKey::Left) || (wasd && self.held(ScrollKey::A));
        let right = self.held(ScrollKey::Right) || (wasd && self.held(ScrollKey::D));
        let dx = i8::from(right) - i8::from(left);
        let dy = i8::from(down) - i8::from(up);
        match (dx, dy) {
            (1, 0) => Some(Dir8::Right),
            (1, -1) => Some(Dir8::UpRight),
            (0, -1) => Some(Dir8::Up),
            (-1, -1) => Some(Dir8::UpLeft),
            (-1, 0) => Some(Dir8::Left),
            (-1, 1) => Some(Dir8::DownLeft),
            (0, 1) => Some(Dir8::Down),
            (1, 1) => Some(Dir8::DownRight),
            _ => None,
        }
    }

    /// One 125 ms park frame: steps `origin` by one tile in [`Self::direction`], respecting the
    /// compass's map limits.
    pub fn frame(self, origin: &mut (i32, i32), map: (i32, i32), wasd: bool) {
        if let Some(dir) = self.direction(wasd)
            && let Some(next) = compass::try_step(*origin, dir, map)
        {
            *origin = next;
        }
    }
}

impl ParkScreen {
    /// Clears any held keyboard scroll keys (called on focus loss or when opening a modal).
    pub fn clear_kb_scroll(&mut self) {
        self.kb_scroll.clear();
    }

    /// Whether keyboard viewport scrolling is currently suppressed by a modal, overlay, open
    /// menu, or Rizzo appearance.
    pub(super) fn kb_scroll_blocked(&self, c: &Common) -> bool {
        !c.active
            || c.settings_open
            || self.dialog.is_some()
            || self.file_dialog.is_some()
            || self.about.is_some()
            || !matches!(self.overlay, Overlay::None)
            || self.menu.open().is_some()
            || self.rizzo.appearing()
    }

    pub(super) fn kb_scroll_key(&mut self, key: ScrollKey, pressed: bool, c: &Common) {
        if !pressed {
            self.kb_scroll.set(key, false);
        } else if self.kb_scroll_blocked(c) {
            self.kb_scroll.clear();
        } else {
            self.kb_scroll.set(key, true);
        }
    }

    pub(super) fn kb_scroll_frame(&mut self, c: &Common) {
        if self.kb_scroll_blocked(c) {
            self.kb_scroll.clear();
        } else {
            self.kb_scroll.frame(&mut self.origin, MAP, c.options.config.wasd_scroll);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_cover_all_eight_compass_directions() {
        let cases: &[(&[ScrollKey], Dir8, (i32, i32))] = &[
            (&[ScrollKey::Up], Dir8::Up, (-1, -1)),
            (&[ScrollKey::Up, ScrollKey::Right], Dir8::UpRight, (0, -1)),
            (&[ScrollKey::Right], Dir8::Right, (1, -1)),
            (&[ScrollKey::Down, ScrollKey::Right], Dir8::DownRight, (1, 0)),
            (&[ScrollKey::Down], Dir8::Down, (1, 1)),
            (&[ScrollKey::Down, ScrollKey::Left], Dir8::DownLeft, (0, 1)),
            (&[ScrollKey::Left], Dir8::Left, (-1, 1)),
            (&[ScrollKey::Up, ScrollKey::Left], Dir8::UpLeft, (-1, 0)),
        ];
        for &(keys, expected_dir, expected_step) in cases {
            let mut kb = KbScroll::default();
            for &k in keys {
                kb.set(k, true);
            }
            assert_eq!(kb.direction(false), Some(expected_dir));
            let mut origin = (60, 60);
            kb.frame(&mut origin, (128, 128), false);
            assert_eq!(origin, (60 + expected_step.0, 60 + expected_step.1));
        }
    }

    #[test]
    fn wasd_respects_toggle_and_opposites_cancel() {
        let mut kb = KbScroll::default();
        kb.set(ScrollKey::W, true);
        kb.set(ScrollKey::D, true);
        assert_eq!(kb.direction(true), Some(Dir8::UpRight));
        assert_eq!(kb.direction(false), None);

        // Opposite keys cancel out.
        kb.set(ScrollKey::S, true);
        assert_eq!(kb.direction(true), Some(Dir8::Right));
        kb.set(ScrollKey::A, true);
        assert_eq!(kb.direction(true), None);

        // Clear releases everything.
        kb.clear();
        assert!(kb.is_empty());
        assert_eq!(kb.direction(true), None);
    }
}

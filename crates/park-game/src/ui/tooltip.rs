//! Tooltips (`interface.md`, Tooltips, as corrected by R12): the caption in font B (Arial 12
//! regular) black on white in a box 4 pixels larger than the text, centred on the control,
//! its top 5 px below the control's bottom (or at the control's top − 19 for the Identa-Species
//! answer buttons only), and clamped to leave one free pixel at the right and bottom edges.

use park_platform::Framebuffer;

use super::{Rect, colour, fill};
use crate::text::{FontId, Fonts};

/// Gap between a control's bottom edge and its tooltip.
pub const BELOW_GAP: i32 = 5;
/// For the controls that put their tooltip above (the PDA's Identa-Species answer buttons,
/// 3F), the box's top is this far above the control's top.
pub const ABOVE_GAP: i32 = 19;
/// Distance kept from the right and bottom screen edges: a box that would reach the edge
/// ends one pixel before it (R12; a card's tooltip ends on row 478).
pub const EDGE_MARGIN: i32 = 1;
/// The tooltip font.
pub const FONT: FontId = FontId::B;

/// A control's caption, as the screen under the pointer reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    /// Identifies the control: a new key means the pointer moved to another control.
    pub key: u32,
    /// The control's rectangle.
    pub anchor: Rect,
    pub text: String,
    /// Only the Identa-Species answer buttons put the tooltip above.
    pub above: bool,
}

/// What the shell keeps between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tooltip {
    current: Option<Tip>,
    /// Hidden after a click until the pointer moves to another control.
    dismissed: bool,
    /// Optional shell-time expiry (used for timed touch tap / long-press captions).
    expires_at: Option<u64>,
}

impl Tooltip {
    /// The pointer is now over `tip` (or over no captioned control).
    pub fn hover(&mut self, tip: Option<Tip>) {
        let same = match (&self.current, &tip) {
            (Some(a), Some(b)) => a.key == b.key,
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.dismissed = false;
            self.expires_at = None;
        }
        self.current = tip;
    }

    /// Shows `tip` until `expires_at` (shell time in ms), used for touch selection and long-press.
    pub fn show_timed(&mut self, tip: Tip, expires_at: u64) {
        self.current = Some(tip);
        self.dismissed = false;
        self.expires_at = Some(expires_at);
    }

    /// Expires a timed tooltip once `now` passes its deadline.
    pub fn update(&mut self, now: u64) {
        if self.expires_at.is_some_and(|until| now >= until) {
            self.clear();
        }
    }

    /// Hides the tooltip until the pointer moves to another control (a tool, card or tab
    /// was chosen).
    pub fn dismiss(&mut self) {
        self.dismissed = true;
        self.expires_at = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The tooltip to show, if any.
    pub fn visible(&self) -> Option<&Tip> {
        self.current.as_ref().filter(|_| !self.dismissed)
    }

    pub fn draw(&self, fb: &mut Framebuffer, fonts: &Fonts) {
        let Some(tip) = self.visible() else { return };
        let (w, h) = (fonts.width(FONT, &tip.text), fonts.line_height(FONT));
        let screen = Rect::of(fb);
        let r = place(tip, w, h, screen);
        fill(fb, r, colour::WHITE);
        fonts.draw(fb, FONT, r.x + 2, r.y + 2, &tip.text, colour::BLACK);
    }
}

/// The tooltip box for text of `w` × `h` pixels.
pub fn place(tip: &Tip, w: i32, h: i32, screen: Rect) -> Rect {
    let (bw, bh) = (w + 4, h + 4);
    // Centre minus half the box, each halved on its own (matches the original on even and
    // odd widths).
    let x = tip.anchor.x + tip.anchor.width / 2 - bw / 2;
    let y = if tip.above { tip.anchor.y - ABOVE_GAP } else { tip.anchor.bottom() + BELOW_GAP };
    let x = x.min(screen.right() - EDGE_MARGIN - bw).max(screen.x);
    let y = y.min(screen.bottom() - EDGE_MARGIN - bh).max(screen.y);
    Rect::new(x, y, bw, bh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tip(anchor: Rect, above: bool) -> Tip {
        Tip { key: 1, anchor, text: "Net".into(), above }
    }

    #[test]
    fn centred_below_and_kept_on_screen() {
        let screen = Rect::new(0, 0, 640, 480);
        let r = place(&tip(Rect::new(100, 100, 40, 40), false), 20, 18, screen);
        assert_eq!(r, Rect::new(108, 145, 24, 22));
        // Above: the top at the control's top − 19 (an 18 px box then ends 1 px above it).
        let r = place(&tip(Rect::new(100, 100, 40, 40), true), 20, 14, screen);
        assert_eq!(r, Rect::new(108, 81, 24, 18));
        // Observed in the original: the Computer button's tooltip (58 px) isn't pushed.
        let r = place(&tip(Rect::new(587, 310, 43, 44), false), 54, 14, screen);
        assert_eq!((r.x, r.y, r.right()), (579, 359, 637));
        // A card's tooltip is pushed up to end on row 478.
        let r = place(&tip(Rect::new(63, 412, 54, 68), false), 61, 14, screen);
        assert_eq!((r.x, r.y, r.bottom()), (58, 461, 479));
        let r = place(&tip(Rect::new(-30, 470, 10, 10), false), 60, 18, screen);
        assert_eq!((r.x, r.bottom()), (0, 479));
    }

    #[test]
    fn dismissed_until_the_pointer_moves_to_another_control() {
        let mut t = Tooltip::default();
        let a = tip(Rect::new(0, 0, 10, 10), false);
        let b = Tip { key: 2, ..a.clone() };
        t.hover(Some(a.clone()));
        assert!(t.visible().is_some());
        t.dismiss();
        t.hover(Some(a.clone()));
        assert!(t.visible().is_none());
        t.hover(Some(b));
        assert!(t.visible().is_some());
        t.hover(None);
        assert!(t.visible().is_none());
        t.hover(Some(a));
        assert!(t.visible().is_some());
    }
}

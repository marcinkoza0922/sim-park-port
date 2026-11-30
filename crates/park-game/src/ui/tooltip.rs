//! Tooltips (`interface.md`, Tooltips): the caption in font B, black on white, in a box 4
//! pixels larger than the text, centred on the control 5 px below it (or 19 px above it), kept
//! on screen.

use park_platform::Framebuffer;

use super::{Rect, colour, fill, frame};
use crate::text::{FontId, Fonts};

/// Gap between a control's bottom edge and its tooltip.
pub const BELOW_GAP: i32 = 5;
/// Gap above a control for the controls that put their tooltip above.
pub const ABOVE_GAP: i32 = 19;
/// Distance kept from the right and bottom screen edges.
pub const EDGE_MARGIN: i32 = 5;

/// A control's caption, as the screen under the pointer reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    /// Identifies the control: a new key means the pointer moved to another control.
    pub key: u32,
    /// The control's rectangle.
    pub anchor: Rect,
    pub text: String,
    pub above: bool,
}

/// What the shell keeps between frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tooltip {
    current: Option<Tip>,
    /// Hidden after a click until the pointer moves to another control.
    dismissed: bool,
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
        }
        self.current = tip;
    }

    /// Hides the tooltip until the pointer moves to another control (a tool, card or tab
    /// was chosen).
    pub fn dismiss(&mut self) {
        self.dismissed = true;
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
        let (w, h) = (fonts.width(FontId::B, &tip.text), fonts.line_height(FontId::B));
        let screen = Rect::of(fb);
        let r = place(tip, w, h, screen);
        fill(fb, r, colour::WHITE);
        frame(fb, r, colour::BLACK);
        fonts.draw(fb, FontId::B, r.x + 2, r.y + 2, &tip.text, colour::BLACK);
    }
}

/// The tooltip box for text of `w` × `h` pixels.
pub fn place(tip: &Tip, w: i32, h: i32, screen: Rect) -> Rect {
    let (bw, bh) = (w + 4, h + 4);
    let x = tip.anchor.x + (tip.anchor.width - bw) / 2;
    let y = if tip.above { tip.anchor.y - ABOVE_GAP - bh } else { tip.anchor.bottom() + BELOW_GAP };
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
        let r = place(&tip(Rect::new(100, 100, 40, 40), true), 20, 18, screen);
        assert_eq!(r, Rect::new(108, 59, 24, 22));
        // The tool column's right edge: pushed left to 5 px from the screen edge.
        let r = place(&tip(Rect::new(620, 100, 40, 40), false), 60, 18, screen);
        assert_eq!(r.right(), 635);
        let r = place(&tip(Rect::new(-30, 470, 10, 10), false), 60, 18, screen);
        assert_eq!((r.x, r.bottom()), (0, 475));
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

//! Where the park view's controls sit (`interface.md`, Park view layout), computed from the
//! park view's rectangle so a larger view (roadmap D6) moves them with its edges. For the
//! 640 × 480 view every rectangle equals the spec's.

use crate::ui::Rect;

/// Tool and category buttons.
pub const BUTTON_W: i32 = 43;
pub const BUTTON_H: i32 = 44;
/// Row pitch of both columns.
pub const ROW: i32 = 46;
pub const TOOL_COUNT: usize = 5;
pub const CATEGORY_COUNT: usize = 7;
/// The category column's height: seven rows, the last without its 2 px gap.
const CATEGORY_COLUMN_H: i32 = ROW * 7 - 2;
/// Compass image side.
pub const COMPASS: i32 = 85;
/// Card size and the strip's slot width.
pub const CARD_W: i32 = 54;
pub const CARD_H: i32 = 68;
/// First card's x from the view's left edge.
pub const CARD_X0: i32 = 63;
/// Page arrows' x from the view's left edge, and their width.
pub const ARROW_X: i32 = 30;
pub const ARROW_W: i32 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParkLayout {
    /// The park view's area in the framebuffer.
    pub view: Rect,
}

impl ParkLayout {
    pub fn new(view: Rect) -> Self {
        Self { view }
    }

    /// The date and money panel, sprite 64.
    pub fn panel(&self) -> Rect {
        Rect::new(self.view.x + 8, self.view.y + 8, 99, 35)
    }

    /// The season icon's top-left.
    pub fn season(&self) -> (i32, i32) {
        (self.view.x + 11, self.view.y + 11)
    }

    /// The compass image, 8 px from the top and right edges.
    pub fn compass(&self) -> Rect {
        Rect::new(self.view.right() - 8 - COMPASS, self.view.y + 8, COMPASS, COMPASS)
    }

    /// The compass centre (half the image width, rounded down, from its top-left).
    pub fn compass_centre(&self) -> (i32, i32) {
        let c = self.compass();
        (c.x + COMPASS / 2, c.y + COMPASS / 2)
    }

    /// Tool button `i` (0 net … 4 computer): right-aligned 10 px from the edge, the column
    /// centred vertically.
    pub fn tool(&self, i: usize) -> Rect {
        let column = ROW * (5 - 1) + BUTTON_H;
        let top = self.view.y + (self.view.height - column) / 2;
        let i = i32::try_from(i).unwrap_or(0);
        Rect::new(self.view.right() - 10 - BUTTON_W, top + ROW * i, BUTTON_W, BUTTON_H)
    }

    /// The top of category row 0: the 320 px column centred vertically.
    fn category_top(&self) -> i32 {
        self.view.y + (self.view.height - CATEGORY_COLUMN_H) / 2
    }

    /// Category row `i`'s show/hide toggle.
    pub fn toggle(&self, i: usize) -> Rect {
        let y = self.category_top() + ROW * i32::try_from(i).unwrap_or(0);
        Rect::new(self.view.x, y + 14, 11, 15)
    }

    /// Category row `i`'s button.
    pub fn category(&self, i: usize) -> Rect {
        let y = self.category_top() + ROW * i32::try_from(i).unwrap_or(0);
        Rect::new(self.view.x + 11, y, BUTTON_W, 43)
    }

    /// Cards per page: the 54 px slots that fit across the view, less one.
    pub fn cards_per_page(&self) -> usize {
        usize::try_from(self.view.width / CARD_W - 1).unwrap_or(1).max(1)
    }

    pub fn card_top(&self) -> i32 {
        self.view.bottom() - CARD_H
    }

    /// Card slot `i` on the current page.
    pub fn card(&self, i: usize) -> Rect {
        let x = self.view.x + CARD_X0 + CARD_W * i32::try_from(i).unwrap_or(0);
        Rect::new(x, self.card_top(), CARD_W, CARD_H)
    }

    /// The page arrows: the inactive pair, page up, page down.
    pub fn arrows(&self) -> Rect {
        Rect::new(self.view.x + ARROW_X, self.view.bottom() - 64, ARROW_W, 60)
    }

    pub fn page_up(&self) -> Rect {
        let a = self.arrows();
        Rect::new(a.x, a.y, ARROW_W, 30)
    }

    pub fn page_down(&self) -> Rect {
        let a = self.arrows();
        Rect::new(a.x, a.y + 30, ARROW_W, 30)
    }

    /// The whole strip for `n` cards on the page: arrows plus cards.
    pub fn strip(&self, n: usize) -> Rect {
        let right = self.view.x + CARD_X0 + CARD_W * i32::try_from(n).unwrap_or(0);
        let x = self.view.x + ARROW_X;
        Rect::new(x, self.card_top(), right - x, CARD_H)
    }

    /// The new-mail flag's top-left (sprite 312, 25 × 17).
    pub fn mail(&self) -> (i32, i32) {
        (self.view.x + 10, self.view.bottom() - 30)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::ltrb;

    #[test]
    fn matches_the_spec_at_640_by_480() {
        let l = ParkLayout::new(Rect::new(0, 0, 640, 480));
        assert_eq!(l.panel(), ltrb(8, 8, 107, 43));
        assert_eq!(l.season(), (11, 11));
        assert_eq!(l.compass(), ltrb(547, 8, 632, 93));
        assert_eq!(l.compass_centre(), (589, 50));
        let ys: Vec<i32> = (0..5).map(|i| l.tool(i).y).collect();
        assert_eq!(ys, [126, 172, 218, 264, 310]);
        assert_eq!(l.tool(0).x, 587);
        assert_eq!(l.tool(4).bottom(), 354);
        assert_eq!(l.category(0), ltrb(11, 80, 54, 123));
        assert_eq!(l.toggle(0), ltrb(0, 94, 11, 109));
        assert_eq!(l.category(6).y, 80 + 6 * 46);
        assert_eq!(l.category(6).y + 46 - 2, 400, "column ends at 400");
        assert_eq!(l.cards_per_page(), 10);
        assert_eq!(l.card(0), ltrb(63, 412, 117, 480));
        assert_eq!(l.card(9).right(), 603);
        assert_eq!(l.arrows(), ltrb(30, 416, 55, 476));
        assert_eq!(l.page_up(), ltrb(30, 416, 55, 446));
        assert_eq!(l.page_down(), ltrb(30, 446, 55, 476));
        assert_eq!(l.strip(3), ltrb(30, 412, 225, 480));
        assert_eq!(l.mail(), (10, 450));
    }

    #[test]
    fn follows_a_larger_view() {
        let l = ParkLayout::new(Rect::new(0, 0, 1024, 768));
        assert_eq!(l.compass().right(), 1024 - 8);
        assert_eq!(l.tool(0).right(), 1024 - 10);
        assert_eq!(l.tool(2).y + BUTTON_H / 2, 768 / 2);
        assert_eq!(l.card(0).bottom(), 768);
        assert_eq!(l.cards_per_page(), 17);
    }
}

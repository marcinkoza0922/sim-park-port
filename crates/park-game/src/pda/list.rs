//! The PDA's scrolling lists (`pda.md` §1): rows one font-0 height + 1 px tall in two
//! alternating colours, an 18 px scroll bar on the right edge (arrows that repeat while held,
//! a thumb between them), optional hover highlighting. Only complete rows show items.

use park_platform::Framebuffer;

use crate::common::Common;
use crate::text::{FontId, Fonts};
use crate::ui::{Rect, fill};

/// Width of the scroll bar.
pub const BAR: i32 = 18;
/// Scroll sprites (up, down, thumb) of every list but the email list's.
pub const SCROLL: [u32; 3] = [310, 311, 318];
/// The email list's lighter set.
pub const EMAIL_SCROLL: [u32; 3] = [335, 336, 334];
/// A held arrow gets one tick per frame of this length (`pda.md` §1, R13 question 9).
const FRAME_MS: u64 = 125;
/// A tick needs at least this long since the previous one (or the press).
const TICK_GAP_MS: u64 = 30;
/// Ticks 1–5 do nothing; this one and every later one scroll a row.
const FIRST_SCROLLING_TICK: u32 = 6;
/// Vertical finger movement before a list touch becomes a content scroll instead of a tap.
const DRAG_SLOP: i32 = 8;
/// Extra horizontal touch-hit padding to the left of the scrollbar when scrollable in touch mode.
const TOUCH_BAR_EXTRA_W: i32 = 10;

/// Active vertical finger-drag on the list rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ContentDrag {
    start_y: i32,
    last_y: i32,
    acc_px: i32,
    dragged: bool,
    pending: Option<usize>,
}

/// A held arrow (`pda.md` §1): the direction (−1 up, +1 down), the time of the last tick (or
/// the press), the ticks so far and the next frame. Frames are taken on a 125 ms grid of shell
/// time; the original's frames have a phase of their own, which a press can't see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    dir: i32,
    last: u64,
    ticks: u32,
    next_frame: u64,
}

/// A list's colours: row backgrounds *A* (first item) and *B*, and the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    pub a: u8,
    pub b: u8,
    pub text: u8,
    pub hover: bool,
    pub scroll: [u32; 3],
    /// Item rows start with *B* (observed on the Species Checklist only; the empty rows
    /// below keep *A* on even rows).
    pub items_from_b: bool,
}

/// What a press on the list hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Item(usize),
    /// The scroll bar (the list may have moved).
    Bar,
    Miss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    pub rect: Rect,
    pub style: Style,
    pub len: usize,
    /// The first item shown.
    pub top: usize,
    pub row_h: i32,
    /// Draw no rows, only the scroll bar (Identa-Species with nothing to identify).
    pub blank: bool,
    /// A held arrow.
    held: Option<Held>,
    /// Dragging the scrollbar thumb: grab offset (`pointer_y - thumb_y`).
    dragging: Option<i32>,
    /// Finger-dragging the list content vertically.
    content_drag: Option<ContentDrag>,
}

impl List {
    pub fn new(rect: Rect, style: Style, len: usize, fonts: &Fonts) -> Self {
        let row_h = fonts.line_height(FontId::A) + 1;
        Self {
            rect,
            style,
            len,
            top: 0,
            row_h,
            blank: false,
            held: None,
            dragging: None,
            content_drag: None,
        }
    }

    /// Complete rows that fit.
    pub fn rows(&self) -> usize {
        usize::try_from(self.rect.height / self.row_h.max(1)).unwrap_or(0)
    }

    pub fn max_top(&self) -> usize {
        self.len.saturating_sub(self.rows())
    }

    pub fn scrollable(&self) -> bool {
        self.len > self.rows()
    }

    /// Row slot `slot` (0 = top), without the scroll bar.
    pub fn row_rect(&self, slot: usize) -> Rect {
        let y = self.rect.y + self.row_h * i32::try_from(slot).unwrap_or(0);
        Rect::new(self.rect.x, y, self.rect.width - BAR - 1, self.row_h)
    }

    /// The item under (`x`, `y`), if a complete row holds one there.
    pub fn item_at(&self, x: i32, y: i32) -> Option<usize> {
        let slot = (0..self.rows()).find(|&s| self.row_rect(s).contains(x, y))?;
        let item = self.top + slot;
        (item < self.len).then_some(item)
    }

    fn up(&self) -> Rect {
        Rect::new(self.rect.right() - BAR, self.rect.y, BAR, BAR)
    }

    fn down(&self) -> Rect {
        Rect::new(self.rect.right() - BAR, self.rect.bottom() - BAR, BAR, BAR)
    }

    fn bar(&self) -> Rect {
        Rect::new(self.rect.right() - BAR, self.rect.y, BAR, self.rect.height)
    }

    /// The thumb's top: the track between the arrows, in proportion to the first item shown.
    fn thumb_y(&self) -> i32 {
        let first = self.rect.y + BAR;
        let last = self.rect.bottom() - 2 * BAR;
        let max = i32::try_from(self.max_top()).unwrap_or(1).max(1);
        let top = i32::try_from(self.top).unwrap_or(0);
        first + (last - first) * top / max
    }

    /// The scrollbar thumb rectangle, when the list is scrollable.
    #[cfg(test)]
    pub fn thumb_rect(&self) -> Option<Rect> {
        self.scrollable().then(|| Rect::new(self.rect.right() - BAR, self.thumb_y(), BAR, BAR))
    }

    /// Whether the scrollbar thumb is currently being dragged.
    #[cfg(test)]
    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    pub fn scroll(&mut self, by: i32) {
        let top = i64::try_from(self.top).unwrap_or(0) + i64::from(by);
        let max = i64::try_from(self.max_top()).unwrap_or(0);
        self.top = usize::try_from(top.clamp(0, max)).unwrap_or(0);
    }

    /// Mouse wheel at (`x`, `y`): scrolls by `rows` if the pointer is inside this list.
    pub fn wheel(&mut self, x: i32, y: i32, rows: i32) -> bool {
        if !self.rect.contains(x, y) || !self.scrollable() {
            return false;
        }
        self.scroll(rows);
        true
    }

    /// A press at (`x`, `y`) at shell time `now` (desktop semantics: clickable items fire
    /// immediately on press).
    #[cfg(test)]
    pub fn press(&mut self, x: i32, y: i32, now: u64) -> Hit {
        self.press_mode(x, y, now, false, true)
    }

    /// A press at (`x`, `y`) with touch-mode and clickability awareness.
    ///
    /// In `touch_mode` (or for non-clickable lists like Checklist/Census), dragging vertically
    /// inside the rows area scrolls smoothly; for clickable lists in `touch_mode`, tapping an
    /// item without dragging delivers the item from [`Self::release_item`].
    pub fn press_mode(
        &mut self,
        x: i32,
        y: i32,
        now: u64,
        touch_mode: bool,
        clickable: bool,
    ) -> Hit {
        if !self.rect.contains(x, y) {
            return Hit::Miss;
        }
        let bar = if touch_mode && self.scrollable() {
            let extra = TOUCH_BAR_EXTRA_W.min((self.rect.width - BAR).max(0));
            Rect::new(self.rect.right() - BAR - extra, self.rect.y, BAR + extra, self.rect.height)
        } else {
            self.bar()
        };
        if bar.contains(x, y) {
            let dir = if y < self.rect.y + BAR {
                -1
            } else if y >= self.rect.bottom() - BAR {
                1
            } else {
                if self.scrollable() {
                    if touch_mode {
                        self.dragging = Some(BAR / 2);
                        self.moved(y);
                    } else {
                        let thumb = self.thumb_y();
                        if y >= thumb && y < thumb + BAR {
                            self.dragging = Some(y - thumb);
                        } else if y < thumb {
                            self.scroll(-1);
                        } else {
                            self.scroll(1);
                        }
                    }
                }
                return Hit::Bar;
            };
            // The press scrolls a row at once; holding repeats (`update`).
            self.scroll(dir);
            let next_frame = (now / FRAME_MS + 1) * FRAME_MS;
            self.held = Some(Held { dir, last: now, ticks: 0, next_frame });
            return Hit::Bar;
        }
        if self.scrollable() && (touch_mode || !clickable) {
            let pending = if clickable { self.item_at(x, y) } else { None };
            self.content_drag =
                Some(ContentDrag { start_y: y, last_y: y, acc_px: 0, dragged: false, pending });
            return Hit::Bar;
        }
        self.item_at(x, y).map_or(Hit::Miss, Hit::Item)
    }

    /// Pointer movement while dragging the scrollbar thumb or finger-scrolling list rows.
    pub fn moved(&mut self, y: i32) {
        if let Some(grab) = self.dragging {
            if !self.scrollable() {
                self.top = 0;
                return;
            }
            let first = self.rect.y + BAR;
            let last = self.rect.bottom() - 2 * BAR;
            let span = last - first;
            if span <= 0 {
                self.top = 0;
                return;
            }
            let desired = (y - grab).clamp(first, last);
            let max = i64::try_from(self.max_top()).unwrap_or(0);
            let num = i64::from(desired - first) * max + i64::from(span) / 2;
            self.top = usize::try_from((num / i64::from(span)).clamp(0, max)).unwrap_or(0);
            return;
        }
        if let Some(mut d) = self.content_drag {
            if d.dragged {
                d.acc_px += d.last_y - y;
                d.last_y = y;
            } else if (y - d.start_y).abs() >= DRAG_SLOP {
                d.dragged = true;
                d.acc_px = d.start_y - y;
                d.last_y = y;
            }
            if d.dragged {
                let step = self.row_h.max(1);
                let rows = d.acc_px / step;
                if rows != 0 {
                    d.acc_px -= rows * step;
                    self.scroll(rows);
                }
            }
            self.content_drag = Some(d);
        }
    }

    /// Releases any held arrow, thumb drag, or content drag. Returns the tapped item index if a
    /// touch press on a clickable list ended without scrolling.
    pub fn release_item(&mut self) -> Option<usize> {
        self.held = None;
        self.dragging = None;
        self.content_drag.take().and_then(|d| (!d.dragged).then_some(d.pending).flatten())
    }

    /// Cancels any active drag without firing a pending tap.
    pub fn cancel(&mut self) {
        self.held = None;
        self.dragging = None;
        self.content_drag = None;
    }

    pub fn release(&mut self) {
        let _ = self.release_item();
    }

    /// Repeats a held arrow: one tick per frame up to `now`, at least 30 ms after the last
    /// tick (or the press); the sixth tick and every later one scroll a row. So the first
    /// repeat comes about 0.65–0.78 s after the press, then 8 rows a second.
    pub fn update(&mut self, now: u64) {
        while let Some(mut h) = self.held
            && now >= h.next_frame
        {
            let frame = h.next_frame;
            h.next_frame += FRAME_MS;
            if frame - h.last >= TICK_GAP_MS {
                h.last = frame;
                h.ticks += 1;
                if h.ticks >= FIRST_SCROLLING_TICK {
                    self.scroll(h.dir);
                }
            }
            self.held = Some(h);
        }
    }

    /// Draws the rows and the scroll bar, and each visible item through `item(fb, index,
    /// row, text colour)`. With hover highlighting, the row under `pointer` is filled in the
    /// text colour and its text drawn in colour *A*.
    pub fn draw(
        &self,
        fb: &mut Framebuffer,
        c: &Common,
        pointer: (i32, i32),
        mut item: impl FnMut(&mut Framebuffer, usize, Rect, u8),
    ) {
        let s = self.style;
        let hovered = if s.hover { self.item_at(pointer.0, pointer.1) } else { None };
        // Only complete rows are drawn; the rest of the rectangle shows the page behind.
        for slot in (0..self.rows()).filter(|_| !self.blank) {
            let r = self.row_rect(slot);
            let index = self.top + slot;
            if index >= self.len {
                fill(fb, r, if slot.is_multiple_of(2) { s.a } else { s.b });
                continue;
            }
            let (bg, text) = if hovered == Some(index) {
                (s.text, s.a)
            } else {
                (if index.is_multiple_of(2) == s.items_from_b { s.b } else { s.a }, s.text)
            };
            fill(fb, r, bg);
            item(fb, index, r, text);
        }
        // The scroll bar's track is filled in colour A.
        fill(fb, self.bar(), s.a);
        let [up, down, thumb] = s.scroll;
        let (u, d) = (self.up(), self.down());
        c.sprite(fb, up, u.x, u.y);
        c.sprite(fb, down, d.x, d.y);
        if self.scrollable() {
            c.sprite(fb, thumb, u.x, self.thumb_y());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::ltrb;

    fn list(len: usize) -> List {
        let style = Style { a: 1, b: 2, text: 3, hover: true, scroll: SCROLL, items_from_b: false };
        List {
            rect: ltrb(83, 90, 558, 372),
            style,
            len,
            top: 0,
            row_h: 15,
            blank: false,
            held: None,
            dragging: None,
            content_drag: None,
        }
    }

    #[test]
    fn rows_paging_and_hits() {
        let mut l = list(30);
        assert_eq!(l.rows(), 18, "the email list shows 18 complete rows");
        assert_eq!(l.max_top(), 12);
        assert_eq!(l.row_rect(0), ltrb(83, 90, 539, 105));
        assert_eq!(l.press(100, 106, 0), Hit::Item(1));
        assert_eq!(l.press(100, 365, 0), Hit::Miss, "below the last complete row");
        assert_eq!(l.press(545, 95, 0), Hit::Bar);
        assert_eq!(l.top, 0, "already at the top");
        assert_eq!(l.press(545, 365, 0), Hit::Bar);
        assert_eq!(l.top, 1, "the press scrolls a row");
        // Frames at 125, 250, … are ticks 1, 2, …; the sixth (750 ms) scrolls.
        l.update(749);
        assert_eq!(l.top, 1);
        l.update(750);
        assert_eq!(l.top, 2, "first repeat at the sixth tick");
        l.update(1_000);
        assert_eq!(l.top, 4, "then one row per frame");
        l.release();
        l.update(10_000);
        assert_eq!(l.top, 4);
        assert_eq!(l.press(100, 91, 0), Hit::Item(4));
        // The track scrolls one row towards the press, and doesn't repeat.
        assert_eq!(l.press(545, 300, 0), Hit::Bar);
        assert_eq!(l.top, 5);
        l.update(10_000);
        assert_eq!(l.top, 5);
        assert_eq!(l.press(545, 120, 0), Hit::Bar);
        assert_eq!(l.top, 4);
    }

    #[test]
    fn the_first_tick_needs_30_ms_after_the_press() {
        // A press 100 ms into a frame: the frame 25 ms later is no tick, so the sixth tick is
        // the frame at 875 ms, 775 ms after the press.
        let mut l = list(30);
        l.press(545, 365, 100);
        l.update(874);
        assert_eq!(l.top, 1);
        l.update(875);
        assert_eq!(l.top, 2);
        // A press 90 ms before a frame: the first repeat 715 ms after it.
        let mut l = list(30);
        l.press(545, 365, 160);
        l.update(874);
        assert_eq!(l.top, 1);
        l.update(875);
        assert_eq!(l.top, 2);
    }

    #[test]
    fn short_lists_dont_scroll() {
        let mut l = list(3);
        assert!(!l.scrollable());
        assert_eq!(l.thumb_rect(), None);
        l.scroll(5);
        assert_eq!(l.top, 0);
        assert_eq!(l.item_at(100, 140), None, "no item in that row");
        assert_eq!(l.press(545, 115, 0), Hit::Bar);
        assert!(!l.is_dragging());
        l.moved(300);
        assert_eq!(l.top, 0);
    }

    #[test]
    fn thumb_dragging_maps_pointer_clamps_and_releases() {
        let mut l = list(30); // rows = 18, max_top = 12
        let thumb = l.thumb_rect().expect("scrollable list has a thumb");
        assert_eq!(thumb, Rect::new(540, 108, 18, 18));
        // Grab the middle of the thumb (offset 9).
        assert_eq!(l.press(thumb.x + 5, thumb.y + 9, 0), Hit::Bar);
        assert!(l.is_dragging());
        assert_eq!(l.top, 0);
        // Drag to halfway down the track: first = 108, last = 336, span = 228, mid = 222.
        l.moved(222 + 9);
        assert_eq!(l.top, 6);
        // Drag past the bottom: clamps to max_top.
        l.moved(500);
        assert_eq!(l.top, 12);
        // Drag back up past the top: clamps to 0.
        l.moved(0);
        assert_eq!(l.top, 0);
        // Drag partway down again.
        l.moved(108 + 228 / 4 + 9);
        assert_eq!(l.top, 3);
        // Release stops dragging; subsequent moves do nothing.
        l.release();
        assert!(!l.is_dragging());
        l.moved(350);
        assert_eq!(l.top, 3);
    }

    #[test]
    fn mouse_wheel_scrolls_inside_list_and_clamps() {
        let mut l = list(30); // max_top = 12
        assert!(!l.wheel(10, 10, 3), "outside list does nothing");
        assert_eq!(l.top, 0);
        assert!(l.wheel(120, 150, 3));
        assert_eq!(l.top, 3);
        assert!(l.wheel(120, 150, -5));
        assert_eq!(l.top, 0);
        assert!(l.wheel(120, 150, 20));
        assert_eq!(l.top, 12);
    }
}

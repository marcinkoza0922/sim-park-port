//! Screen regions, derived from the framebuffer size.

use park_platform::{Point, Size};

use crate::font::{GLYPH, LINE};

pub const HEADER_H: i32 = 12;
pub const FOOTER_H: i32 = 2 * LINE + 4;
/// Room for "sprite   38401 123" plus margins.
pub const LIST_W: i32 = 19 * GLYPH;
/// Top of the first list row, relative to the list.
pub const LIST_PAD: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, p: Point) -> bool {
        (self.x..self.x + self.w).contains(&p.x) && (self.y..self.y + self.h).contains(&p.y)
    }

    pub fn width(&self) -> u32 {
        u32::try_from(self.w).unwrap_or(0)
    }

    pub fn height(&self) -> u32 {
        u32::try_from(self.h).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub header: Rect,
    pub footer: Rect,
    /// Empty when the list is hidden.
    pub list: Rect,
    pub main: Rect,
    /// Visible list rows.
    pub rows: usize,
}

impl Layout {
    pub fn new(size: Size, show_list: bool) -> Self {
        let w = i32::try_from(size.width).unwrap_or(i32::MAX);
        let h = i32::try_from(size.height).unwrap_or(i32::MAX);
        let body_h = (h - HEADER_H - FOOTER_H).max(0);
        let list_w = if show_list { LIST_W.min(w) } else { 0 };
        let list = Rect::new(0, HEADER_H, list_w, body_h);
        let rows =
            if show_list { usize::try_from((body_h - LIST_PAD) / LINE).unwrap_or(0) } else { 0 };
        Self {
            header: Rect::new(0, 0, w, HEADER_H.min(h)),
            footer: Rect::new(0, h - FOOTER_H, w, FOOTER_H),
            list,
            main: Rect::new(list_w, HEADER_H, w - list_w, body_h),
            rows,
        }
    }

    /// The list row under `p` (0 = the first visible row).
    pub fn list_row(&self, p: Point) -> Option<usize> {
        if !self.list.contains(p) {
            return None;
        }
        let row = usize::try_from((p.y - self.list.y - LIST_PAD) / LINE).ok()?;
        (p.y >= self.list.y + LIST_PAD && row < self.rows).then_some(row)
    }

    /// The palette view's 16 × 16 grid: origin and cell size, centred in the main area.
    pub fn palette_grid(&self) -> (Point, i32) {
        let cell = (self.main.w.min(self.main.h) / 16).max(1);
        let x = self.main.x + (self.main.w - cell * 16) / 2;
        let y = self.main.y + (self.main.h - cell * 16) / 2;
        (Point::new(x, y), cell)
    }

    /// The palette index under `p` in the palette view.
    pub fn palette_cell(&self, p: Point) -> Option<u8> {
        let (origin, cell) = self.palette_grid();
        let (cx, cy) = ((p.x - origin.x).div_euclid(cell), (p.y - origin.y).div_euclid(cell));
        if (0..16).contains(&cx) && (0..16).contains(&cy) {
            u8::try_from(cy * 16 + cx).ok()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_tile_the_screen() {
        let l = Layout::new(Size::DEFAULT, true);
        assert_eq!(l.header, Rect::new(0, 0, 640, 12));
        assert_eq!(l.footer, Rect::new(0, 456, 640, 24));
        assert_eq!(l.list, Rect::new(0, 12, 152, 444));
        assert_eq!(l.main, Rect::new(152, 12, 488, 444));
        assert_eq!(l.rows, 44);
        assert_eq!(l.list_row(Point::new(5, 14)), Some(0));
        assert_eq!(l.list_row(Point::new(5, 24)), Some(1));
        assert_eq!(l.list_row(Point::new(5, 13)), None);
        assert_eq!(l.list_row(Point::new(200, 30)), None);
        let hidden = Layout::new(Size::DEFAULT, false);
        assert_eq!((hidden.main.x, hidden.main.w, hidden.rows), (0, 640, 0));
    }

    #[test]
    fn palette_cells() {
        let l = Layout::new(Size::DEFAULT, false);
        let (origin, cell) = l.palette_grid();
        assert_eq!((origin, cell), (Point::new(104, 18), 27));
        assert_eq!(l.palette_cell(origin), Some(0));
        assert_eq!(
            l.palette_cell(Point::new(origin.x + 27 * 15 + 26, origin.y + 27 * 15)),
            Some(255)
        );
        assert_eq!(l.palette_cell(Point::new(origin.x - 1, origin.y)), None);
    }
}

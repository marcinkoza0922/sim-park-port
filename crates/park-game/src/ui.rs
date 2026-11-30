//! Interface building blocks: rectangles, labels, sprites, tooltips, message boxes and the
//! menu bar.

pub mod dialog;
pub mod menubar;
pub mod tooltip;

use park_assets::GameData;
use park_platform::Framebuffer;
pub use park_render::Rect;
use park_render::blit::{self, Blit};

use crate::text::{FontId, Fonts};

/// A rectangle from the spec's (left, top)–(right, bottom) form, right and bottom exclusive.
pub const fn ltrb(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect::new(left, top, right - left, bottom - top)
}

/// Horizontal alignment of a label's lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Centre,
    Right,
}

/// Vertical alignment of a label's block of lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Centre,
    Bottom,
}

/// A text label (`interface.md`, Text labels): a rectangle, a text whose "|" starts a new
/// line, a font, a colour and an alignment with a 2-pixel inset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Label<'a> {
    pub rect: Rect,
    pub text: &'a str,
    pub font: FontId,
    pub colour: u8,
    pub h: HAlign,
    pub v: VAlign,
    /// Draw the one-pixel shadow in index 0 first.
    pub shadow: bool,
}

/// Label inset on every side.
pub const LABEL_INSET: i32 = 2;

impl<'a> Label<'a> {
    /// A centred, shadowed label.
    pub const fn centred(rect: Rect, text: &'a str, font: FontId, colour: u8) -> Self {
        Self { rect, text, font, colour, h: HAlign::Centre, v: VAlign::Centre, shadow: true }
    }

    #[must_use]
    pub const fn align(mut self, h: HAlign, v: VAlign) -> Self {
        self.h = h;
        self.v = v;
        self
    }

    #[must_use]
    pub const fn plain(mut self) -> Self {
        self.shadow = false;
        self
    }

    #[must_use]
    pub const fn colour(mut self, colour: u8) -> Self {
        self.colour = colour;
        self
    }

    pub fn draw(&self, fb: &mut Framebuffer, fonts: &Fonts) {
        let inner = Rect::new(
            self.rect.x + LABEL_INSET,
            self.rect.y + LABEL_INSET,
            self.rect.width - 2 * LABEL_INSET,
            self.rect.height - 2 * LABEL_INSET,
        );
        let line_h = fonts.line_height(self.font);
        let lines: Vec<&str> = self.text.split('|').collect();
        let block = line_h * i32::try_from(lines.len()).unwrap_or(1);
        let top = match self.v {
            VAlign::Top => inner.y,
            VAlign::Centre => inner.y + (inner.height - block) / 2,
            VAlign::Bottom => inner.bottom() - block,
        };
        for (i, line) in lines.iter().enumerate() {
            let w = fonts.width(self.font, line);
            let x = match self.h {
                HAlign::Left => inner.x,
                HAlign::Centre => inner.x + (inner.width - w) / 2,
                HAlign::Right => inner.right() - w,
            };
            let y = top + line_h * i32::try_from(i).unwrap_or(0);
            if self.shadow {
                fonts.draw_shadowed(fb, self.font, x, y, line, self.colour);
            } else {
                fonts.draw(fb, self.font, x, y, line, self.colour);
            }
        }
    }
}

/// Draws sprite `id` at (`x`, `y`) (top-left = position + hotspot). Missing sprites are
/// skipped.
pub fn sprite(fb: &mut Framebuffer, data: &GameData, id: u32, x: i32, y: i32) {
    if let Some(s) = data.sprite(id) {
        blit::blit(fb, s, x, y, Blit::default());
    }
}

/// The screen rectangle of sprite `id` drawn at (`x`, `y`).
pub fn sprite_rect(data: &GameData, id: u32, x: i32, y: i32) -> Option<Rect> {
    data.sprite(id).map(|s| blit::bounds(s, x, y, false))
}

/// A one-pixel rectangle outline.
pub fn frame(fb: &mut Framebuffer, r: Rect, colour: u8) {
    if r.is_empty() {
        return;
    }
    hline(fb, r.x, r.right() - 1, r.y, colour);
    hline(fb, r.x, r.right() - 1, r.bottom() - 1, colour);
    vline(fb, r.x, r.y, r.bottom() - 1, colour);
    vline(fb, r.right() - 1, r.y, r.bottom() - 1, colour);
}

pub fn hline(fb: &mut Framebuffer, x0: i32, x1: i32, y: i32, colour: u8) {
    for x in x0.min(x1)..=x0.max(x1) {
        fb.set(x, y, colour);
    }
}

pub fn vline(fb: &mut Framebuffer, x: i32, y0: i32, y1: i32, colour: u8) {
    for y in y0.min(y1)..=y0.max(y1) {
        fb.set(x, y, colour);
    }
}

/// Fills a rectangle (clipped).
pub fn fill(fb: &mut Framebuffer, r: Rect, colour: u8) {
    let r = r.intersect(Rect::of(fb));
    if let (Ok(w), Ok(h)) = (u32::try_from(r.width), u32::try_from(r.height)) {
        fb.fill_rect(r.x, r.y, w, h, colour);
    }
}

/// Windows-style raised bevel for the port's own menus and message boxes: light grey face,
/// white top-left edge, grey and black bottom-right edges (system colours 7, 255, 248, 0).
pub fn bevel(fb: &mut Framebuffer, r: Rect) {
    fill(fb, r, colour::FACE);
    hline(fb, r.x, r.right() - 1, r.y, colour::WHITE);
    vline(fb, r.x, r.y, r.bottom() - 1, colour::WHITE);
    hline(fb, r.x, r.right() - 1, r.bottom() - 1, colour::BLACK);
    vline(fb, r.right() - 1, r.y, r.bottom() - 1, colour::BLACK);
    hline(fb, r.x + 1, r.right() - 2, r.bottom() - 2, colour::SHADOW);
    vline(fb, r.right() - 2, r.y + 1, r.bottom() - 2, colour::SHADOW);
}

/// Palette indices used by the interface (`interface.md`, Colours).
pub mod colour {
    pub const BLACK: u8 = 0;
    pub const WHITE: u8 = 255;
    /// Windows button face (system colour 7).
    pub const FACE: u8 = 7;
    /// Windows button shadow (system colour 248).
    pub const SHADOW: u8 = 248;
    /// Windows highlight for selected menu items (system colour 4, dark blue).
    pub const SELECTED: u8 = 4;
    pub const LAUNCH_TEXT: u8 = 151;
    pub const LAUNCH_HOT: u8 = 56;
    pub const LOCATION_TITLE: u8 = 173;
    pub const NAME_FIELD: u8 = 18;
    pub const PANEL_TEXT: u8 = 110;
    pub const MAP_PANEL: u8 = 93;
    pub const MAP_BORDER_INNER: u8 = 98;
    pub const MAP_BORDER_OUTER: u8 = 101;
    pub const MAGENTA: u8 = 253;
}

#[cfg(test)]
mod tests {
    use park_platform::Size;

    use super::*;

    #[test]
    fn ltrb_is_exclusive() {
        let r = ltrb(100, 110, 320, 260);
        assert_eq!((r.x, r.y, r.width, r.height), (100, 110, 220, 150));
        assert!(r.contains(319, 259));
        assert!(!r.contains(320, 200));
    }

    #[test]
    fn labels_split_lines_and_align() {
        let fonts = Fonts::new();
        let mut fb = Framebuffer::new(Size::new(200, 100));
        let label = Label::centred(ltrb(0, 0, 200, 100), "Start a|New Park", FontId::D, 151);
        label.draw(&mut fb, &fonts);
        let rows: Vec<u32> = (0..100)
            .filter(|&y| (0..200).any(|x| fb.get(x, y) == Some(151)))
            .map(|y| u32::try_from(y).unwrap())
            .collect();
        // Two lines, centred vertically around the middle.
        let (first, last) = (rows[0], rows[rows.len() - 1]);
        assert!(first > 15 && last < 85, "{first}..{last}");
        assert!(rows.windows(2).any(|w| w[1] - w[0] > 1), "a gap between the lines");
    }
}

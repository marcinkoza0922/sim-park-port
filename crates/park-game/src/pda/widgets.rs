//! PDA building blocks (`pda.md` §1): the font numbers, text labels with word wrap and line
//! spacing, the category bar, invisible buttons and tooltips.

use park_formats::object_table::Category;
use park_platform::Framebuffer;

use crate::common::Common;
use crate::text::{FontId, Fonts};
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, LABEL_INSET, Rect, VAlign, ltrb};

/// The page rectangle and its top-left, the page origin.
pub const PAGE: Rect = ltrb(69, 59, 571, 458);
pub const ORIGIN: (i32, i32) = (69, 59);
/// The 640 × 480 panel rectangle that the PDA and About box are authored in.
pub const PANEL: Rect = Rect::new(0, 0, 640, 480);

/// Offset placing the 640 × 480 panel centred inside `screen` (0, 0 at 640 × 480).
pub const fn panel_offset(screen: Rect) -> (i32, i32) {
    ((screen.width - PANEL.width) / 2, (screen.height - PANEL.height) / 2)
}

/// Runs `draw` with a 640 × 480 panel centred inside `fb`, preserving `fb` pixels behind
/// transparent areas and translating `c.pointer` into 640 × 480 coordinates. At 640 × 480 this
/// draws directly onto `fb` with zero copy.
pub fn draw_centred_panel(
    fb: &mut Framebuffer,
    c: &mut Common,
    draw: impl FnOnce(&mut Framebuffer, &Common),
) {
    let screen = Rect::of(fb);
    let (ox, oy) = panel_offset(screen);
    if ox == 0 && oy == 0 && screen == PANEL {
        draw(fb, c);
        return;
    }
    let mut sub = Framebuffer::new(park_platform::Size::DEFAULT);
    let fb_w = usize::try_from(fb.width()).unwrap_or(0);
    let fb_h = usize::try_from(fb.height()).unwrap_or(0);
    let sub_w = usize::try_from(sub.width()).unwrap_or(0);
    let sub_h = usize::try_from(sub.height()).unwrap_or(0);
    for row in 0..sub_h {
        let sy = oy + i32::try_from(row).unwrap_or(0);
        let Ok(sy) = usize::try_from(sy) else { continue };
        if sy >= fb_h {
            continue;
        }
        let dst_row = row * sub_w;
        for col in 0..sub_w {
            let sx = ox + i32::try_from(col).unwrap_or(0);
            let Ok(sx) = usize::try_from(sx) else { continue };
            if sx < fb_w
                && let (Some(&p), Some(dst)) =
                    (fb.pixels().get(sy * fb_w + sx), sub.pixels_mut().get_mut(dst_row + col))
            {
                *dst = p;
            }
        }
    }
    let saved_pointer = c.pointer;
    let saved_size = c.size;
    c.pointer = (saved_pointer.0 - ox, saved_pointer.1 - oy);
    c.size = park_platform::Size::DEFAULT;
    draw(&mut sub, c);
    c.pointer = saved_pointer;
    c.size = saved_size;
    for row in 0..sub_h {
        let sy = oy + i32::try_from(row).unwrap_or(0);
        let Ok(sy) = usize::try_from(sy) else { continue };
        if sy >= fb_h {
            continue;
        }
        let src_row = row * sub_w;
        for col in 0..sub_w {
            let sx = ox + i32::try_from(col).unwrap_or(0);
            let Ok(sx) = usize::try_from(sx) else { continue };
            if sx < fb_w
                && let (Some(&p), Some(dst)) =
                    (sub.pixels().get(src_row + col), fb.pixels_mut().get_mut(sy * fb_w + sx))
            {
                *dst = p;
            }
        }
    }
}

/// Tooltip keys: tabs, the category bar, then one range per page.
pub const TIP_TAB: u32 = 700;
pub const TIP_CATEGORY: u32 = 710;
pub const TIP_PAGE: u32 = 720;

/// The six living categories in bar order (`pda.md` §1).
pub const CATEGORIES: [Category; 6] = [
    Category::Tree,
    Category::Shrub,
    Category::GrassOrFlower,
    Category::Mammal,
    Category::Bird,
    Category::ReptileOrAmphibian,
];
pub const CATEGORY_NAMES: [&str; 6] =
    ["Trees", "Shrubs", "Grasses and Flowers", "Mammals", "Birds", "Reptiles and Amphibians"];
const CATEGORY_SPRITE: u32 = 70;
const CATEGORY_DARK: u32 = 100;
const CATEGORY_RING: u32 = 77;

/// The bar index of a category.
pub fn category_index(category: Category) -> Option<usize> {
    CATEGORIES.iter().position(|&c| c == category)
}

/// The PDA's font numbers (`pda.md`, Fonts) as the port's fonts. Semibold and black use bold,
/// like the rest of the shell (`game-shell.md`, Fonts); Times New Roman (8–13) isn't used on
/// any page.
pub fn font(number: u8) -> FontId {
    match number {
        0 | 3 => FontId::A,
        4 => FontId::Pda4,
        5 | 14 => FontId::E,
        6 => FontId::C,
        7 => FontId::D,
        15 => FontId::F,
        16 => FontId::Pda16,
        17 => FontId::Pda17,
        _ => FontId::B,
    }
}

/// A PDA label (`pda.md` §1): a rectangle, a text, a font, a colour and an alignment, no
/// shadow. "|" breaks lines; a multi-line label also word-wraps to the rectangle's width − 4.
/// Lines are one font height plus `spacing` apart and the block is aligned as a whole, each
/// line horizontally on its own, with the 2 px inset at the edges the text is aligned to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text<'a> {
    pub rect: Rect,
    pub string: &'a str,
    pub font: FontId,
    pub colour: u8,
    pub h: HAlign,
    pub v: VAlign,
    pub multi: bool,
    pub spacing: i32,
}

impl<'a> Text<'a> {
    /// A single-line label, left- and top-aligned, in PDA font `font_number`.
    pub fn new(rect: Rect, text: &'a str, font_number: u8, colour: u8) -> Self {
        Self {
            rect,
            string: text,
            font: font(font_number),
            colour,
            h: HAlign::Left,
            v: VAlign::Top,
            multi: false,
            spacing: 0,
        }
    }

    #[must_use]
    pub const fn align(mut self, h: HAlign, v: VAlign) -> Self {
        self.h = h;
        self.v = v;
        self
    }

    /// Centred both ways.
    #[must_use]
    pub const fn centred(self) -> Self {
        self.align(HAlign::Centre, VAlign::Centre)
    }

    #[must_use]
    pub const fn multi(mut self) -> Self {
        self.multi = true;
        self
    }

    #[must_use]
    pub const fn spacing(mut self, spacing: i32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Each line's pen position (left, cell top) and text.
    pub fn lines(&self, fonts: &Fonts) -> Vec<(i32, i32, String)> {
        let r = self.rect;
        let lines: Vec<String> = if self.multi {
            self.string.split('|').flat_map(|s| wrap(fonts, self.font, s, r.width - 4)).collect()
        } else {
            self.string.split('|').map(str::to_owned).collect()
        };
        let step = fonts.line_height(self.font) + self.spacing;
        let block = step * i32::try_from(lines.len()).unwrap_or(1);
        let mut y = match self.v {
            VAlign::Top => r.y + LABEL_INSET,
            VAlign::Centre => r.y + (r.height - block).div_euclid(2),
            VAlign::Bottom => r.bottom() - block - LABEL_INSET,
        };
        let mut out = Vec::with_capacity(lines.len());
        for line in lines {
            let w = fonts.width(self.font, &line);
            let x = match self.h {
                HAlign::Left => r.x + LABEL_INSET,
                HAlign::Centre => r.x + (r.width - w).div_euclid(2),
                HAlign::Right => r.right() - w - LABEL_INSET,
            };
            out.push((x, y, line));
            y += step;
        }
        out
    }

    pub fn draw(&self, fb: &mut Framebuffer, fonts: &Fonts) {
        for (x, y, line) in self.lines(fonts) {
            fonts.draw(fb, self.font, x, y, &line, self.colour);
        }
    }
}

/// Word-wraps one "|"-segment to `width` pixels: words go on a line while they fit; a line
/// break replaces the space before the word that didn't fit. A word wider than the line stays
/// whole. Leading spaces are kept (" Welcome" stays indented).
pub fn wrap(fonts: &Fonts, font: FontId, segment: &str, width: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut words = segment.split(' ');
    let mut line = words.next().unwrap_or_default().to_owned();
    for word in words {
        let candidate = format!("{line} {word}");
        if fonts.width(font, &candidate) > width && !line.trim().is_empty() {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = candidate;
        }
    }
    lines.push(line);
    lines
}

/// The rectangle of category button `i` (y 414–462, x = 164 + 53·i).
pub fn category_rect(i: usize) -> Rect {
    Rect::new(164 + 53 * i32::try_from(i).unwrap_or(0), 414, 47, 48)
}

pub fn category_at(x: i32, y: i32) -> Option<usize> {
    (0..CATEGORIES.len()).find(|&i| category_rect(i).contains(x, y))
}

/// The category bar: the buttons (dark where `dark` says so), the red ring on `selected`.
pub fn draw_category_bar(fb: &mut Framebuffer, c: &Common, selected: usize, dark: [bool; 6]) {
    for (i, d) in dark.into_iter().enumerate() {
        let r = category_rect(i);
        let n = u32::try_from(i).unwrap_or(0);
        c.sprite(fb, if d { CATEGORY_DARK } else { CATEGORY_SPRITE } + n, r.x, r.y);
    }
    let r = category_rect(selected);
    c.sprite(fb, CATEGORY_RING, r.x, r.y);
}

pub fn category_tip(x: i32, y: i32) -> Option<Tip> {
    let i = category_at(x, y)?;
    let key = TIP_CATEGORY + u32::try_from(i).unwrap_or(0);
    Some(tip(key, category_rect(i), CATEGORY_NAMES.get(i)?))
}

/// A caption below the control.
pub fn tip(key: u32, anchor: Rect, text: &str) -> Tip {
    Tip { key, anchor, text: text.to_owned(), above: false }
}

/// The first of `controls` (rectangle, caption) under the pointer, as a tooltip keyed from
/// `base`.
pub fn tip_of(controls: &[(Rect, &str)], base: u32, x: i32, y: i32) -> Option<Tip> {
    let (i, (r, text)) = controls.iter().enumerate().find(|(_, (r, _))| r.contains(x, y))?;
    Some(tip(base + u32::try_from(i).unwrap_or(0), *r, text))
}

/// The welcome page (`pda.md` §3): background 314, the greeting in font 7, white, centred
/// over the whole page.
pub fn draw_welcome(fb: &mut Framebuffer, c: &Common) {
    c.sprite(fb, 314, ORIGIN.0, ORIGIN.1);
    let text = format!(" Welcome, {}.| | Select a menu function.", c.sim.view().name);
    Text::new(PAGE, &text, 7, crate::ui::colour::WHITE).centred().multi().draw(fb, &c.fonts);
}

/// The width and height of sprite `id`, if it exists.
pub fn sprite_size(c: &Common, id: u32) -> Option<(i32, i32)> {
    c.data.sprite(id).map(|s| (i32::from(s.width), i32::from(s.height)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_by_number() {
        assert_eq!(font(0), FontId::A);
        assert_eq!(font(3), FontId::A);
        assert_eq!(font(7), FontId::D);
        assert_eq!(font(17), FontId::Pda17);
        assert_eq!(font(2), FontId::B);
    }

    #[test]
    fn wrapping_keeps_words_whole_and_drops_the_break_space() {
        let fonts = Fonts::new();
        let f = FontId::B;
        let text = "Changing the location of your park may make some of the plants";
        let lines = wrap(&fonts, f, text, 120);
        assert!(lines.len() > 2, "{lines:?}");
        assert!(lines.iter().all(|l| !l.ends_with(' ') && !l.starts_with(' ')), "{lines:?}");
        assert!(lines.iter().all(|l| fonts.width(f, l) <= 120), "{lines:?}");
        assert_eq!(lines.join(" "), text);
        // A word wider than the line stays whole; leading spaces stay.
        assert_eq!(wrap(&fonts, f, "Supercalifragilistic", 10), ["Supercalifragilistic"]);
        assert_eq!(wrap(&fonts, f, " Welcome", 500), [" Welcome"]);
        assert_eq!(wrap(&fonts, f, " ", 500), [" "]);
    }

    #[test]
    fn multi_line_blocks_use_the_spacing_and_align_as_a_whole() {
        let fonts = Fonts::new();
        let line_h = fonts.line_height(FontId::A);
        let label = Text::new(ltrb(240, 330, 300, 342), "12 Mo.|ago", 3, 55).multi().spacing(-3);
        let lines = label.lines(&fonts);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].1, lines[1].1), (332, 332 + line_h - 3), "top-aligned, 2 px inset");
        let centred = Text::new(ltrb(0, 0, 100, 100), "a|b|c", 3, 0).centred().multi();
        let lines = centred.lines(&fonts);
        assert_eq!(lines[0].1, (100 - 3 * line_h) / 2);
        // Right alignment ends 2 px before the edge.
        let r = Text::new(ltrb(0, 0, 100, 20), "$0", 4, 0).align(HAlign::Right, VAlign::Top);
        let (x, _, _) = r.lines(&fonts)[0];
        assert_eq!(x + fonts.width(FontId::Pda4, "$0"), 98);
    }

    #[test]
    fn category_bar_geometry() {
        assert_eq!(category_rect(0), ltrb(164, 414, 211, 462));
        assert_eq!(category_rect(5).right(), 476);
        assert_eq!(category_at(440, 438), Some(5));
        assert_eq!(category_at(213, 438), None, "the 6 px gap");
        assert_eq!(category_index(Category::Bird), Some(4));
        assert_eq!(category_index(Category::PeopleStuff), None);
    }
}

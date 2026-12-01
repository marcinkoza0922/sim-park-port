//! Fonts and text drawing (`interface.md`, Fonts and Text labels).
//!
//! The original draws with Windows' Arial through GDI, without anti-aliasing (the display is
//! 256-colour). The port bundles Liberation Sans (metric-compatible with Arial, SIL OFL; see
//! `fonts/LICENSE`), rasterises it once at start-up with hinting, and thresholds the coverage
//! to one bit per pixel. Sizes are em heights in pixels, as the spec says.

use std::collections::BTreeMap;

use park_platform::Framebuffer;
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;

static REGULAR: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
static BOLD: &[u8] = include_bytes!("../fonts/LiberationSans-Bold.ttf");

/// The interface fonts of `interface.md` (A–F), plus the port's own menu and dialog font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontId {
    /// Arial semibold 12: date and money.
    A,
    /// Arial 12: tooltips (R12 corrected `interface.md`'s 16, as 2C had observed).
    B,
    /// Arial 24: name field, "New map".
    C,
    /// Arial black 24: main menu labels.
    D,
    /// Arial bold 16: Easy/Medium/Hard, climate region names.
    E,
    /// Arial bold 24: screen titles.
    F,
    /// The port's menu bar and message boxes (Windows used its system font there).
    Menu,
    /// Arial 12: the climate gauges' values (observed; the gauges aren't in `interface.md`).
    Small,
    /// Arial 16 regular: PDA font 4 (`pda.md`, Fonts).
    Pda4,
    /// Arial bold 14: PDA font 16.
    Pda16,
    /// Arial bold 22: PDA font 17.
    Pda17,
    /// Arial regular 11 (~8 pt): Ranger certificate line (`events.md` §6).
    Cert,
}

impl FontId {
    pub const ALL: [Self; 12] = [
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::E,
        Self::F,
        Self::Menu,
        Self::Small,
        Self::Pda4,
        Self::Pda16,
        Self::Pda17,
        Self::Cert,
    ];

    /// (bold, em size in pixels). Liberation Sans has only regular and bold, so semibold (600)
    /// and black (900) use bold, which is what GDI picks for Arial without those weights.
    fn spec(self) -> (bool, f32) {
        match self {
            Self::A => (true, 12.0),
            Self::B | Self::Small => (false, 12.0),
            Self::C => (false, 24.0),
            Self::D | Self::F => (true, 24.0),
            Self::E => (true, 16.0),
            Self::Menu => (false, 13.0),
            Self::Pda4 => (false, 16.0),
            Self::Pda16 => (true, 14.0),
            Self::Pda17 => (true, 22.0),
            Self::Cert => (false, 11.0),
        }
    }
}

/// One rasterised glyph: a 1-bit mask placed relative to the pen position on the baseline.
#[derive(Debug, Clone, Default)]
struct Glyph {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    mask: Vec<bool>,
    advance: i32,
}

#[derive(Debug, Clone, Default)]
struct Face {
    ascent: i32,
    descent: i32,
    glyphs: BTreeMap<char, Glyph>,
}

/// All interface fonts, rasterised up front for Latin-1.
#[derive(Debug, Clone)]
pub struct Fonts {
    faces: BTreeMap<FontId, Face>,
}

impl Fonts {
    pub fn new() -> Self {
        let mut ctx = ScaleContext::new();
        let faces = FontId::ALL.iter().map(|&id| (id, rasterise(&mut ctx, id))).collect();
        Self { faces }
    }

    fn face(&self, font: FontId) -> Option<&Face> {
        self.faces.get(&font)
    }

    /// Height of a line (the Windows cell height: ascent + descent).
    pub fn line_height(&self, font: FontId) -> i32 {
        self.face(font).map_or(0, |f| f.ascent + f.descent)
    }

    /// Width of `text` in pixels (sum of the advances; GDI's `TextOut` doesn't kern).
    pub fn width(&self, font: FontId, text: &str) -> i32 {
        let Some(face) = self.face(font) else { return 0 };
        text.chars().map(|c| face.glyph(c).map_or(0, |g| g.advance)).sum()
    }

    /// Draws one line of `text` with its cell's top-left at (`x`, `y`).
    pub fn draw(&self, fb: &mut Framebuffer, font: FontId, x: i32, y: i32, text: &str, colour: u8) {
        let Some(face) = self.face(font) else { return };
        let baseline = y + face.ascent;
        let mut pen = x;
        for c in text.chars() {
            let Some(g) = face.glyph(c) else { continue };
            for row in 0..g.height {
                for col in 0..g.width {
                    let i = usize::try_from(row * g.width + col).unwrap_or(usize::MAX);
                    if g.mask.get(i).copied().unwrap_or(false) {
                        fb.set(pen + g.left + col, baseline - g.top + row, colour);
                    }
                }
            }
            pen += g.advance;
        }
    }

    /// Draws `text` twice, the original's label style: in index 0 one pixel up and left (the
    /// shadow), then in `colour`.
    pub fn draw_shadowed(
        &self,
        fb: &mut Framebuffer,
        font: FontId,
        x: i32,
        y: i32,
        text: &str,
        colour: u8,
    ) {
        self.draw(fb, font, x - 1, y - 1, text, 0);
        self.draw(fb, font, x, y, text, colour);
    }

    /// Draws one line of `text` directly onto a row-major RGBA8 buffer of `width` × `height`,
    /// optionally filling its cell box with `bg` first.
    #[expect(clippy::too_many_arguments, reason = "self-contained RGBA text blit helper")]
    pub fn draw_rgba(
        &self,
        rgba: &mut [u8],
        width: u32,
        height: u32,
        font: FontId,
        x: i32,
        y: i32,
        text: &str,
        fg: [u8; 4],
        bg: Option<[u8; 4]>,
    ) {
        let Some(face) = self.face(font) else { return };
        let put = |buf: &mut [u8], px: i32, py: i32, colour: [u8; 4]| {
            let (Ok(ux), Ok(uy)) = (u32::try_from(px), u32::try_from(py)) else { return };
            if ux >= width || uy >= height {
                return;
            }
            let idx = (usize::try_from(uy).unwrap_or(0) * usize::try_from(width).unwrap_or(0)
                + usize::try_from(ux).unwrap_or(0))
                * 4;
            if let Some(dst) = buf.get_mut(idx..idx + 4) {
                dst.copy_from_slice(&colour);
            }
        };
        if let Some(bg) = bg {
            let text_w = self.width(font, text);
            let line_h = face.ascent + face.descent;
            for py in y..y + line_h {
                for px in x..x + text_w {
                    put(rgba, px, py, bg);
                }
            }
        }
        let baseline = y + face.ascent;
        let mut pen = x;
        for c in text.chars() {
            let Some(g) = face.glyph(c) else { continue };
            for row in 0..g.height {
                for col in 0..g.width {
                    let i = usize::try_from(row * g.width + col).unwrap_or(usize::MAX);
                    if g.mask.get(i).copied().unwrap_or(false) {
                        put(rgba, pen + g.left + col, baseline - g.top + row, fg);
                    }
                }
            }
            pen += g.advance;
        }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

impl Face {
    /// The glyph for `c`, falling back to '?' for characters outside the rasterised set.
    fn glyph(&self, c: char) -> Option<&Glyph> {
        self.glyphs.get(&c).or_else(|| self.glyphs.get(&'?'))
    }
}

fn rasterise(ctx: &mut ScaleContext, id: FontId) -> Face {
    let (bold, size) = id.spec();
    let Some(font) = FontRef::from_index(if bold { BOLD } else { REGULAR }, 0) else {
        return Face::default();
    };
    let metrics = font.metrics(&[]).scale(size);
    let advances = font.glyph_metrics(&[]).scale(size);
    let mut scaler = ctx.builder(font).size(size).hint(true).build();
    let mut glyphs = BTreeMap::new();
    let chars = (0x20u8..=0x7E).chain(0xA0..=0xFF).map(char::from);
    for c in chars {
        let gid = font.charmap().map(c);
        if gid == 0 && c != ' ' {
            continue;
        }
        let advance = round(advances.advance_width(gid));
        let mut glyph = Glyph { advance, ..Glyph::default() };
        if let Some(image) =
            Render::new(&[Source::Outline]).format(Format::Alpha).render(&mut scaler, gid)
        {
            let p = image.placement;
            glyph.left = p.left;
            glyph.top = p.top;
            glyph.width = i32::try_from(p.width).unwrap_or(0);
            glyph.height = i32::try_from(p.height).unwrap_or(0);
            glyph.mask = image.data.iter().map(|&a| a >= 128).collect();
        }
        glyphs.insert(c, glyph);
    }
    // GDI rounds the ascent up (Arial 16 px: ascent 15, descent 3, cell 18).
    Face { ascent: round(metrics.ascent.ceil()), descent: round(metrics.descent), glyphs }
}

fn round(v: f32) -> i32 {
    // Font metrics are small positive numbers; the cast can't overflow.
    #[expect(clippy::cast_possible_truncation, reason = "font metrics are small")]
    let r = v.round() as i32;
    r
}

#[cfg(test)]
mod tests {
    use park_platform::Size;

    use super::*;

    #[test]
    fn fonts_rasterise_and_measure() {
        let fonts = Fonts::new();
        for id in FontId::ALL {
            assert!(fonts.line_height(id) > 0, "{id:?}");
            assert!(fonts.width(id, "May '00") > 0);
        }
        // Liberation Sans is metric-compatible with Arial: the em sizes give Arial's cells.
        assert_eq!(fonts.line_height(FontId::E), 18, "Arial 16");
        assert_eq!(fonts.line_height(FontId::C), 27);
        assert!(fonts.width(FontId::F, "Choose a Park Map") > fonts.width(FontId::E, "Choose"));
    }

    #[test]
    fn draws_inside_its_cell() {
        let fonts = Fonts::new();
        let mut fb = Framebuffer::new(Size::new(80, 30));
        fonts.draw_shadowed(&mut fb, FontId::E, 2, 2, "Hj", 7);
        let lit: Vec<(usize, u8)> =
            fb.pixels().iter().copied().enumerate().filter(|&(_, p)| p != 0).collect();
        assert!(lit.len() > 20);
        assert!(lit.iter().all(|&(i, p)| p == 7 && i / 80 < 22));
    }
}

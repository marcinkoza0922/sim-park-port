//! Text in the built-in 8 × 8 bitmap font (font8x8: the public-domain IBM PC BIOS glyphs).

use font8x8::legacy::{BASIC_LEGACY, LATIN_LEGACY};
use park_platform::Framebuffer;

/// Glyph width and height.
pub const GLYPH: i32 = 8;
/// Distance between baselines.
pub const LINE: i32 = 10;

/// Shown for characters the font lacks.
const FALLBACK: [u8; 8] = BASIC_LEGACY[0x3F];

fn glyph(c: char) -> [u8; 8] {
    let code = u32::from(c);
    let index = |base: u32| usize::try_from(code - base).unwrap_or(usize::MAX);
    let found = match code {
        0x20..0x7F => BASIC_LEGACY.get(index(0)),
        0xA0..=0xFF => LATIN_LEGACY.get(index(0xA0)),
        _ => None,
    };
    found.copied().unwrap_or(FALLBACK)
}

/// Width of `s` in pixels.
pub fn width(s: &str) -> i32 {
    i32::try_from(s.chars().count()).unwrap_or(i32::MAX / GLYPH).saturating_mul(GLYPH)
}

/// Draws `s` with its top-left at (`x`, `y`), clipped to the framebuffer. Returns the x after
/// the last character.
pub fn draw(fb: &mut Framebuffer, x: i32, y: i32, s: &str, color: u8) -> i32 {
    let mut cx = x;
    for c in s.chars() {
        for (dy, bits) in (0..).zip(glyph(c)) {
            for dx in 0..GLYPH {
                if bits & (1 << dx) != 0 {
                    fb.set(cx + dx, y + dy, color);
                }
            }
        }
        cx += GLYPH;
    }
    cx
}

/// Draws `s` cut to at most `max_width` pixels, ending in '~' when cut.
pub fn draw_clipped(fb: &mut Framebuffer, x: i32, y: i32, s: &str, max_width: i32, color: u8) {
    let fits = usize::try_from(max_width / GLYPH).unwrap_or(0);
    if s.chars().count() <= fits {
        draw(fb, x, y, s, color);
    } else if fits > 0 {
        let cut: String = s.chars().take(fits - 1).chain(['~']).collect();
        draw(fb, x, y, &cut, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use park_platform::Size;

    #[test]
    fn draws_glyph_bits_left_to_right() {
        let mut fb = Framebuffer::new(Size::new(16, 8));
        let end = draw(&mut fb, 0, 0, "|", 5);
        assert_eq!(end, 8);
        // The (broken) bar of '|' sits in columns 3 and 4, with a gap in row 3.
        let row: Vec<u8> = (0..8).map(|x| fb.get(x, 1).unwrap()).collect();
        assert_eq!(row, [0, 0, 0, 5, 5, 0, 0, 0]);
        let row: Vec<u8> = (0..8).map(|x| fb.get(x, 3).unwrap()).collect();
        assert_eq!(row, [0; 8]);
        let row: Vec<u8> = (0..8).map(|x| fb.get(x, 5).unwrap()).collect();
        assert_eq!(row, [0, 0, 0, 5, 5, 0, 0, 0]);
        assert_eq!(width("abc"), 24);
    }

    #[test]
    fn unknown_characters_and_clipping() {
        assert_eq!(glyph('\u{2603}'), glyph('?'));
        assert_ne!(glyph('é'), glyph('?'));
        let mut fb = Framebuffer::new(Size::new(24, 8));
        draw_clipped(&mut fb, 0, 0, "abcdef", 24, 1);
        let mut expected = Framebuffer::new(Size::new(24, 8));
        draw(&mut expected, 0, 0, "ab~", 1);
        assert_eq!(fb, expected);
    }
}

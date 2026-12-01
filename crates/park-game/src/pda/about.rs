//! The About box and its scrolling credits (`pda.md` §11), opened by About SimPark... on the
//! menu bar. It is its own screen over whatever was drawn last: nothing behind it reacts and
//! only OK closes it, while the sim keeps running.

use park_formats::call_text::Credits;
use park_formats::spd::ResourceType;
use park_platform::Framebuffer;

use super::widgets::Text;
use crate::common::Common;
use crate::text::FontId;
use crate::ui::{Rect, colour, fill, ltrb};

const BOX: u32 = 348;
const BOX_AT: (i32, i32) = (80, 57);
const PANEL: Rect = ltrb(319, 147, 552, 337);
const OK: Rect = ltrb(157, 357, 224, 421);
const FONT: FontId = FontId::B;
const FILL: u8 = 181;
/// The colours of the first (and, mirrored, the last) five visible lines; the rest are 21.
const FADE: [u8; 5] = [181, 179, 177, 205, 207];
const MIDDLE: u8 = 21;
/// The text moves up 2 px every 100 ms.
const STEP_MS: u64 = 100;
const STEP_PX: i32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    lines: Vec<String>,
    /// The line at the top of the panel, and how far it has moved up out of it.
    top: usize,
    offset: i32,
    next_step: u64,
}

/// The colour of visible line `k` of `count` (0 = top).
pub fn fade(k: usize, count: usize) -> u8 {
    let from_edge = k.min(count.saturating_sub(1 + k));
    FADE.get(from_edge).copied().unwrap_or(MIDDLE)
}

impl About {
    pub fn new(c: &Common) -> Self {
        let credits =
            c.data.resource(ResourceType::CALL_TEXT, 0).and_then(|b| Credits::parse(b).ok());
        Self::with_lines(credits.map_or_else(Vec::new, |cr| cr.lines), c.now)
    }

    pub fn with_lines(lines: Vec<String>, now: u64) -> Self {
        Self { lines, top: 0, offset: 0, next_step: now + STEP_MS }
    }

    /// Scrolls to shell time `now`; after the last line the text starts again from the top.
    pub fn update(&mut self, now: u64, line_h: i32) {
        while now >= self.next_step {
            self.next_step += STEP_MS;
            self.offset += STEP_PX;
            if self.offset >= line_h && !self.lines.is_empty() {
                self.offset -= line_h;
                self.top = (self.top + 1) % self.lines.len();
            }
        }
    }

    /// A press in 640 × 480 panel coordinates: true when it closes the box (OK).
    pub fn press(&self, x: i32, y: i32) -> bool {
        OK.contains(x, y)
    }

    /// A press in screen coordinates (centred in `screen` for larger park views).
    pub fn press_in(&self, x: i32, y: i32, screen: Rect) -> bool {
        let (ox, oy) = super::widgets::panel_offset(screen);
        self.press(x - ox, y - oy)
    }

    /// Draws the About box centred inside `fb`.
    pub fn draw_centred(&self, fb: &mut Framebuffer, c: &mut Common) {
        super::widgets::draw_centred_panel(fb, c, |fb, c| self.draw(fb, c));
    }

    /// The visible lines: their top y and text; only lines whose whole height fits above the
    /// panel's bottom.
    pub fn visible(&self, line_h: i32) -> Vec<(i32, &str)> {
        let mut out = Vec::new();
        if self.lines.is_empty() || line_h <= 0 {
            return out;
        }
        let mut y = PANEL.y - self.offset;
        let mut i = self.top;
        while y + line_h <= PANEL.bottom() {
            out.push((y, self.lines.get(i).map_or("", String::as_str)));
            y += line_h;
            i = (i + 1) % self.lines.len();
        }
        out
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        c.sprite(fb, BOX, BOX_AT.0, BOX_AT.1);
        fill(fb, PANEL, FILL);
        let line_h = f.line_height(FONT);
        let visible = self.visible(line_h);
        let count = visible.len();
        for (k, (y, text)) in visible.into_iter().enumerate() {
            // The top line partly out of the panel is in the fill colour anyway.
            if y < PANEL.y {
                continue;
            }
            let x = PANEL.x + (PANEL.width - f.width(FONT, text)) / 2;
            f.draw(fb, FONT, x, y, text, fade(k, count));
        }
        Text::new(OK, "OK", 7, colour::WHITE).centred().draw(fb, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_two_pixels_every_100_ms_and_wraps() {
        let lines: Vec<String> = (0..20).map(|i| format!("line {i}")).collect();
        let mut a = About::with_lines(lines, 0);
        a.update(99, 14);
        assert_eq!((a.top, a.offset), (0, 0));
        a.update(100, 14);
        assert_eq!((a.top, a.offset), (0, 2));
        a.update(700, 14);
        assert_eq!((a.top, a.offset), (1, 0), "a line of 14 px after 700 ms");
        a.update(700 * 20, 14);
        assert_eq!((a.top, a.offset), (0, 0), "after the last line, the first again");
    }

    #[test]
    fn whole_lines_fit_in_the_panel() {
        let lines: Vec<String> = (0..30).map(|i| format!("{i}")).collect();
        let mut a = About::with_lines(lines, 0);
        let v = a.visible(14);
        assert_eq!(v.len(), 13, "190 px / 14");
        assert_eq!(v[0], (147, "0"));
        a.offset = 6;
        let v = a.visible(14);
        assert_eq!(v.len(), 14, "one more fits when shifted up");
        assert!(v.last().unwrap().0 + 14 <= 337);
    }

    #[test]
    fn edges_fade() {
        let colours: Vec<u8> = (0..13).map(|k| fade(k, 13)).collect();
        assert_eq!(colours, [181, 179, 177, 205, 207, 21, 21, 21, 207, 205, 177, 179, 181]);
        assert_eq!(fade(0, 1), 181);
    }
}

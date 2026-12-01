//! The park location screen (`interface.md`, Park location screen): pick one of nine climate
//! regions on the map; the region is found through the hidden mask sprite 344.

use park_assets::GameData;
use park_platform::Framebuffer;
use park_sim::Climate;

use super::{BACK, NEXT, back_next_tip};
use crate::common::Common;
use crate::input::{ESCAPE, Input};
use crate::screen::Next;
use crate::sound::id;
use crate::text::FontId;
use crate::ui::tooltip::Tip;
use crate::ui::{Label, Rect, colour, fill, ltrb};

const BACKGROUND: u32 = 96;
const MASK: u32 = 344;
const HIGHLIGHT_BASE: u32 = 400;
const RAIN_BAR: u32 = 88;
const TEMP_BAR: u32 = 89;

/// The climate map control's origin; the mask and the highlights are drawn there.
pub const MAP_ORIGIN: (i32, i32) = (70, 65);
pub const TITLE: Rect = ltrb(85, 70, 565, 105);
/// The climate gauge panel.
pub const GAUGES: Rect = ltrb(495, 180, 573, 284);

/// Region number (= `Climate::ALL` index), mask colour index, label anchor.
pub const REGIONS: [(Climate, u8, (i32, i32)); 9] = [
    (Climate::Tropical, 42, (450, 375)),
    (Climate::Subtropical, 32, (380, 275)),
    (Climate::Maritime, 218, (140, 125)),
    (Climate::ContinentalWarm, 37, (380, 205)),
    (Climate::ContinentalCool, 124, (400, 155)),
    (Climate::SemiArid, 46, (270, 265)),
    (Climate::Arid, 133, (210, 295)),
    (Climate::Mountain, 41, (180, 135)),
    (Climate::Mediterranean, 156, (170, 255)),
];

pub fn region_index(climate: Climate) -> u32 {
    let i = REGIONS.iter().position(|r| r.0 == climate).unwrap_or(5);
    u32::try_from(i).unwrap_or(5)
}

/// The region whose mask colour is under (`x`, `y`), if any.
pub fn region_at(data: &GameData, x: i32, y: i32) -> Option<Climate> {
    region_at_origin(data, MAP_ORIGIN, x, y)
}

/// The same for a climate map control at `origin` (the PDA's Change Park Location has one at
/// the page origin).
pub fn region_at_origin(data: &GameData, origin: (i32, i32), x: i32, y: i32) -> Option<Climate> {
    let mask = data.sprite(MASK)?;
    let left = origin.0 + i32::from(mask.hotspot.0);
    let top = origin.1 + i32::from(mask.hotspot.1);
    let (col, row) = (u16::try_from(x - left).ok()?, u16::try_from(y - top).ok()?);
    let index = mask.pixel(col, row)?;
    REGIONS.iter().find(|r| r.1 == index).map(|r| r.0)
}

#[derive(Debug, Default)]
pub struct LocationScreen;

impl LocationScreen {
    pub fn new() -> Self {
        Self
    }

    pub fn input(&mut self, input: Input, c: &mut Common) -> Option<Next> {
        if matches!(input, Input::Char(ESCAPE)) {
            c.sounds.play(id::BACK);
            return Some(Next::Name);
        }
        let Input::Press(x, y) = input else { return None };
        if NEXT.contains(x, y) {
            c.sounds.play(id::NEXT);
            return Some(Next::MapChoice);
        }
        if BACK.contains(x, y) {
            c.sounds.play(id::BACK);
            return Some(Next::Name);
        }
        if let Some(climate) = region_at(&c.data, x, y) {
            c.sounds.play(id::REGION);
            c.setup.climate = climate;
        }
        None
    }

    pub fn tip(&self, x: i32, y: i32) -> Option<Tip> {
        back_next_tip(x, y, BACK, "Next")
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        fb.fill(0);
        c.sprite(fb, BACKGROUND, 0, 0);
        let f = &c.fonts;
        let title = "Choose a Park Location";
        Label::centred(TITLE, title, FontId::F, colour::LOCATION_TITLE).draw(fb, f);
        let climate = c.setup.climate;
        c.sprite(fb, HIGHLIGHT_BASE + region_index(climate), MAP_ORIGIN.0, MAP_ORIGIN.1);
        if let Some(&(_, _, (ax, ay))) = REGIONS.iter().find(|r| r.0 == climate) {
            let name = climate.name();
            let (w, h) = (f.width(FontId::E, name), f.line_height(FontId::E));
            f.draw(fb, FontId::E, ax - w / 2, ay - h / 2, name, colour::BLACK);
        }
        draw_gauges(fb, c, climate, (0, 0));
    }
}

/// The rain and temperature gauges, laid out as measured in the original (`interface.md`
/// leaves them unstudied): the tubes (sprites 88, 89), a blue rain column 66 px for 60 in/yr,
/// a red temperature span at 2 °F per pixel with 0 °F on row 253, the values beside the
/// column ends, captions above and units below, all in Arial 12. `offset` moves the whole
/// panel (the PDA's copy sits at the same place relative to its map's origin).
pub fn draw_gauges(fb: &mut Framebuffer, c: &Common, climate: Climate, offset: (i32, i32)) {
    let (dx, dy) = offset;
    let f = &c.fonts;
    let font = FontId::Small;
    let half = f.line_height(font) / 2;
    let (low, high) = climate.range();
    let rain = i32::try_from(climate.rain_inches()).unwrap_or(0);
    c.sprite(fb, RAIN_BAR, 510 + dx, 198 + dy);
    c.sprite(fb, TEMP_BAR, 536 + dx, 198 + dy);
    let rain_top = RAIN_BOTTOM - rain * 66 / 60;
    fill(fb, ltrb(514 + dx, rain_top + dy, 528 + dx, RAIN_BOTTOM + dy), RAIN_COLOUR);
    let (hi_edge, lo_edge) = (temp_row(high - 50), temp_row(low - 50));
    fill(fb, ltrb(540 + dx, hi_edge + dy, 547 + dx, lo_edge + dy), TEMP_COLOUR);
    let text = |fb: &mut Framebuffer, s: &str, x: i32, y: i32| {
        f.draw(fb, font, x + dx, y + dy, s, colour::BLACK);
    };
    let centred = |fb: &mut Framebuffer, s: &str, cx: i32, y: i32| {
        f.draw(fb, font, cx + dx - f.width(font, s) / 2, y + dy, s, colour::BLACK);
    };
    let rain_text = rain.to_string();
    text(fb, &rain_text, 505 - f.width(font, &rain_text), rain_top - half);
    text(fb, &(high - 50).to_string(), 555, hi_edge - half);
    text(fb, &(low - 50).to_string(), 555, lo_edge - half);
    centred(fb, "Rain", 517, 182);
    centred(fb, "Temp", 552, 182);
    centred(fb, "in/yr", 517, 276);
    centred(fb, "\u{b0}F", 544, 276);
}

/// The rain column's exclusive bottom row.
const RAIN_BOTTOM: i32 = 268;
/// Palette indices of the gauge fills (observed).
const RAIN_COLOUR: u8 = 210;
const TEMP_COLOUR: u8 = 144;

/// The row of temperature `deg` °F on the gauge: maps −30 °F … +100 °F across the 66 px inner
/// bar height (`interface.md` Park location screen, R15).
pub fn temp_row(deg: i32) -> i32 {
    RAIN_BOTTOM - 66 * (deg + 30) / 130
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauge_rows_match_the_original() {
        // (high, low) and the red span observed in the original, rows inclusive.
        let seen =
            [(80, -10, 213, 257), (93, 65, 206, 219), (70, -30, 218, 267), (84, -20, 211, 262)];
        for (hi, lo, top, bottom) in seen {
            assert_eq!((temp_row(hi), temp_row(lo) - 1), (top, bottom), "{hi}/{lo}");
        }
        // Rain: 35 in/yr fills rows 230-267, 60 fills 202-267.
        assert_eq!(RAIN_BOTTOM - 35 * 66 / 60, 230);
        assert_eq!(RAIN_BOTTOM - 60 * 66 / 60, 202);
        assert_eq!(RAIN_BOTTOM - 25 * 66 / 60, 241);
    }
}

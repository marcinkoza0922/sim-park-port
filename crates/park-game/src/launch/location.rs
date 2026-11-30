//! The park location screen (`interface.md`, Park location screen): pick one of nine climate
//! regions on the map; the region is found through the hidden mask sprite 344.

use park_assets::GameData;
use park_platform::Framebuffer;
use park_sim::Climate;

use super::{BACK, NEXT, back_next_tip};
use crate::common::Common;
use crate::input::Input;
use crate::screen::Next;
use crate::sound::id;
use crate::text::FontId;
use crate::ui::tooltip::Tip;
use crate::ui::{Label, Rect, colour, ltrb};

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

fn region_index(climate: Climate) -> u32 {
    let i = REGIONS.iter().position(|r| r.0 == climate).unwrap_or(5);
    u32::try_from(i).unwrap_or(5)
}

/// The region whose mask colour is under (`x`, `y`), if any.
pub fn region_at(data: &GameData, x: i32, y: i32) -> Option<Climate> {
    let mask = data.sprite(MASK)?;
    let left = MAP_ORIGIN.0 + i32::from(mask.hotspot.0);
    let top = MAP_ORIGIN.1 + i32::from(mask.hotspot.1);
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
        draw_gauges(fb, c, climate);
    }
}

/// The rain and temperature gauges (`interface.md`: layout medium confidence, values from
/// `clock-and-money.md`'s climate table). Rain on the left, temperature on the right.
fn draw_gauges(fb: &mut Framebuffer, c: &Common, climate: Climate) {
    let f = &c.fonts;
    let g = GAUGES;
    let (low, high) = climate.range();
    let (lo_f, hi_f) = (low - 50, high - 50);
    let rain = i32::try_from(climate.rain_inches()).unwrap_or(0);
    let mid = g.x + g.width / 2;
    let small = FontId::A;
    let lh = f.line_height(small);
    // Captions above, units below.
    let rain_col = Rect::new(g.x, g.y, mid - g.x, g.height);
    let temp_col = Rect::new(mid, g.y, g.right() - mid, g.height);
    Label::centred(
        Rect::new(rain_col.x, g.y - lh - 2, rain_col.width, lh + 4),
        "Rain",
        small,
        colour::BLACK,
    )
    .plain()
    .draw(fb, f);
    Label::centred(
        Rect::new(temp_col.x, g.y - lh - 2, temp_col.width, lh + 4),
        "Temp",
        small,
        colour::BLACK,
    )
    .plain()
    .draw(fb, f);
    let bar_top = g.y + 8;
    c.sprite(fb, RAIN_BAR, rain_col.x + (rain_col.width - 22) / 2, bar_top);
    c.sprite(fb, TEMP_BAR, temp_col.x + (temp_col.width - 15) / 2, bar_top);
    // Fill levels: rain on a 0–60 in scale, temperature on −40…100 °F.
    let fill_bar = |fb: &mut Framebuffer, x: i32, w: i32, from: i32, to: i32, col: u8| {
        let r = Rect::new(x, bar_top + 74 - 4 - to, w, (to - from).max(1));
        crate::ui::fill(fb, r, col);
    };
    let rain_px = (rain * 64 / 60).clamp(0, 64);
    fill_bar(fb, rain_col.x + (rain_col.width - 22) / 2 + 6, 10, 0, rain_px, 252);
    let t = |deg: i32| ((deg + 40) * 64 / 140).clamp(0, 64);
    fill_bar(fb, temp_col.x + (temp_col.width - 15) / 2 + 4, 7, t(lo_f), t(hi_f), 249);
    let rain_text = rain.to_string();
    f.draw(fb, small, rain_col.x + 1, bar_top + 30, &rain_text, colour::BLACK);
    f.draw(
        fb,
        small,
        temp_col.right() - f.width(small, &hi_f.to_string()),
        bar_top,
        &hi_f.to_string(),
        colour::BLACK,
    );
    let lo = lo_f.to_string();
    f.draw(fb, small, temp_col.right() - f.width(small, &lo), bar_top + 60, &lo, colour::BLACK);
    let units = Rect::new(g.x, g.bottom() - lh, rain_col.width, lh + 4);
    Label::centred(units, "in/yr", small, colour::BLACK).plain().draw(fb, f);
    let units = Rect::new(mid, g.bottom() - lh, temp_col.width, lh + 4);
    Label::centred(units, "\u{b0}F", small, colour::BLACK).plain().draw(fb, f);
}

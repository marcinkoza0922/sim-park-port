//! Park Information (`pda.md` §9) and its Change Park Location sub-page. The census and the
//! graphs are in their own files.

use park_platform::Framebuffer;
use park_sim::{Climate, RangerClass};

use super::widgets::{self, ORIGIN, PAGE, TIP_PAGE, Text};
use super::{Go, PageId, adapter, sound};
use crate::common::Common;
use crate::launch::location::{self as launch, REGIONS};
use crate::text::FontId;
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, Rect, VAlign, colour, ltrb};

const BACKGROUND: u32 = 306;
const LABEL_COLOUR: u8 = 136;
const BUTTON_COLOUR: u8 = 30;
const TITLE_COLOUR: u8 = 223;
const ROWS: [(i32, i32); 5] = [(155, 179), (180, 202), (205, 225), (230, 248), (255, 261)];
const LABELS: [&str; 5] =
    ["Name:", "Level:", "Climate Type:", "Minimum Temperature:", "Annual Rainfall:"];
/// The three sub-page buttons and their labels.
const BUTTONS: [(Rect, &str, PageId); 3] = [
    (ltrb(101, 298, 239, 364), "  Population|  Graphs", PageId::Graphs),
    (ltrb(262, 298, 374, 365), "  Park|  Census", PageId::Census),
    (ltrb(395, 297, 534, 364), "  Change|  Park|  Location", PageId::Location),
];

/// Every sub-page's "Back to Park Info" button (over the book art).
pub const BACK: Rect = ltrb(87, 355, 133, 392);
pub const BACK_TIP: &str = "Back to Park Info";

/// "Skink Class" … "Elk Class".
pub fn class_name(class: RangerClass) -> &'static str {
    match class {
        RangerClass::Skink => "Skink Class",
        RangerClass::Duck => "Duck Class",
        RangerClass::Owl => "Owl Class",
        RangerClass::Wolf => "Wolf Class",
        RangerClass::Elk => "Elk Class",
    }
}

/// The five values: name, level, climate, minimum temperature (°F, the yearly low *L* − 50)
/// and rainfall (inches).
pub fn values(name: &str, class: RangerClass, climate: Climate) -> [String; 5] {
    let (low, _) = climate.range();
    [
        name.to_owned(),
        class_name(class).to_owned(),
        climate.name().to_owned(),
        (low - 50).to_string(),
        climate.rain_inches().to_string(),
    ]
}

#[derive(Debug)]
pub struct Info {
    values: [String; 5],
}

impl Info {
    pub fn new(c: &Common) -> Self {
        let v = c.sim.view();
        Self { values: values(&v.name, v.ranger_class, v.climate) }
    }

    pub fn press(x: i32, y: i32, c: &mut Common) -> Option<Go> {
        let &(_, _, page) = BUTTONS.iter().find(|b| b.0.contains(x, y))?;
        c.sounds.play(sound::SUB_PAGE);
        if page == PageId::Graphs {
            c.sounds.play(sound::GRAPH_YEARS);
        }
        Some(Go::Page(page))
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        c.sprite(fb, BACKGROUND, ORIGIN.0, ORIGIN.1);
        Text::new(ltrb(69, 89, 571, 139), "Park Information", 7, TITLE_COLOUR)
            .align(HAlign::Centre, VAlign::Top)
            .draw(fb, f);
        for ((&(top, bottom), label), value) in ROWS.iter().zip(LABELS).zip(&self.values) {
            Text::new(ltrb(69, top, 311, bottom), label, 16, LABEL_COLOUR)
                .align(HAlign::Right, VAlign::Top)
                .draw(fb, f);
            Text::new(ltrb(316, top, 571, bottom), value, 16, colour::BLACK).draw(fb, f);
        }
        for (r, label, _) in BUTTONS {
            Text::new(r, label, 3, BUTTON_COLOUR)
                .align(HAlign::Left, VAlign::Centre)
                .multi()
                .draw(fb, f);
        }
    }
}

const MAP_BACKGROUND: u32 = 308;
const HIGHLIGHT_BASE: u32 = 400;
const CONFIRM: u32 = 347;
const TITLE: Rect = ltrb(69, 66, 571, 91);
const CHANGE: Rect = ltrb(492, 355, 556, 391);
const BOX: Rect = ltrb(170, 158, 470, 358);
const OK: Rect = ltrb(220, 309, 300, 340);
const DONT: Rect = ltrb(340, 309, 420, 340);
const WARNING: &str = "Changing the location of your park may make some of the plants and \
    animals in your park very unhappy.|You might want to save your park first.";

/// Change Park Location: the climate map of the location screen at the page origin.
#[derive(Debug)]
pub struct Location {
    climate: Climate,
    confirm: bool,
}

impl Location {
    pub fn new(c: &Common) -> Self {
        Self { climate: c.sim.view().climate, confirm: false }
    }

    /// The offset of this map from the location screen's.
    fn offset() -> (i32, i32) {
        (ORIGIN.0 - launch::MAP_ORIGIN.0, ORIGIN.1 - launch::MAP_ORIGIN.1)
    }

    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        if self.confirm {
            if OK.contains(x, y) {
                adapter::set_climate(c, self.climate);
                return Some(Go::Page(PageId::Info));
            }
            if DONT.contains(x, y) {
                self.confirm = false;
            } else if !BOX.contains(x, y) && PAGE.contains(x, y) {
                c.sounds.play(sound::OUTSIDE_BOX);
            }
            return None;
        }
        // The title is a second Back button (quirk).
        if BACK.contains(x, y) || TITLE.contains(x, y) {
            c.sounds.play(sound::BACK_TO_INFO);
            return Some(Go::Page(PageId::Info));
        }
        if CHANGE.contains(x, y) {
            self.confirm = true;
            return None;
        }
        if let Some(climate) = launch::region_at_origin(&c.data, ORIGIN, x, y) {
            c.sounds.play(sound::REGION);
            self.climate = climate;
        }
        None
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        c.sprite(fb, MAP_BACKGROUND, ORIGIN.0, ORIGIN.1);
        Text::new(TITLE, "Change Park Location", 7, 103)
            .align(HAlign::Centre, VAlign::Top)
            .draw(fb, f);
        let region = launch::region_index(self.climate);
        c.sprite(fb, HIGHLIGHT_BASE + region, ORIGIN.0, ORIGIN.1);
        let (dx, dy) = Self::offset();
        if let Some(&(_, _, (ax, ay))) = REGIONS.iter().find(|r| r.0 == self.climate) {
            let name = self.climate.name();
            let (w, h) = (f.width(FontId::E, name), f.line_height(FontId::E));
            f.draw(fb, FontId::E, ax + dx - w / 2, ay + dy - h / 2, name, colour::BLACK);
        }
        launch::draw_gauges(fb, c, self.climate, (dx, dy));
        Text::new(CHANGE, "Change", 3, colour::BLACK).centred().draw(fb, f);
        if self.confirm {
            c.sprite(fb, CONFIRM, BOX.x, BOX.y);
            let white = colour::WHITE;
            Text::new(ltrb(185, 166, 455, 190), "Are You Sure?", 7, white)
                .align(HAlign::Centre, VAlign::Top)
                .draw(fb, f);
            Text::new(ltrb(185, 198, 455, 308), WARNING, 4, white)
                .align(HAlign::Centre, VAlign::Top)
                .multi()
                .draw(fb, f);
            Text::new(OK, "OK, Change", 16, white).centred().draw(fb, f);
            Text::new(DONT, "Don't Change It", 16, white).centred().draw(fb, f);
        }
    }

    pub fn tip(&self, x: i32, y: i32) -> Option<Tip> {
        if self.confirm {
            return None;
        }
        let controls = [(BACK, BACK_TIP), (CHANGE, "Change Park Location")];
        widgets::tip_of(&controls, TIP_PAGE, x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn park_information_values() {
        let v = values("Ranger Tess", RangerClass::Skink, Climate::SemiArid);
        assert_eq!(v[1], "Skink Class");
        assert_eq!(v[2], "Semi-Arid");
        // Observed on the original for Semi-Arid: -20 and 25.
        assert_eq!((v[3].as_str(), v[4].as_str()), ("-20", "25"));
        assert_eq!(class_name(RangerClass::Elk), "Elk Class");
    }

    #[test]
    fn the_map_sits_at_the_page_origin() {
        assert_eq!(Location::offset(), (-1, -6));
    }
}

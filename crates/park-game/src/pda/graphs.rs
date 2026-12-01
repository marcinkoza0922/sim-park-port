//! Population Graphs (`pda.md` §9): up to five species' histories at one of five scales,
//! redrawn every game week.

use park_platform::Framebuffer;
use park_sim::ObjectType;

use super::adapter::{self, Catalogue};
use super::info::{BACK, BACK_TIP};
use super::list::{self, Hit, List, Style};
use super::widgets::{self, ORIGIN, TIP_PAGE, Text};
use super::{Go, PageId, sound};
use crate::common::Common;
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, Rect, VAlign, colour, fill, ltrb};

const BACKGROUND: u32 = 315;
const CHOSEN: u32 = 329;
const TITLE_COLOUR: u8 = 223;
const PROMPT_COLOUR: u8 = 138;
const AXIS_COLOUR: u8 = 55;
const GRID: u8 = 222;
/// Line colours of slots 1–5.
const LINES: [u8; 5] = [144, 146, 150, 43, 252];
/// The plot: x 270–523, y 133–327 (one pixel larger right and down when filled).
const LEFT: i32 = 270;
const TOP: i32 = 133;
const WIDTH: i32 = 253;
const HEIGHT: i32 = 194;
const SLOTS: [Rect; 5] = [
    ltrb(106, 133, 235, 169),
    ltrb(106, 176, 235, 211),
    ltrb(106, 219, 235, 254),
    ltrb(106, 262, 235, 297),
    ltrb(106, 305, 235, 340),
];
const PICKER: Rect = ltrb(235, 133, 395, 342);
const PICKER_STYLE: Style =
    Style { a: 93, b: 111, text: 0, hover: true, scroll: list::SCROLL, items_from_b: false };
const PRINT: Rect = ltrb(506, 76, 552, 113);
/// Values per series.
pub const POINTS: usize = 50;

/// The scale: how many years the 50 values span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Years {
    #[default]
    One,
    Five,
    Ten,
    Fifty,
    Hundred,
}

impl Years {
    pub const ALL: [Self; 5] = [Self::One, Self::Five, Self::Ten, Self::Fifty, Self::Hundred];

    pub fn number(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Five => 5,
            Self::Ten => 10,
            Self::Fifty => 50,
            Self::Hundred => 100,
        }
    }

    /// The button choosing it.
    pub fn button(self) -> Rect {
        match self {
            Self::One => ltrb(270, 367, 309, 390),
            Self::Five => ltrb(329, 367, 368, 390),
            Self::Ten => ltrb(387, 367, 426, 390),
            Self::Fifty => ltrb(443, 367, 482, 390),
            Self::Hundred => ltrb(497, 367, 536, 390),
        }
    }

    /// The x-axis labels, left to right.
    pub fn x_labels(self) -> [String; 6] {
        if self == Self::One {
            return ["12 Mo.|ago", "9", "7", "5", "3", "Now"].map(str::to_owned);
        }
        let y = self.number();
        [
            format!("{y} Yrs.|ago"),
            (4 * y / 5).to_string(),
            (3 * y / 5).to_string(),
            (2 * y / 5).to_string(),
            (y / 5).to_string(),
            "Now".to_owned(),
        ]
    }
}

/// *M*, the top of the y axis: the largest value (at least 10), rounded up to a multiple of
/// 10 up to 100, of 100 up to 1,000, else of 1,000.
pub fn scale(max: u32) -> u32 {
    let m = max.max(10);
    let unit = if m <= 100 {
        10
    } else if m <= 1_000 {
        100
    } else {
        1_000
    };
    m.div_ceil(unit) * unit
}

/// Point *i* (0 = newest) of value `v` on a scale of `m`.
pub fn point(i: usize, v: u32, m: u32) -> (i32, i32) {
    let i = i32::try_from(i).unwrap_or(0);
    let y = i64::from(v) * i64::from(HEIGHT) / i64::from(m.max(1));
    (LEFT + WIDTH - i * WIDTH / 49, TOP + HEIGHT - i32::try_from(y).unwrap_or(HEIGHT))
}

/// Grid line or label level `k` of 5: x of the vertical ones, y of the horizontal ones (y
/// counted up from the bottom).
fn grid_x(k: i32) -> i32 {
    LEFT + k * WIDTH / 5
}

fn grid_y(k: i32) -> i32 {
    TOP + (5 - k) * HEIGHT / 5
}

/// The picker's items: "(NONE)", then every available natural type with a non-zero value at
/// the current scale, by name.
pub fn picker_items(
    cat: &Catalogue,
    values: impl Fn(ObjectType) -> [u32; POINTS],
) -> Vec<(String, Option<ObjectType>)> {
    let mut out: Vec<(String, Option<ObjectType>)> = cat
        .iter()
        .filter(|s| s.available && s.is_natural())
        .filter(|s| values(s.object_type).iter().any(|&v| v > 0))
        .map(|s| (s.name.clone(), Some(s.object_type)))
        .collect();
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    out.insert(0, ("(NONE)".to_owned(), None));
    out
}

#[derive(Debug)]
struct Picker {
    slot: usize,
    list: List,
    items: Vec<(String, Option<ObjectType>)>,
}

#[derive(Debug)]
pub struct Graphs {
    slots: [Option<ObjectType>; 5],
    names: [String; 5],
    series: [Option<[u32; POINTS]>; 5],
    picker: Option<Picker>,
    years: Years,
}

impl Graphs {
    pub fn new(c: &Common) -> Self {
        let mut page = Self {
            slots: adapter::graph_slots(c),
            names: Default::default(),
            series: [None; 5],
            picker: None,
            years: c.pda.years,
        };
        page.recompute(c);
        page
    }

    fn recompute(&mut self, c: &Common) {
        for (i, slot) in self.slots.iter().enumerate() {
            let name = slot.and_then(|t| c.sim.tables().record(t)).map(|r| r.name.clone());
            if let Some(n) = self.names.get_mut(i) {
                *n = name.unwrap_or_else(|| format!("Species {}", i + 1));
            }
            if let Some(s) = self.series.get_mut(i) {
                *s = slot.map(|t| adapter::graph_values(c, t, self.years));
            }
        }
    }

    /// A new game week: the plot follows, unless the picker is open.
    pub fn week(&mut self, c: &Common) {
        if self.picker.is_none() {
            self.recompute(c);
        }
    }

    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        if let Some(p) = &mut self.picker {
            match p.list.press_mode(x, y, c.now, c.touch_mode, true) {
                Hit::Item(i) => {
                    self.pick_index(i, c);
                    return None;
                }
                Hit::Bar => return None,
                Hit::Miss if PICKER.contains(x, y) => return None,
                Hit::Miss => {}
            }
        }
        if BACK.contains(x, y) {
            c.sounds.play(sound::BACK_TO_INFO);
            return Some(Go::Page(PageId::Info));
        }
        if PRINT.contains(x, y) {
            self.picker = None;
            return Some(Go::Print("Population Graphs"));
        }
        if let Some(slot) = SLOTS.iter().position(|r| r.contains(x, y)) {
            c.sounds.play(sound::TAB);
            let years = self.years;
            let cat = adapter::catalogue(c);
            let items = picker_items(&cat, |t| adapter::graph_values(c, t, years));
            let list = List::new(PICKER, PICKER_STYLE, items.len(), &c.fonts);
            self.picker = Some(Picker { slot, list, items });
            return None;
        }
        if let Some(&years) = Years::ALL.iter().find(|s| s.button().contains(x, y)) {
            c.sounds.play(sound::GRAPH_YEARS);
            self.years = years;
            c.pda.years = years;
            self.recompute(c);
        }
        None
    }

    pub fn moved(&mut self, y: i32) {
        if let Some(p) = &mut self.picker {
            p.list.moved(y);
        }
    }

    pub fn wheel(&mut self, rows: i32) {
        if let Some(p) = &mut self.picker {
            p.list.scroll(rows);
        }
    }

    fn pick_index(&mut self, i: usize, c: &mut Common) {
        let Some(p) = self.picker.take() else { return };
        let choice = p.items.get(i).and_then(|item| item.1);
        let slot = p.slot;
        c.sounds.play(sound::GRAPH_PICKED);
        if let Some(s) = self.slots.get_mut(slot) {
            *s = choice;
        }
        adapter::set_graph_slots(c, self.slots);
        self.recompute(c);
    }

    pub fn release(&mut self, c: &mut Common) {
        if let Some(i) = self.picker.as_mut().and_then(|p| p.list.release_item()) {
            self.pick_index(i, c);
        }
    }

    pub fn cancel(&mut self) {
        if let Some(p) = &mut self.picker {
            p.list.cancel();
        }
    }

    pub fn update(&mut self, now: u64) {
        if let Some(p) = &mut self.picker {
            p.list.update(now);
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        c.sprite(fb, BACKGROUND, ORIGIN.0, ORIGIN.1);
        Text::new(ltrb(69, 74, 571, 89), "Population Graphs", 7, TITLE_COLOUR)
            .align(HAlign::Centre, VAlign::Top)
            .draw(fb, f);
        let prompt = |r, text| Text::new(r, text, 3, PROMPT_COLOUR).multi().spacing(-3);
        prompt(ltrb(86, 102, 235, 133), "Select the species to graph:").draw(fb, f);
        prompt(ltrb(139, 358, 369, 399), "Select the number|of years to graph:").draw(fb, f);
        for (r, name) in SLOTS.iter().zip(&self.names) {
            Text::new(*r, name, 3, colour::BLACK).centred().multi().draw(fb, f);
        }
        for y in Years::ALL {
            let r = y.button();
            if y == self.years {
                c.sprite(fb, CHOSEN, r.x + 3, r.y + 2);
            }
            Text::new(r, &y.number().to_string(), 3, colour::BLACK).centred().draw(fb, f);
        }
        self.draw_plot(fb, c);
        if let Some(p) = &self.picker {
            p.list.draw(fb, c, c.pointer, |fb, i, r, text| {
                if let Some((name, _)) = p.items.get(i) {
                    f.draw(fb, widgets::font(0), r.x + 8, r.y, name, text);
                }
            });
        }
    }

    fn draw_plot(&self, fb: &mut Framebuffer, c: &Common) {
        let fonts = &c.fonts;
        fill(fb, Rect::new(LEFT, TOP, WIDTH + 1, HEIGHT + 1), colour::BLACK);
        for k in 1..5 {
            crate::ui::vline(fb, grid_x(k), TOP, TOP + HEIGHT, GRID);
            crate::ui::hline(fb, LEFT, LEFT + WIDTH, grid_y(k), GRID);
        }
        let max = self.series.iter().flatten().flat_map(|s| s.iter().copied()).max().unwrap_or(0);
        let m = scale(max);
        let h = fonts.line_height(widgets::font(3));
        for k in 0..6 {
            let value = (m / 5 * u32::try_from(k).unwrap_or(0)).to_string();
            let y = grid_y(k) - h / 2;
            Text::new(ltrb(250, y, 268, y + h), &value, 3, AXIS_COLOUR)
                .align(HAlign::Right, VAlign::Centre)
                .draw(fb, fonts);
        }
        for (k, label) in (0..).zip(self.years.x_labels()) {
            let x = grid_x(k);
            Text::new(ltrb(x - 30, 330, x + 30, 342), &label, 3, AXIS_COLOUR)
                .align(HAlign::Centre, VAlign::Top)
                .multi()
                .spacing(-3)
                .draw(fb, fonts);
        }
        for (series, &colour) in self.series.iter().zip(&LINES) {
            let Some(values) = series else { continue };
            let points: Vec<(i32, i32)> =
                values.iter().enumerate().map(|(i, &v)| point(i, v, m)).collect();
            for w in points.windows(2) {
                if let [a, b] = w {
                    line(fb, *a, *b, colour);
                }
            }
        }
    }

    pub fn tip(x: i32, y: i32) -> Option<Tip> {
        let controls = [(BACK, BACK_TIP), (PRINT, "Print Population Graph")];
        widgets::tip_of(&controls, TIP_PAGE, x, y)
    }
}

/// A one-pixel line from `a` to `b` (Bresenham), both ends included.
pub fn line(fb: &mut Framebuffer, a: (i32, i32), b: (i32, i32), colour: u8) {
    let (mut x, mut y) = a;
    let (dx, dy) = ((b.0 - x).abs(), -(b.1 - y).abs());
    let (sx, sy) = (if x < b.0 { 1 } else { -1 }, if y < b.1 { 1 } else { -1 });
    let mut err = dx + dy;
    loop {
        fb.set(x, y, colour);
        if (x, y) == b {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use park_formats::object_table::Category;
    use park_platform::Size;

    use super::*;
    use crate::pda::identa::tests::species;

    #[test]
    fn scale_rounding() {
        assert_eq!(scale(0), 10);
        assert_eq!(scale(4), 10);
        assert_eq!(scale(11), 20);
        assert_eq!(scale(100), 100);
        assert_eq!(scale(101), 200);
        assert_eq!(scale(1_000), 1_000);
        assert_eq!(scale(1_001), 2_000);
        assert_eq!(scale(12_345), 13_000);
    }

    #[test]
    fn points_and_grid() {
        assert_eq!(point(0, 0, 10), (523, 327), "now, bottom right");
        assert_eq!(point(49, 10, 10), (270, 133), "oldest, top left");
        assert_eq!(point(1, 5, 10), (523 - 5, 327 - 97));
        // The grid and y labels at fifths, as on the original (lines at 171, 210, 249, 288).
        assert_eq!([grid_y(4), grid_y(3), grid_y(2), grid_y(1)], [171, 210, 249, 288]);
        assert_eq!([grid_x(1), grid_x(4), grid_x(5)], [320, 472, 523]);
    }

    #[test]
    fn axis_labels() {
        assert_eq!(Years::One.x_labels()[0], "12 Mo.|ago");
        assert_eq!(
            Years::Five.x_labels(),
            ["5 Yrs.|ago", "4", "3", "2", "1", "Now"].map(String::from)
        );
        assert_eq!(Years::Fifty.x_labels()[1..5], ["40", "30", "20", "10"].map(String::from));
        assert_eq!(Years::Hundred.x_labels()[4], "20");
    }

    #[test]
    fn picker_lists_species_with_values_by_name() {
        let mut list = vec![
            species(1, Category::Tree, 0),
            species(2, Category::Bird, 0),
            species(3, Category::PeopleStuff, 0),
            species(4, Category::Mammal, 0),
        ];
        list[0].name = "Oak".into();
        list[1].name = "Hawk".into();
        list[2].name = "Bench".into();
        list[3].name = "Deer".into();
        let cat = Catalogue::new(list);
        let items = picker_items(&cat, |t| {
            let mut v = [0; POINTS];
            v[49] = u32::from(t.0 != 4);
            v
        });
        let names: Vec<&str> = items.iter().map(|i| i.0.as_str()).collect();
        assert_eq!(names, ["(NONE)", "Hawk", "Oak"], "structures and all-zero series left out");
    }

    #[test]
    fn lines_join_their_ends() {
        let mut fb = Framebuffer::new(Size::new(20, 20));
        line(&mut fb, (1, 1), (10, 4), 7);
        line(&mut fb, (5, 15), (5, 2), 8);
        assert_eq!((fb.get(1, 1), fb.get(10, 4)), (Some(7), Some(7)));
        assert_eq!((1..=15).filter(|&y| fb.get(5, y) == Some(8)).count(), 14);
    }
}

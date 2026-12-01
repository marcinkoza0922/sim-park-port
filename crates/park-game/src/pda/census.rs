//! Park Census (`pda.md` §9): the species present, most numerous first, with the warning
//! marks of unhappy species.

use park_platform::Framebuffer;

use super::adapter::{self, Catalogue, Species};
use super::info::{BACK, BACK_TIP};
use super::list::{self, List, Style};
use super::widgets::{self, ORIGIN, TIP_PAGE, Text};
use super::{Go, PageId, sound};
use crate::common::Common;
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, Rect, VAlign, colour, ltrb};

const BACKGROUND: u32 = 309;
const MOUTH: u32 = 345;
const SKULL: u32 = 346;
const TITLE_COLOUR: u8 = 223;
const RED: u8 = 143;
const LISTS: [Rect; 2] = [ltrb(130, 141, 308, 350), ltrb(335, 141, 513, 350)];
const PRINT: Rect = ltrb(506, 76, 552, 113);
const STYLE: Style =
    Style { a: 150, b: 184, text: 0, hover: false, scroll: list::SCROLL, items_from_b: false };
/// A cause's share of *U* from which its icon shows.
const SHARE: f32 = 0.2;

/// The warning marks of one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Marks {
    pub red: bool,
    /// "I'm being overeaten".
    pub mouth: bool,
    /// "I'm starving".
    pub skull: bool,
}

/// The marks for a species (`pda.md` §9, Park Census): with *P* its own live count, *U* its
/// running total, nothing when *P* = 0; red when *U* > *P* · ⌊max health / 3⌋, and then each
/// cause with at least a fifth of *U* adds its icon.
pub fn marks(s: &Species) -> Marks {
    if s.live == 0 {
        return Marks::default();
    }
    let t = s.tallies;
    let limit = s.live as f32 * f32::from(s.max_health / 3);
    if t.total <= limit {
        return Marks::default();
    }
    Marks {
        red: true,
        mouth: t.predation / t.total >= SHARE,
        skull: t.starvation / t.total >= SHARE,
    }
}

/// One row: "name (count)" and its marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub text: String,
    pub marks: Marks,
}

/// The rows of one list: every available plant (or animal) with a population, in the order
/// [`census_order`] leaves plants and animals together.
pub fn rows(cat: &Catalogue, plants: bool) -> Vec<Row> {
    let present: Vec<&Species> =
        cat.iter().filter(|s| s.is_natural() && s.available && s.population > 0).collect();
    census_order(present, |s| s.population)
        .into_iter()
        .filter(|s| if plants { s.is_plant() } else { s.is_animal() })
        .map(|s| Row { text: format!("{} ({})", s.name, s.population), marks: marks(s) })
        .collect()
}

/// The census sort (`pda.md` Park Census, R13 question 4), not a stable sort: walk the list
/// from the head comparing each entry with the one after it; one with a smaller count than
/// its successor moves to the end, and the walk carries on from that successor. A walk runs to
/// the list's current end (entries moved earlier in the same walk are compared again); walks
/// repeat until one moves nothing. Highest count first; equal counts in the order the moves
/// leave them. `items` comes in type order.
pub fn census_order<T>(mut items: Vec<T>, count: impl Fn(&T) -> u32) -> Vec<T> {
    loop {
        let mut moved = false;
        let mut i = 0;
        // At a fixed `i` every move puts a larger count there, so each walk ends.
        while let (Some(a), Some(b)) = (items.get(i), items.get(i + 1)) {
            if count(a) < count(b) {
                let item = items.remove(i);
                items.push(item);
                moved = true;
            } else {
                i += 1;
            }
        }
        if !moved {
            return items;
        }
    }
}

#[derive(Debug)]
pub struct Census {
    rows: [Vec<Row>; 2],
    lists: [List; 2],
}

impl Census {
    pub fn new(c: &Common) -> Self {
        let cat = adapter::catalogue(c);
        let rows = [rows(&cat, true), rows(&cat, false)];
        let [p, a] = LISTS;
        let lists = [
            List::new(p, STYLE, rows[0].len(), &c.fonts),
            List::new(a, STYLE, rows[1].len(), &c.fonts),
        ];
        Self { rows, lists }
    }

    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        if BACK.contains(x, y) {
            c.sounds.play(sound::BACK_TO_INFO);
            return Some(Go::Page(PageId::Info));
        }
        if PRINT.contains(x, y) {
            return Some(Go::Print("Park Census"));
        }
        for l in &mut self.lists {
            l.press_mode(x, y, c.now, c.touch_mode, false);
        }
        None
    }

    pub fn moved(&mut self, y: i32) {
        self.lists.iter_mut().for_each(|l| l.moved(y));
    }

    pub fn wheel(&mut self, x: i32, y: i32, rows: i32) {
        self.lists.iter_mut().for_each(|l| {
            l.wheel(x, y, rows);
        });
    }

    pub fn release(&mut self) {
        self.lists.iter_mut().for_each(List::release);
    }

    pub fn cancel(&mut self) {
        self.lists.iter_mut().for_each(List::cancel);
    }

    pub fn update(&mut self, now: u64) {
        self.lists.iter_mut().for_each(|l| l.update(now));
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        c.sprite(fb, BACKGROUND, ORIGIN.0, ORIGIN.1);
        let top = |r, text, font| {
            Text::new(r, text, font, TITLE_COLOUR).align(HAlign::Centre, VAlign::Top)
        };
        top(ltrb(69, 74, 571, 109), "Park Census", 7).draw(fb, f);
        Text::new(ltrb(130, 119, 308, 140), "Plants", 5, TITLE_COLOUR).centred().draw(fb, f);
        top(ltrb(335, 119, 513, 140), "Animals", 5).draw(fb, f);
        for (l, rows) in self.lists.iter().zip(&self.rows) {
            l.draw(fb, c, c.pointer, |fb, i, r, text| {
                let Some(row) = rows.get(i) else { return };
                let colour = if row.marks.red { RED } else { text };
                f.draw(fb, widgets::font(0), r.x + 2, r.y, &row.text, colour);
                if row.marks.mouth {
                    c.sprite(fb, MOUTH, r.x + 138, r.y);
                }
                if row.marks.skull {
                    let x = if row.marks.mouth { r.x + 123 } else { r.x + 138 };
                    c.sprite(fb, SKULL, x, r.y);
                }
            });
        }
        c.sprite(fb, SKULL, 224, 366);
        Text::new(ltrb(244, 366, 349, 384), "I'm starving", 0, colour::BLACK).draw(fb, f);
        c.sprite(fb, MOUTH, 354, 366);
        Text::new(ltrb(374, 366, 539, 384), "I'm being overeaten", 0, colour::BLACK).draw(fb, f);
    }

    pub fn tip(x: i32, y: i32) -> Option<Tip> {
        let controls = [(BACK, BACK_TIP), (PRINT, "Print Park Census")];
        widgets::tip_of(&controls, TIP_PAGE, x, y)
    }
}

#[cfg(test)]
mod tests {
    use park_formats::object_table::Category;

    use super::*;
    use crate::pda::adapter::Tallies;
    use crate::pda::identa::tests::species;

    #[test]
    fn census_order_reproduces_the_observed_columns() {
        // R13's park (`pda.md` question 4), in type order.
        let park = [
            (51, "Alder", 4, true),
            (58, "Bearberry", 3, true),
            (77, "Bluebell", 3, true),
            (86, "Buffalo Grass", 1, true),
            (101, "Armadillo", 4, false),
            (102, "Bat", 4, false),
            (106, "Bobcat", 1, false),
            (130, "Blue Jay", 4, false),
            (131, "Bluebird", 4, false),
            (141, "Hawk", 1, false),
            (155, "Warbler", 1, false),
            (157, "Alligator", 1, false),
            (171, "Box Turtle", 4, false),
        ];
        let mut list: Vec<Species> = (1..=171).map(|t| species(t, Category::Mammal, 0)).collect();
        for (t, name, count, plant) in park {
            let category = if plant { Category::Tree } else { Category::Mammal };
            let s = &mut list[usize::from(t) - 1];
            *s = species(t, category, count);
            s.name = name.into();
        }
        let cat = Catalogue::new(list);
        let names = |plants| -> Vec<String> {
            let rows = rows(&cat, plants).into_iter();
            rows.map(|r| r.text.split(" (").next().unwrap().to_owned()).collect()
        };
        assert_eq!(names(true), ["Alder", "Bluebell", "Bearberry", "Buffalo Grass"]);
        let animals = [
            "Armadillo",
            "Bat",
            "Blue Jay",
            "Bluebird",
            "Box Turtle",
            "Hawk",
            "Bobcat",
            "Alligator",
            "Warbler",
        ];
        assert_eq!(names(false), animals);
    }

    #[test]
    fn census_order_is_highest_first() {
        let counts = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 0, 7];
        let sorted = census_order(counts.to_vec(), |&c| c);
        let mut expected = counts.to_vec();
        expected.sort_by(|a, b| b.cmp(a));
        assert_eq!(sorted, expected);
    }

    #[test]
    fn sorted_by_count_plants_and_animals_together() {
        let mut list = vec![
            species(1, Category::GrassOrFlower, 1),
            species(2, Category::GrassOrFlower, 3),
            species(3, Category::GrassOrFlower, 1),
            species(4, Category::Mammal, 2),
            species(5, Category::Shrub, 0),
        ];
        list[0].name = "Zinnia".into();
        list[1].name = "Aster".into();
        list[2].name = "Bluebell".into();
        let cat = Catalogue::new(list);
        let texts: Vec<String> = rows(&cat, true).into_iter().map(|r| r.text).collect();
        assert_eq!(texts, ["Aster (3)", "Zinnia (1)", "Bluebell (1)"]);
        assert_eq!(rows(&cat, false).len(), 1);
    }

    #[test]
    fn warning_marks() {
        let mut s = species(1, Category::Mammal, 4);
        s.live = 4;
        s.max_health = 31; // ⌊31/3⌋ = 10: U must exceed 40
        s.tallies = Tallies { total: 40.0, predation: 40.0, starvation: 0.0 };
        assert_eq!(marks(&s), Marks::default());
        s.tallies = Tallies { total: 41.0, predation: 9.0, starvation: 30.0 };
        assert_eq!(marks(&s), Marks { red: true, mouth: true, skull: true });
        s.tallies.predation = 8.0;
        assert_eq!(marks(&s), Marks { red: true, mouth: false, skull: true });
        s.tallies.total = 0.0;
        assert_eq!(marks(&s), Marks::default(), "after a load U is 0 (R13): no marks");
        s.tallies.total = 41.0;
        s.live = 0;
        assert_eq!(marks(&s), Marks::default(), "no individuals: no marks");
    }
}

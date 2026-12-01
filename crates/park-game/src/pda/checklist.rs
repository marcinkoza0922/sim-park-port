//! Species Checklist (`pda.md` §5): the identified species first, then the others present
//! in the park, plants left and animals right.

use park_platform::Framebuffer;

use super::Go;
use super::adapter::{self, Catalogue};
use super::list::{self, List, Style};
use super::widgets::{self, ORIGIN, TIP_PAGE, Text};
use crate::common::Common;
use crate::ui::tooltip::Tip;
use crate::ui::{Rect, ltrb};

const BACKGROUND: u32 = 303;
const TICK: u32 = 313;
const TITLE: Rect = ltrb(119, 65, 521, 92);
const PLANTS: Rect = ltrb(164, 95, 197, 119);
const ANIMALS: Rect = ltrb(384, 95, 546, 119);
const LISTS: [Rect; 2] = [ltrb(109, 118, 310, 375), ltrb(331, 118, 532, 375)];
const PRINT: Rect = ltrb(528, 62, 574, 99);
const COLOUR: u8 = 51;
const STYLE: Style =
    Style { a: 198, b: 199, text: 0, hover: false, scroll: list::SCROLL, items_from_b: true };

/// One row: the name and whether it carries the tick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub identified: bool,
}

/// The rows of one list: every available plant (or animal) that is identified or present,
/// sorted by the original's internal entry ("*" + name for identified species, so they come
/// first), in byte order. Plant names are cut at the first "(".
pub fn rows(cat: &Catalogue, plants: bool) -> Vec<Row> {
    let mut out: Vec<(String, Row)> = cat
        .iter()
        .filter(|s| if plants { s.is_plant() } else { s.is_animal() })
        .filter(|s| s.available && (s.identified || s.population > 0))
        .map(|s| {
            let name = if plants {
                s.name.split('(').next().unwrap_or_default().trim_end().to_owned()
            } else {
                s.name.clone()
            };
            let key = format!("{}{name}", if s.identified { "*" } else { "" });
            (key, Row { name, identified: s.identified })
        })
        .collect();
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    out.into_iter().map(|(_, r)| r).collect()
}

#[derive(Debug)]
pub struct Checklist {
    title: String,
    rows: [Vec<Row>; 2],
    lists: [List; 2],
}

impl Checklist {
    pub fn new(c: &Common) -> Self {
        let cat = adapter::catalogue(c);
        let rows = [rows(&cat, true), rows(&cat, false)];
        let [p, a] = LISTS;
        let lists = [
            List::new(p, STYLE, rows[0].len(), &c.fonts),
            List::new(a, STYLE, rows[1].len(), &c.fonts),
        ];
        Self { title: format!("{}'s Species Checklist", c.sim.view().name), rows, lists }
    }

    /// Scroll bars and the Print Species Checklist button react (rows don't).
    pub fn press(&mut self, x: i32, y: i32, c: &Common) -> Option<Go> {
        if PRINT.contains(x, y) {
            return Some(Go::Print("Species Checklist"));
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
        Text::new(TITLE, &self.title, 17, COLOUR).centred().draw(fb, f);
        Text::new(PLANTS, "Plants", 5, COLOUR).draw(fb, f);
        Text::new(ANIMALS, "Animals", 5, COLOUR).draw(fb, f);
        for (l, rows) in self.lists.iter().zip(&self.rows) {
            l.draw(fb, c, c.pointer, |fb, i, r, text| {
                let Some(row) = rows.get(i) else { return };
                if row.identified {
                    c.sprite(fb, TICK, r.x + 8, r.y);
                }
                f.draw(fb, widgets::font(0), r.x + 33, r.y, &row.name, text);
            });
        }
    }

    pub fn tip(x: i32, y: i32) -> Option<Tip> {
        PRINT.contains(x, y).then(|| widgets::tip(TIP_PAGE, PRINT, "Print Species Checklist"))
    }
}

#[cfg(test)]
mod tests {
    use park_formats::object_table::Category;

    use super::*;
    use crate::pda::identa::tests::species;

    #[test]
    fn identified_first_then_present_by_name() {
        let mut list = vec![
            species(1, Category::Tree, 2),
            species(2, Category::Shrub, 0),
            species(3, Category::GrassOrFlower, 1),
            species(4, Category::Mammal, 1),
            species(5, Category::Tree, 0),
        ];
        list[0].name = "Oak".into();
        list[1].name = "Sage (Big)".into();
        list[1].identified = true;
        list[2].name = "Aster".into();
        list[4].name = "Ash".into();
        list[4].available = false;
        let cat = Catalogue::new(list);
        let plants = rows(&cat, true);
        let names: Vec<&str> = plants.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Sage", "Aster", "Oak"], "identified first, cut at '('");
        assert!(plants[0].identified && !plants[1].identified);
        assert_eq!(rows(&cat, false).len(), 1);
    }
}

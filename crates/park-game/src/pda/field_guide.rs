//! Field Guide (`pda.md` §6): an index of the available species of each category, and a
//! page per species from the encyclopedia text over its picture.

use park_formats::encyclopedia::Page;
use park_formats::spd::ResourceType;
use park_platform::Framebuffer;
use park_sim::ObjectType;

use super::adapter::{self, Catalogue};
use super::widgets::{self, CATEGORIES, ORIGIN, TIP_PAGE, Text};
use super::{Go, sound};
use crate::common::Common;
use crate::text::Fonts;
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, Rect, VAlign, ltrb};

const INDEX_BASE: u32 = 12_500;
const PAGE_BASE: u32 = 12_000;
const TEXT_BASE: u32 = 13_000;
const NAME_CHARS: usize = 20;
const HOT: u8 = 50;

/// Title (section 1) colours by category; the index entries' and sections 3–4's; section 2's
/// and the list items'; section 5's heading.
const TITLE_COLOUR: [u8; 6] = [242, 150, 150, 57, 242, 57];
const ENTRY_COLOUR: [u8; 6] = [242, 112, 112, 137, 242, 137];
const SCIENTIFIC_COLOUR: [u8; 6] = [53, 153, 153, 57, 53, 57];
const HEADING_COLOUR: [u8; 6] = [141, 150, 150, 143, 141, 143];

/// (previous, next, play sound) set by showing each index; `None` keeps the play area.
const BUTTONS: [(Rect, Rect, Option<Rect>); 6] = [
    (ltrb(78, 376, 107, 402), ltrb(530, 377, 559, 403), None),
    (ltrb(73, 379, 102, 405), ltrb(537, 380, 566, 406), None),
    (ltrb(73, 379, 102, 405), ltrb(537, 380, 566, 406), None),
    (ltrb(82, 377, 111, 403), ltrb(530, 376, 559, 402), Some(ltrb(522, 67, 561, 106))),
    (ltrb(73, 379, 102, 405), ltrb(537, 380, 566, 405), Some(ltrb(524, 68, 564, 107))),
    (ltrb(79, 378, 108, 404), ltrb(529, 377, 558, 403), None),
];
/// The positions when the page is opened.
const OPENED: [Rect; 3] =
    [ltrb(74, 380, 103, 407), ltrb(536, 380, 566, 407), ltrb(523, 67, 566, 110)];

/// The index of bar category `i`: its available types by object-table name, byte order.
pub fn entries(cat: &Catalogue, i: usize) -> Vec<(String, ObjectType)> {
    let Some(&category) = CATEGORIES.get(i) else { return Vec::new() };
    let mut out: Vec<(String, ObjectType)> = cat
        .iter()
        .filter(|s| s.category == category && s.available)
        .map(|s| (s.name.clone(), s.object_type))
        .collect();
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    out
}

/// Entry `k` of `n`'s rectangle: the first ⌈n/2⌉ in the left column (x 189–320), the rest
/// in the right (x 379–510), rows `h` apart from y = 129 + `h`, each `h` + 1 tall.
pub fn entry_rect(k: usize, n: usize, h: i32) -> Rect {
    let left = n.div_ceil(2);
    let (x0, x1, row) = if k < left { (189, 320, k) } else { (379, 510, k - left) };
    let y = 129 + h + h * i32::try_from(row).unwrap_or(0);
    ltrb(x0, y, x1, y + h + 1)
}

#[derive(Debug)]
pub struct FieldGuide {
    category: usize,
    entries: Vec<(String, ObjectType)>,
    /// The species page shown, with its text and whether it has a call.
    species: Option<(ObjectType, Option<Page>, bool)>,
    prev: Rect,
    next: Rect,
    play: Rect,
}

impl FieldGuide {
    /// Always opens on the Trees index.
    pub fn new(c: &Common) -> Self {
        let [prev, next, play] = OPENED;
        let mut page = Self { category: 0, entries: Vec::new(), species: None, prev, next, play };
        page.index(c, 0);
        page
    }

    /// Opens on species `t`'s page (the Identa-Species result's book).
    pub fn with_species(c: &Common, t: ObjectType) -> Self {
        let mut page = Self::new(c);
        let category = c.sim.tables().record(t).map(|r| r.category);
        if let Some(i) = category.and_then(widgets::category_index) {
            page.index(c, i);
            page.open(c, t);
        }
        page
    }

    /// Shows bar category `i`'s index (and sets the buttons' positions).
    fn index(&mut self, c: &Common, i: usize) {
        self.category = i;
        self.entries = entries(&adapter::catalogue(c), i);
        self.species = None;
        if let Some(&(prev, next, play)) = BUTTONS.get(i) {
            self.prev = prev;
            self.next = next;
            if let Some(p) = play {
                self.play = p;
            }
        }
    }

    fn open(&mut self, c: &Common, t: ObjectType) {
        let n = u32::from(t.0);
        let text = c.data.resource(ResourceType::ENCYCLOPEDIA, TEXT_BASE + n);
        let page = text.and_then(|b| Page::parse(b).ok());
        let has_call = c.data.sound(sound::CALL_BASE + n).is_some();
        self.species = Some((t, page, has_call));
    }

    /// The index entry `step` away from the species shown, wrapping.
    fn step(&self, step: isize) -> Option<ObjectType> {
        let (t, ..) = self.species.as_ref()?;
        let n = isize::try_from(self.entries.len()).ok().filter(|&n| n > 0)?;
        let k = isize::try_from(self.entries.iter().position(|e| e.1 == *t)?).ok()?;
        let k = usize::try_from((k + step).rem_euclid(n)).ok()?;
        self.entries.get(k).map(|e| e.1)
    }

    fn entry_at(&self, fonts: &Fonts, x: i32, y: i32) -> Option<usize> {
        let h = fonts.line_height(widgets::font(3));
        let n = self.entries.len();
        (0..n).find(|&k| entry_rect(k, n, h).contains(x, y))
    }

    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        if let Some(i) = widgets::category_at(x, y) {
            if i != self.category || self.species.is_some() {
                c.sounds.play(sound::CATEGORY);
                self.index(c, i);
            }
            return None;
        }
        match &self.species {
            None => {
                if let Some(k) = self.entry_at(&c.fonts, x, y)
                    && let Some(&(_, t)) = self.entries.get(k)
                {
                    c.sounds.play(sound::GUIDE_ENTRY);
                    self.open(c, t);
                }
            }
            Some((t, _, has_call)) => {
                let (t, has_call) = (*t, *has_call);
                if self.play.contains(x, y) {
                    if has_call {
                        c.sounds.play(sound::CALL_BASE + u32::from(t.0));
                    }
                } else if self.next.contains(x, y) || self.prev.contains(x, y) {
                    let step = if self.next.contains(x, y) { 1 } else { -1 };
                    if let Some(t) = self.step(step) {
                        c.sounds.play(sound::GUIDE_STEP);
                        self.open(c, t);
                    }
                }
            }
        }
        None
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let fonts = &c.fonts;
        let i = self.category;
        let pick = |table: &[u8; 6]| table.get(i).copied().unwrap_or(0);
        match &self.species {
            None => {
                let bg = INDEX_BASE + u32::try_from(i).unwrap_or(0);
                c.sprite(fb, bg, ORIGIN.0, ORIGIN.1);
                let name = widgets::CATEGORY_NAMES.get(i).copied().unwrap_or_default();
                Text::new(ltrb(69, 99, 571, 109), name, 17, pick(&TITLE_COLOUR))
                    .align(HAlign::Centre, VAlign::Top)
                    .draw(fb, fonts);
                let h = fonts.line_height(widgets::font(3));
                let hot = self.entry_at(fonts, c.pointer.0, c.pointer.1);
                let n = self.entries.len();
                for (k, (name, _)) in self.entries.iter().enumerate() {
                    let name: String = name.chars().take(NAME_CHARS).collect();
                    let colour = if hot == Some(k) { HOT } else { pick(&ENTRY_COLOUR) };
                    Text::new(entry_rect(k, n, h), &name, 3, colour).draw(fb, fonts);
                }
            }
            Some((t, page, _)) => {
                c.sprite(fb, PAGE_BASE + u32::from(t.0), ORIGIN.0, ORIGIN.1);
                if let Some(p) = page {
                    draw_page(fb, fonts, p, i);
                }
            }
        }
        widgets::draw_category_bar(fb, c, i, [false; 6]);
    }

    pub fn tip(&self, x: i32, y: i32) -> Option<Tip> {
        if let Some((_, _, has_call)) = &self.species {
            let mut controls = vec![(self.next, "Next species"), (self.prev, "Previous species")];
            if *has_call {
                controls.insert(0, (self.play, "Play sound for this species"));
            }
            if let Some(tip) = widgets::tip_of(&controls, TIP_PAGE, x, y) {
                return Some(tip);
            }
        }
        widgets::category_tip(x, y)
    }
}

/// A label centred at the top of its rectangle.
fn top_text(r: Rect, text: &str, font: u8, colour: u8) -> Text<'_> {
    Text::new(r, text, font, colour).align(HAlign::Centre, VAlign::Top)
}

/// A species page's text (`pda.md` §6): the Trees layout keeps sections 3–5 beside the tree.
fn draw_page(fb: &mut Framebuffer, f: &Fonts, p: &Page, i: usize) {
    let trees = i == 0;
    let pick = |table: &[u8; 6]| table.get(i).copied().unwrap_or(0);
    top_text(ltrb(69, 79, 571, 119), &p.name, 17, pick(&TITLE_COLOUR)).draw(fb, f);
    top_text(ltrb(69, 104, 571, 119), &p.scientific_name, 16, pick(&SCIENTIFIC_COLOUR)).draw(fb, f);
    let (third, fourth, heading, items) = if trees {
        (
            ltrb(101, 123, 385, 195),
            ltrb(189, 229, 385, 292),
            ltrb(257, 305, 385, 319),
            ltrb(257, 321, 385, 458),
        )
    } else {
        (
            ltrb(101, 123, 558, 195),
            ltrb(101, 205, 270, 292),
            ltrb(102, 301, 270, 319),
            ltrb(103, 317, 369, 458),
        )
    };
    let mut paragraph = |r: Rect, text: &str| {
        Text::new(r, text, 3, pick(&ENTRY_COLOUR)).multi().spacing(-1).draw(fb, f);
    };
    paragraph(third, &p.description);
    paragraph(fourth, &p.notes);
    Text::new(heading, &p.list_heading, 16, pick(&HEADING_COLOUR)).draw(fb, f);
    let list: Vec<String> = p.list.iter().map(|item| format!("  \u{b7}{item}")).collect();
    Text::new(items, &list.join("|"), 3, pick(&SCIENTIFIC_COLOUR)).multi().spacing(-1).draw(fb, f);
}

#[cfg(test)]
mod tests {
    use park_formats::object_table::Category;

    use super::*;
    use crate::pda::identa::tests::species;

    #[test]
    fn index_lists_available_types_by_name_in_two_columns() {
        let mut list = vec![
            species(1, Category::Tree, 0),
            species(2, Category::Tree, 0),
            species(3, Category::Tree, 4),
            species(4, Category::Mammal, 1),
        ];
        list[0].name = "White Oak".into();
        list[1].name = "Alder".into();
        list[2].name = "Beech".into();
        list[2].available = false;
        let cat = Catalogue::new(list);
        let e = entries(&cat, 0);
        assert_eq!(e.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Alder", "White Oak"]);
        // 20 trees: 10 per column; 5 entries: 3 left, 2 right.
        assert_eq!(entry_rect(0, 20, 14), ltrb(189, 143, 320, 158));
        assert_eq!(entry_rect(9, 20, 14).y, 143 + 9 * 14);
        assert_eq!(entry_rect(10, 20, 14), ltrb(379, 143, 510, 158));
        assert_eq!(entry_rect(2, 5, 14).x, 189);
        assert_eq!(entry_rect(3, 5, 14), ltrb(379, 143, 510, 158));
    }

    #[test]
    fn previous_and_next_wrap_in_index_order() {
        let mut g = FieldGuide {
            category: 0,
            entries: vec![
                ("A".into(), ObjectType(5)),
                ("B".into(), ObjectType(2)),
                ("C".into(), ObjectType(9)),
            ],
            species: Some((ObjectType(5), None, false)),
            prev: OPENED[0],
            next: OPENED[1],
            play: OPENED[2],
        };
        assert_eq!(g.step(1), Some(ObjectType(2)));
        assert_eq!(g.step(-1), Some(ObjectType(9)), "wraps to the last");
        g.species = Some((ObjectType(9), None, false));
        assert_eq!(g.step(1), Some(ObjectType(5)), "wraps to the first");
    }

    #[test]
    fn button_positions_follow_the_indexes_shown() {
        // Mammals set the play area; Reptiles keep it (the stale-position quirk).
        let (_, _, mammals) = BUTTONS[3];
        let (_, _, reptiles) = BUTTONS[5];
        assert_eq!(mammals, Some(ltrb(522, 67, 561, 106)));
        assert_eq!(reptiles, None);
    }
}

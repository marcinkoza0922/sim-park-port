//! Identa-Species (`pda.md` §4): a random unidentified species living in the park, its
//! picture, the category's decision tree to narrow it down, and a guess from the possible
//! species.

use park_formats::call_text::identify::{Outcome, Tree};
use park_formats::spd::ResourceType;
use park_platform::Framebuffer;
use park_sim::ObjectType;

use super::adapter::{self, Catalogue, Species};
use super::list::{self, Hit, List, Style};
use super::rng::{self, Rng};
use super::statement;
use super::widgets::{self, CATEGORIES, ORIGIN, TIP_PAGE, Text};
use super::{Go, sound};
use crate::common::Common;
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, Rect, VAlign, colour, ltrb};

const BACKGROUND: u32 = 302;
const PICTURE_BASE: u32 = 10_000;
const BUTTON: u32 = 319;
const BUTTON_PRESSED: u32 = 320;
const CORRECT: u32 = 316;
const SORRY: u32 = 317;
const TREES: u32 = 14_000;

const TITLE: Rect = ltrb(74, 59, 389, 79);
const POSSIBLE: Rect = ltrb(401, 59, 571, 79);
const PICTURE: Rect = ltrb(77, 78, 387, 278);
const QUESTION: Rect = ltrb(248, 289, 388, 356);
const ANSWERS: [Rect; 2] = [ltrb(81, 288, 233, 350), ltrb(404, 288, 556, 350)];
const LIST: Rect = ltrb(397, 81, 565, 278);
pub const STATEMENT: Rect = ltrb(77, 357, 557, 405);
/// The result box's modal area and the box (its picture).
const MODAL: Rect = ltrb(69, 59, 571, 412);
const RESULT: Rect = ltrb(120, 106, 520, 364);
const NEXT: Rect = ltrb(138, 297, 215, 342);
const RESULT_RIGHT: Rect = ltrb(424, 297, 500, 342);

const TEXT: u8 = 197;
const LIST_STYLE: Style =
    Style { a: 193, b: 192, text: TEXT, hover: true, scroll: list::SCROLL, items_from_b: false };
/// The list's text colour when it holds a single species.
const SINGLE: u8 = 150;
const MARK_HOT: u8 = 249;

const NO_MORE: [&str; 6] =
    ["trees", "shrubs", "grasses or flowers", "mammals", "birds", "reptiles or amphibians"];

/// Where the page was, for the session (`pda.md` §4, Opening the page).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Memory {
    pub category: usize,
    /// The species being identified and the tree node reached.
    pub place: Option<(ObjectType, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Right,
    Wrong,
}

#[derive(Debug)]
pub struct Identa {
    category: usize,
    tree: Option<Tree>,
    species: Option<ObjectType>,
    path: String,
    dark: [bool; 6],
    /// The possible species: the tree's name and the type.
    items: Vec<(String, ObjectType)>,
    list: List,
    verdict: Option<Verdict>,
    /// Pointer position frozen when `verdict` opened, keeping the clicked row highlighted.
    verdict_pointer: (i32, i32),
    /// An answer button held down.
    pressed: Option<usize>,
}

/// Whether a species can be picked for identification in bar category `i`: in the
/// category, not identified, available and present (`pda.md` §4).
pub fn qualifies(s: &Species, i: usize) -> bool {
    CATEGORIES.get(i) == Some(&s.category) && !s.identified && s.available && s.population > 0
}

/// A random scan for a species of bar category `i` to identify.
pub fn search(cat: &Catalogue, rng: &mut Rng, i: usize) -> Option<ObjectType> {
    let t = rng::scan(rng, cat.len(), |t| cat.get(t).is_some_and(|s| qualifies(s, i)))?;
    Some(ObjectType(u16::try_from(t).ok()?))
}

/// The species lines at or below node `path`, sorted by the tree's names in byte order.
pub fn possible(tree: &Tree, path: &str) -> Vec<(String, ObjectType)> {
    let mut out: Vec<(String, ObjectType)> = tree
        .nodes
        .iter()
        .filter(|n| n.path.starts_with(path))
        .filter_map(|n| match &n.outcome {
            Outcome::Species { name, object_type } => {
                Some((name.clone(), ObjectType(u16::try_from(*object_type).ok()?)))
            }
            Outcome::Question { .. } => None,
        })
        .collect();
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    out
}

fn load_tree(c: &Common, i: usize) -> Option<Tree> {
    let id = TREES + u32::try_from(i).ok()?;
    Tree::parse(c.data.resource(ResourceType::CALL_TEXT, id)?).ok()
}

impl Identa {
    pub fn new(c: &mut Common) -> Self {
        let memory = c.pda.identa.clone();
        let mut page = Self {
            category: memory.category,
            tree: None,
            species: None,
            path: String::new(),
            dark: [false; 6],
            items: Vec::new(),
            list: List::new(LIST, LIST_STYLE, 0, &c.fonts),
            verdict: None,
            verdict_pointer: (0, 0),
            pressed: None,
        };
        let cat = adapter::catalogue(c);
        for (i, dark) in page.dark.iter_mut().enumerate() {
            *dark = search(&cat, &mut c.pda.rng, i).is_none();
        }
        match memory.place {
            Some((t, path))
                if cat.get(u32::from(t.0)).is_some_and(|s| qualifies(s, memory.category)) =>
            {
                page.tree = load_tree(c, page.category);
                page.species = Some(t);
                page.path = if page.tree.as_ref().is_some_and(|tr| tr.node(&path).is_some()) {
                    path
                } else {
                    String::new()
                };
                page.refresh(c);
            }
            _ => page.select(c, memory.category),
        }
        page
    }

    /// Selects bar category `i`: its tree, a new species, the root node.
    fn select(&mut self, c: &mut Common, i: usize) {
        self.category = i;
        self.tree = load_tree(c, i);
        let cat = adapter::catalogue(c);
        self.species = search(&cat, &mut c.pda.rng, i);
        if let Some(d) = self.dark.get_mut(i) {
            *d = self.species.is_none();
        }
        self.path.clear();
        self.verdict = None;
        self.refresh(c);
    }

    /// Rebuilds the list for the current node and remembers the place.
    fn refresh(&mut self, c: &mut Common) {
        self.items = match (&self.tree, self.species) {
            (Some(tree), Some(_)) => possible(tree, &self.path),
            _ => Vec::new(),
        };
        self.list = List::new(LIST, LIST_STYLE, self.items.len(), &c.fonts);
        self.list.blank = self.species.is_none();
        c.pda.identa =
            Memory { category: self.category, place: self.species.map(|t| (t, self.path.clone())) };
    }

    /// The species being identified and the list's types.
    pub fn state(&self) -> (Option<ObjectType>, Vec<ObjectType>) {
        (self.species, self.items.iter().map(|i| i.1).collect())
    }

    fn node(&self) -> Option<&park_formats::call_text::identify::Node> {
        self.species?;
        self.tree.as_ref()?.node(&self.path)
    }

    fn answers(&self) -> Option<&[park_formats::call_text::identify::Answer; 2]> {
        match &self.node()?.outcome {
            Outcome::Question { answers, .. } => Some(answers),
            Outcome::Species { .. } => None,
        }
    }

    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        if let Some(verdict) = self.verdict {
            if RESULT.contains(x, y) {
                return self.result_press(verdict, x, y, c);
            }
            if MODAL.contains(x, y) {
                c.sounds.play(sound::OUTSIDE_RESULT);
                return None;
            }
        }
        if let Some(i) = widgets::category_at(x, y) {
            c.sounds.play(sound::CATEGORY);
            self.select(c, i);
            return None;
        }
        if self.verdict.is_some() {
            return None;
        }
        if self.answers().is_some()
            && let Some(i) = ANSWERS.iter().position(|r| r.contains(x, y))
        {
            self.pressed = Some(i);
            return None;
        }
        if let Some(node) = self.node() {
            let pieces = statement::layout(&c.fonts, &node.statement, STATEMENT);
            let hit = pieces.iter().find(|p| p.level != 0 && p.rect.contains(x, y));
            if let Some(back) = hit.and_then(|p| statement::back_to(&self.path, p.level)) {
                c.sounds.play(sound::PHRASE);
                self.path = back;
                self.refresh(c);
                return None;
            }
        }
        if let Hit::Item(i) = self.list.press_mode(x, y, c.now, c.touch_mode, true)
            && let Some(&(_, t)) = self.items.get(i)
        {
            self.verdict_pointer = (x, y);
            self.guess(t, c);
        }
        None
    }

    fn result_press(&mut self, verdict: Verdict, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        if NEXT.contains(x, y) {
            c.sounds.play(sound::RESULT_BUTTON);
            c.sounds.play(sound::CATEGORY);
            self.select(c, self.category);
        } else if RESULT_RIGHT.contains(x, y) {
            match verdict {
                Verdict::Right => {
                    c.sounds.play(sound::RESULT_BUTTON);
                    self.verdict = None;
                    return self.species.map(Go::Species);
                }
                Verdict::Wrong => {
                    c.sounds.play(sound::TRY_AGAIN);
                    self.verdict = None;
                    self.path.clear();
                    self.refresh(c);
                }
            }
        }
        None
    }

    /// A list item clicked: the guess, matched by type number.
    fn guess(&mut self, t: ObjectType, c: &mut Common) {
        if self.species == Some(t) {
            c.sounds.play(sound::RIGHT);
            adapter::identify(c, t);
            // The original runs one scan up to the guessed type (its draws only).
            let n = adapter::catalogue(c).len();
            rng::scan(&mut c.pda.rng, n, |x| x == u32::from(t.0));
            self.verdict = Some(Verdict::Right);
            c.pda.identa.place = None;
        } else {
            c.sounds.play(sound::WRONG);
            self.verdict = Some(Verdict::Wrong);
        }
    }

    pub fn release(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Go> {
        if let Some(i) = self.list.release_item()
            && self.verdict.is_none()
            && let Some(&(_, t)) = self.items.get(i)
        {
            self.verdict_pointer = (x, y);
            self.guess(t, c);
            return None;
        }
        let i = self.pressed.take()?;
        if self.answers().is_some() && ANSWERS.get(i)?.contains(x, y) {
            c.sounds.play(sound::ANSWER);
            self.path.push(if i == 0 { '0' } else { '1' });
            self.refresh(c);
        }
        None
    }

    pub fn cancel(&mut self) {
        self.list.cancel();
        self.pressed = None;
    }

    pub fn moved(&mut self, y: i32) {
        if self.verdict.is_none() {
            self.list.moved(y);
        }
    }

    pub fn wheel(&mut self, rows: i32) {
        if self.verdict.is_none() {
            self.list.scroll(rows);
        }
    }

    pub fn update(&mut self, now: u64) {
        self.list.update(now);
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let f = &c.fonts;
        c.sprite(fb, BACKGROUND, ORIGIN.0, ORIGIN.1);
        let animal = CATEGORIES.get(self.category).is_some_and(|k| k.is_animal());
        if let Some(t) = self.species {
            let title = if animal { "Who is it?" } else { "What is it?" };
            Text::new(TITLE, title, 0, TEXT).align(HAlign::Centre, VAlign::Top).draw(fb, f);
            Text::new(POSSIBLE, "Possible Species", 0, TEXT).draw(fb, f);
            c.sprite(fb, PICTURE_BASE + u32::from(t.0), PICTURE.x, PICTURE.y);
        } else {
            let kind = NO_MORE.get(self.category).copied().unwrap_or_default();
            let text = format!("You have no more {kind} to identify at this time.");
            Text::new(PICTURE, &text, 7, colour::WHITE).centred().multi().draw(fb, f);
        }
        if let Some(node) = self.node() {
            if let Outcome::Question { question, answers } = &node.outcome {
                Text::new(QUESTION, question, 0, TEXT).centred().multi().draw(fb, f);
                for (i, (r, a)) in ANSWERS.iter().zip(answers).enumerate() {
                    let held = self.pressed == Some(i) && r.contains(c.pointer.0, c.pointer.1);
                    c.sprite(fb, if held { BUTTON_PRESSED } else { BUTTON }, r.x, r.y);
                    if let Some((w, h)) = widgets::sprite_size(c, a.picture) {
                        let (px, py) = (r.x + (r.width - w) / 2, r.y + (r.height - h) / 2);
                        c.sprite(fb, a.picture, px, py);
                    }
                }
            }
            let pointer = c.pointer;
            for p in statement::layout(f, &node.statement, STATEMENT) {
                let hot = p.level != 0 && p.rect.contains(pointer.0, pointer.1);
                let colour = if hot { MARK_HOT } else { colour::WHITE };
                f.draw(fb, statement::FONT, p.rect.x, p.rect.y, &p.text, colour);
            }
        }
        let single = self.items.len() == 1;
        let list_pointer = if self.verdict.is_some() { self.verdict_pointer } else { c.pointer };
        self.list.draw(fb, c, list_pointer, |fb, i, r, text| {
            let text = if single && text == TEXT { SINGLE } else { text };
            if let Some((name, _)) = self.items.get(i) {
                f.draw(fb, widgets::font(0), r.x + 8, r.y, name, text);
            }
        });
        widgets::draw_category_bar(fb, c, self.category, self.dark);
        if let Some(v) = self.verdict {
            Self::draw_result(fb, c, v);
        }
    }

    fn draw_result(fb: &mut Framebuffer, c: &Common, verdict: Verdict) {
        let f = &c.fonts;
        let (sprite, text) = match verdict {
            Verdict::Right => (
                CORRECT,
                format!(
                    "Correct! | | {}, your species | list has been updated.",
                    c.sim.view().name
                ),
            ),
            Verdict::Wrong => {
                (SORRY, "Sorry! | | Better go back and | look more carefully.".to_owned())
            }
        };
        c.sprite(fb, sprite, RESULT.x, RESULT.y);
        Text::new(RESULT, &text, 5, colour::WHITE).centred().multi().draw(fb, f);
        Text::new(NEXT, "Next species", 3, colour::WHITE).centred().multi().draw(fb, f);
        if verdict == Verdict::Wrong {
            Text::new(RESULT_RIGHT, "Try Again", 3, colour::WHITE).centred().multi().draw(fb, f);
        }
    }

    pub fn tip(&self, x: i32, y: i32, _c: &Common) -> Option<Tip> {
        if let Some(v) = self.verdict {
            if v == Verdict::Right && RESULT_RIGHT.contains(x, y) {
                let text = "Go to the field guide page for this species";
                return Some(widgets::tip(TIP_PAGE, RESULT_RIGHT, text));
            }
            if MODAL.contains(x, y) {
                return None;
            }
        }
        if let Some(answers) = self.answers()
            && let Some(i) = ANSWERS.iter().position(|r| r.contains(x, y))
        {
            let (r, a) = (*ANSWERS.get(i)?, answers.get(i)?);
            let key = TIP_PAGE + 1 + u32::try_from(i).unwrap_or(0);
            return Some(Tip { key, anchor: r, text: a.label.trim_end().to_owned(), above: true });
        }
        widgets::category_tip(x, y)
    }
}

#[cfg(test)]
pub mod tests {
    use park_formats::object_table::Category;

    use super::*;

    const TREE: &str = "IdentaTree\n@\n\tIt is a tree.\n\tNeedles or leaves?\n\t\t11001/Needles\n\t\t11002/Leaves\n\
        @0\n\tIt is a <needled/X/1> tree.\n\tCones?\n\t\t11003/Cones\n\t\t11004/None\n\
        @00\n\tIt is a <needled/X/1> tree with <cones/x/2>.\n\t!Spruce/049\n\
        @01\n\tIt is a <needled/X/1> tree, <no cones/x/2>.\n\t!Juniper/030\n\
        @1\n\tIt is a <leafy/X/1> tree.\n\t!Alder/0\n";

    pub fn species(t: u16, category: Category, population: u32) -> Species {
        Species {
            object_type: ObjectType(t),
            name: format!("Type {t}"),
            category,
            available: true,
            identified: false,
            population,
            live: population,
            max_health: 30,
            tallies: adapter::Tallies::default(),
            has_call: false,
        }
    }

    #[test]
    fn possible_species_below_a_node_by_tree_name() {
        let tree = Tree::parse_str(TREE).unwrap();
        let all = possible(&tree, "");
        let all: Vec<&str> = all.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(all, ["Alder", "Juniper", "Spruce"]);
        let needles: Vec<u16> = possible(&tree, "0").iter().map(|(_, t)| t.0).collect();
        assert_eq!(needles, [30, 49]);
        assert_eq!(possible(&tree, "01").len(), 1, "a species node lists itself");
    }

    #[test]
    fn walking_the_tree_and_back() {
        let tree = Tree::parse_str(TREE).unwrap();
        let mut path = String::new();
        path.push('0');
        path.push('1');
        let node = tree.node(&path).unwrap();
        assert!(matches!(&node.outcome, Outcome::Species { object_type: 30, .. }));
        let pieces = statement::layout(&crate::text::Fonts::new(), &node.statement, STATEMENT);
        let needled = pieces.iter().find(|p| p.text == "needled").unwrap();
        assert_eq!(statement::back_to(&path, needled.level).as_deref(), Some(""));
        let cones = pieces.iter().find(|p| p.text == "no cones").unwrap();
        assert_eq!(statement::back_to(&path, cones.level).as_deref(), Some("0"));
    }

    #[test]
    fn only_present_unidentified_available_species_qualify() {
        let mut list = vec![
            species(1, Category::Tree, 0),
            species(2, Category::Tree, 3),
            species(3, Category::Mammal, 2),
            species(4, Category::Tree, 5),
        ];
        list[3].identified = true;
        let cat = Catalogue::new(list.clone());
        let mut rng = Rng::new(1);
        for _ in 0..20 {
            assert_eq!(search(&cat, &mut rng, 0), Some(ObjectType(2)));
        }
        assert_eq!(search(&cat, &mut rng, 3), Some(ObjectType(3)));
        assert_eq!(search(&cat, &mut rng, 4), None, "no birds");
        list[1].available = false;
        let cat = Catalogue::new(list);
        assert_eq!(search(&cat, &mut rng, 0), None, "unavailable");
    }
}

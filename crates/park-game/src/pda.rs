//! The PDA (`pda.md`, R11; `interface.md`, PDA): the frame with its seven tabs over the park
//! view, and its pages. Every page is rebuilt from the game state whenever it is shown; only
//! Population Graphs follows the sim afterwards (once a game week). What lasts for the session
//! (the page shown last, Identa-Species' place, the graph scale, the PDA's own random
//! generator) is a [`Session`], kept in [`Common`] so it survives new and opened parks. Sim
//! reads and writes all go through [`adapter`].
//!
//! Coordinates are the original's, absolute on the 640 × 480 panel: the body at (32, 2), every
//! page in (69, 59)–(571, 458).

pub mod about;
pub mod adapter;
mod budget;
mod census;
mod checklist;
mod email;
mod field_guide;
mod graphs;
mod identa;
mod info;
pub mod list;
pub mod rng;
pub mod song;
mod song_page;
mod statement;
mod widgets;

use park_platform::Framebuffer;
use park_sim::ObjectType;

use crate::common::Common;
use crate::ui::Rect;
use crate::ui::tooltip::Tip;

pub use self::graphs::Years;
pub use self::identa::Memory as IdentaMemory;

/// Sound numbers (`pda.md` §12).
pub mod sound {
    pub const CATEGORY: u32 = 20010;
    pub const OPEN_CLOSE: u32 = 20022;
    pub const TAB: u32 = 20029;
    pub const RIGHT: u32 = 20031;
    pub const WRONG: u32 = 20032;
    pub const ANSWER: u32 = 20033;
    pub const PHRASE: u32 = 20034;
    pub const RESULT_BUTTON: u32 = 20035;
    pub const TRY_AGAIN: u32 = 20038;
    pub const GUIDE_ENTRY: u32 = 20040;
    pub const GUIDE_STEP: u32 = 20041;
    pub const MAIL_OPEN: u32 = 20042;
    pub const MAIL_YES: u32 = 20043;
    pub const MAIL_NO: u32 = 20044;
    pub const MAIL_BACK: u32 = 20045;
    pub const MAIL_DELETE: u32 = 20046;
    pub const SUB_PAGE: u32 = 20047;
    pub const BACK_TO_INFO: u32 = 20051;
    pub const GRAPH_PICKED: u32 = 20053;
    pub const GRAPH_YEARS: u32 = 20054;
    pub const ONE_PLAYER: u32 = 20057;
    pub const EASY: u32 = 20058;
    pub const PLAY: u32 = 20059;
    pub const HINT: u32 = 20060;
    pub const GAME_OVER: u32 = 20063;
    pub const PLAY_AGAIN: u32 = 20064;
    /// A click outside the "Are You Sure?" box.
    pub const OUTSIDE_BOX: u32 = 20065;
    /// A click outside the Identa-Species result box (an empty slot: silent).
    pub const OUTSIDE_RESULT: u32 = 20067;
    pub const REGION: u32 = 20073;
    pub const TWO_PLAYERS: u32 = 20075;
    pub const HARD: u32 = 20076;
    /// Species calls: 21000 + type.
    pub const CALL_BASE: u32 = 21_000;
    /// Email voices (`RIZZO.SPD` type 5): 16000 + entry.
    pub const VOICE_BASE: u32 = 16_000;
}

/// The pages, including Park Information's three sub-pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageId {
    #[default]
    Welcome,
    Identa,
    Checklist,
    FieldGuide,
    Email,
    Budget,
    Info,
    Location,
    Census,
    Graphs,
    Song,
}

impl PageId {
    /// The pages the seven tabs open, left to right.
    pub const TABS: [Self; 7] = [
        Self::Identa,
        Self::Checklist,
        Self::FieldGuide,
        Self::Email,
        Self::Budget,
        Self::Info,
        Self::Song,
    ];

    /// The highlighted tab: Park Information's for its sub-pages, none for the welcome page.
    pub fn tab(self) -> Option<usize> {
        match self {
            Self::Welcome => None,
            Self::Location | Self::Census | Self::Graphs => Some(5),
            other => Self::TABS.iter().position(|&p| p == other),
        }
    }
}

/// What lasts for the session (`pda.md` §2, §4, §9): not saved, not reset by a new or opened
/// park.
#[derive(Debug, Clone)]
pub struct Session {
    /// The page shown last: the PDA reopens on it.
    pub last: PageId,
    pub identa: IdentaMemory,
    /// The Population Graphs scale.
    pub years: Years,
    /// The PDA's own generator (Identa-Species scans, Name That Song): the sim's sequence
    /// isn't touched (`parallel-work.md`, wave 3 step 0).
    pub rng: rng::Rng,
}

impl Session {
    pub fn new(seed: u32) -> Self {
        Self {
            last: PageId::Welcome,
            identa: IdentaMemory::default(),
            years: Years::default(),
            rng: rng::Rng::new(seed),
        }
    }
}

/// What a page asks the frame to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    Page(PageId),
    /// The Field Guide page of a species (from the Identa-Species result).
    Species(ObjectType),
    /// Export the current PDA page as a PNG (`<name> - <page>.png`).
    Print(&'static str),
}

/// Outcome of a press delivered to the open PDA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdaAction {
    Stay,
    Close,
    Print(&'static str),
}

#[derive(Debug)]
enum Page {
    Welcome,
    Identa(Box<identa::Identa>),
    Checklist(Box<checklist::Checklist>),
    FieldGuide(Box<field_guide::FieldGuide>),
    Email(Box<email::Email>),
    Budget(Box<budget::Budget>),
    Info(Box<info::Info>),
    Location(Box<info::Location>),
    Census(Box<census::Census>),
    Graphs(Box<graphs::Graphs>),
    Song(Box<song_page::SongPage>),
}

/// The open PDA.
#[derive(Debug)]
pub struct Pda {
    id: PageId,
    page: Page,
    /// The week of the year (step mod 48) last seen; a change refreshes the graphs.
    week: u32,
}

impl Pda {
    pub const BODY: u32 = 300;
    pub const SIZE: (i32, i32) = (576, 475);
    pub const TAB_NAMES: [&'static str; 7] = [
        "Identa-Species",
        "Species Checklist",
        "Field Guide",
        "Email",
        "Budget",
        "Park Information",
        "Name That Song",
    ];
    /// Highlight sprite and x per tab, drawn at y = 33.
    const HIGHLIGHTS: [(u32, i32); 7] =
        [(337, 77), (339, 152), (338, 224), (340, 301), (343, 381), (341, 450), (342, 517)];

    /// Opens on the page shown last (the welcome page the first time in a session).
    pub fn open(c: &mut Common) -> Self {
        let id = c.pda.last;
        let week = week(c);
        Self { id, page: build(id, c), week }
    }

    /// The page shown.
    pub fn page(&self) -> PageId {
        self.id
    }

    /// Name That Song's game, when that page is shown (tests, traces).
    pub fn song(&self) -> Option<&song::Game> {
        match &self.page {
            Page::Song(p) => Some(p.game()),
            _ => None,
        }
    }

    /// Identa-Species' species being identified and its list's types, when that page is
    /// shown (tests, traces).
    pub fn identa(&self) -> Option<(Option<ObjectType>, Vec<ObjectType>)> {
        match &self.page {
            Page::Identa(p) => Some(p.state()),
            _ => None,
        }
    }

    /// The email message shown, if any (tests, traces).
    pub fn open_message(&self) -> Option<u32> {
        match &self.page {
            Page::Email(p) => p.open_id(),
            _ => None,
        }
    }

    /// The body's rectangle, centred in `screen`.
    pub fn body(screen: Rect) -> Rect {
        let (w, h) = Self::SIZE;
        Rect::new(screen.x + (screen.width - w) / 2, screen.y + (screen.height - h) / 2, w, h)
    }

    /// Tab `i`'s hit rectangle: 71 px wide at y 30–57, x = 69 + 71·i on the 640 × 480 panel.
    pub fn tab_rect(screen: Rect, i: usize) -> Rect {
        let b = Self::body(screen);
        Rect::new(b.x + 37 + 71 * i32::try_from(i).unwrap_or(0), b.y + 28, 71, 27)
    }

    pub fn tab_at(screen: Rect, x: i32, y: i32) -> Option<usize> {
        (0..7).find(|&i| Self::tab_rect(screen, i).contains(x, y))
    }

    /// The page area.
    pub fn page_rect(screen: Rect) -> Rect {
        let b = Self::body(screen);
        Rect::new(b.x + 37, b.y + 57, 502, 399)
    }

    /// Shows page `id`, built from scratch (the current one is left first).
    fn show(&mut self, id: PageId, c: &mut Common) {
        self.leave(c);
        self.id = id;
        self.page = build(id, c);
    }

    /// A press inside or outside the PDA body.
    pub fn press(&mut self, x: i32, y: i32, c: &mut Common) -> PdaAction {
        let (ox, oy) = widgets::panel_offset(c.screen());
        let (x, y) = (x - ox, y - oy);
        if !Self::body(widgets::PANEL).contains(x, y) {
            self.close(c);
            c.sounds.play(sound::OPEN_CLOSE);
            return PdaAction::Close;
        }
        if let Some(tab) = Self::tab_at(widgets::PANEL, x, y) {
            let page = PageId::TABS.get(tab).copied().unwrap_or_default();
            // The tab of the page shown does nothing; on a Park Information sub-page its tab
            // rebuilds Park Information.
            if page != self.id {
                c.sounds.play(sound::TAB);
                c.dismiss_tip = true;
                self.show(page, c);
            }
            return PdaAction::Stay;
        }
        let go = match &mut self.page {
            Page::Welcome | Page::Budget(_) => None,
            Page::Identa(p) => p.press(x, y, c),
            Page::Checklist(p) => p.press(x, y, c),
            Page::FieldGuide(p) => p.press(x, y, c),
            Page::Email(p) => p.press(x, y, c),
            Page::Info(_) => info::Info::press(x, y, c),
            Page::Location(p) => p.press(x, y, c),
            Page::Census(p) => p.press(x, y, c),
            Page::Graphs(p) => p.press(x, y, c),
            Page::Song(p) => p.press(x, y, c),
        };
        if let Some(Go::Print(name)) = go {
            return PdaAction::Print(name);
        }
        self.go(go, c);
        PdaAction::Stay
    }

    pub fn moved(&mut self, _x: i32, y: i32, c: &Common) {
        let (_, oy) = widgets::panel_offset(c.screen());
        let y = y - oy;
        match &mut self.page {
            Page::Identa(p) => p.moved(y),
            Page::Checklist(p) => p.moved(y),
            Page::Email(p) => p.moved(y),
            Page::Census(p) => p.moved(y),
            Page::Graphs(p) => p.moved(y),
            _ => {}
        }
    }

    /// Mouse wheel scrolling over the open PDA page (`rows > 0` scrolls down).
    pub fn wheel(&mut self, x: i32, y: i32, rows: i32, c: &Common) {
        let (ox, oy) = widgets::panel_offset(c.screen());
        let (x, y) = (x - ox, y - oy);
        if !Self::body(Rect::new(0, 0, 640, 480)).contains(x, y) {
            return;
        }
        match &mut self.page {
            Page::Identa(p) => p.wheel(rows),
            Page::Checklist(p) => p.wheel(x, y, rows),
            Page::Email(p) => p.wheel(rows),
            Page::Census(p) => p.wheel(x, y, rows),
            Page::Graphs(p) => p.wheel(rows),
            _ => {}
        }
    }

    pub fn release(&mut self, x: i32, y: i32, c: &mut Common) {
        let (ox, oy) = widgets::panel_offset(c.screen());
        let (x, y) = (x - ox, y - oy);
        let go = match &mut self.page {
            Page::Identa(p) => p.release(x, y, c),
            Page::Checklist(p) => {
                p.release();
                None
            }
            Page::Email(p) => {
                p.release(c);
                None
            }
            Page::Census(p) => {
                p.release();
                None
            }
            Page::Graphs(p) => {
                p.release(c);
                None
            }
            _ => None,
        };
        self.go(go, c);
    }

    pub fn cancel(&mut self) {
        match &mut self.page {
            Page::Identa(p) => p.cancel(),
            Page::Checklist(p) => p.cancel(),
            Page::Email(p) => p.cancel(),
            Page::Census(p) => p.cancel(),
            Page::Graphs(p) => p.cancel(),
            _ => {}
        }
    }

    fn go(&mut self, go: Option<Go>, c: &mut Common) {
        match go {
            Some(Go::Page(id)) => self.show(id, c),
            Some(Go::Species(t)) => {
                self.leave(c);
                self.id = PageId::FieldGuide;
                c.pda.last = PageId::FieldGuide;
                let page = field_guide::FieldGuide::with_species(c, t);
                self.page = Page::FieldGuide(Box::new(page));
            }
            Some(Go::Print(_)) | None => {}
        }
    }

    /// Every shell update: the weekly refresh and held list arrows.
    pub fn update(&mut self, c: &mut Common) {
        let now = c.now;
        let week = week(c);
        let changed = week != self.week;
        self.week = week;
        match &mut self.page {
            Page::Graphs(p) => {
                if changed {
                    p.week(c);
                }
                p.update(now);
            }
            Page::Identa(p) => p.update(now),
            Page::Checklist(p) => p.update(now),
            Page::Email(p) => p.update(now),
            Page::Census(p) => p.update(now),
            _ => {}
        }
    }

    /// Closing the PDA (a click outside it): the open page is left as by switching tabs.
    pub fn close(&mut self, c: &mut Common) {
        self.leave(c);
    }

    /// Leaving the current page: an open email message is marked read (`pda.md` §7).
    fn leave(&mut self, c: &mut Common) {
        if let Page::Email(p) = &mut self.page {
            p.leave(c);
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &mut Common) {
        widgets::draw_centred_panel(fb, c, |fb, c| self.draw_panel(fb, c));
    }

    /// Draws the PDA body and current page in 640 × 480 panel coordinates.
    pub fn draw_panel(&self, fb: &mut Framebuffer, c: &Common) {
        let b = Self::body(widgets::PANEL);
        c.sprite(fb, Self::BODY, b.x, b.y);
        if let Some(&(sprite, x)) = self.id.tab().and_then(|t| Self::HIGHLIGHTS.get(t)) {
            c.sprite(fb, sprite, b.x + x - 32, b.y + 31);
        }
        match &self.page {
            Page::Welcome => widgets::draw_welcome(fb, c),
            Page::Identa(p) => p.draw(fb, c),
            Page::Checklist(p) => p.draw(fb, c),
            Page::FieldGuide(p) => p.draw(fb, c),
            Page::Email(p) => p.draw(fb, c),
            Page::Budget(p) => p.draw(fb, c),
            Page::Info(p) => p.draw(fb, c),
            Page::Location(p) => p.draw(fb, c),
            Page::Census(p) => p.draw(fb, c),
            Page::Graphs(p) => p.draw(fb, c),
            Page::Song(p) => p.draw(fb, c),
        }
    }

    /// The caption under the pointer: a tab, or a page control.
    pub fn tip(&self, x: i32, y: i32, c: &Common) -> Option<Tip> {
        let (ox, oy) = widgets::panel_offset(c.screen());
        let (px, py) = (x - ox, y - oy);
        let mut tip = if let Some(tab) = Self::tab_at(widgets::PANEL, px, py) {
            let name = Self::TAB_NAMES.get(tab)?;
            let key = widgets::TIP_TAB + u32::try_from(tab).unwrap_or(0);
            widgets::tip(key, Self::tab_rect(widgets::PANEL, tab), name)
        } else {
            match &self.page {
                Page::Identa(p) => p.tip(px, py, c)?,
                Page::Checklist(_) => checklist::Checklist::tip(px, py)?,
                Page::FieldGuide(p) => p.tip(px, py)?,
                Page::Location(p) => p.tip(px, py)?,
                Page::Census(_) => census::Census::tip(px, py)?,
                Page::Graphs(_) => graphs::Graphs::tip(px, py)?,
                Page::Song(p) => p.tip(px, py)?,
                Page::Welcome | Page::Email(_) | Page::Budget(_) | Page::Info(_) => return None,
            }
        };
        tip.anchor.x += ox;
        tip.anchor.y += oy;
        Some(tip)
    }
}

/// Builds page `id` and remembers it as the page shown last.
fn build(id: PageId, c: &mut Common) -> Page {
    c.pda.last = id;
    match id {
        PageId::Welcome => Page::Welcome,
        PageId::Identa => Page::Identa(Box::new(identa::Identa::new(c))),
        PageId::Checklist => Page::Checklist(Box::new(checklist::Checklist::new(c))),
        PageId::FieldGuide => Page::FieldGuide(Box::new(field_guide::FieldGuide::new(c))),
        PageId::Email => Page::Email(Box::new(email::Email::new(c))),
        PageId::Budget => Page::Budget(Box::new(budget::Budget::new(c))),
        PageId::Info => Page::Info(Box::new(info::Info::new(c))),
        PageId::Location => Page::Location(Box::new(info::Location::new(c))),
        PageId::Census => Page::Census(Box::new(census::Census::new(c))),
        PageId::Graphs => Page::Graphs(Box::new(graphs::Graphs::new(c))),
        PageId::Song => Page::Song(Box::new(song_page::SongPage::new(c))),
    }
}

/// The week of the year, 0–47.
fn week(c: &Common) -> u32 {
    c.sim.view().calendar.step % park_sim::STEPS_PER_YEAR
}

#[cfg(test)]
mod tests;

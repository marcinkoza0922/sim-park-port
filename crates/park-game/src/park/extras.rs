//! Small park-view helpers: cheat-word typing, the new-mail flag, the PDA frame.

use park_platform::Framebuffer;

use crate::common::Common;
use crate::text::FontId;
use crate::ui::{Label, Rect, colour};

/// The cheat words (`interface.md`, Keyboard).
pub const CHEATS: [&str; 9] = [
    "WARBUCKS",
    "CATSNDOGS",
    "PAVEME",
    "SDI",
    "HIALIENS",
    "MERRYMERRY",
    "BEAUREGARD",
    "RIZME",
    "EMAIL",
];

/// The last ten characters typed in the park view, upper-cased.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheatBuffer {
    typed: String,
}

impl CheatBuffer {
    pub const LEN: usize = 10;

    /// Adds a typed character; returns the cheat word it completes, if any.
    pub fn push(&mut self, c: char) -> Option<&'static str> {
        self.typed.extend(c.to_uppercase());
        let excess = self.typed.chars().count().saturating_sub(Self::LEN);
        if excess > 0 {
            self.typed = self.typed.chars().skip(excess).collect();
        }
        CHEATS.iter().copied().find(|w| self.typed.ends_with(w))
    }
}

/// The new-mail flag: checks the mail count every 5 s; when it grew, plays 20084 and flashes
/// (visible and hidden alternately every 500 ms, 16 changes, then gone).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailFlag {
    count: usize,
    next_check: u64,
    changes_left: u32,
    next_change: u64,
    visible: bool,
}

impl MailFlag {
    pub const CHECK_MS: u64 = 5_000;
    pub const CHANGE_MS: u64 = 500;
    pub const CHANGES: u32 = 16;
    pub const SPRITE: u32 = 312;

    pub fn new(now: u64, count: usize) -> Self {
        Self { count, next_check: now + Self::CHECK_MS, ..Self::default() }
    }

    /// Advances to `now` with the current mail count; true when the flag starts flashing
    /// (the caller plays the sound).
    pub fn update(&mut self, now: u64, count: usize) -> bool {
        let mut started = false;
        if now >= self.next_check {
            self.next_check = now + Self::CHECK_MS;
            if count > self.count {
                self.changes_left = Self::CHANGES;
                self.visible = false;
                self.next_change = now;
                started = true;
            }
            self.count = count;
        }
        while self.changes_left > 0 && now >= self.next_change {
            self.visible = !self.visible;
            self.changes_left -= 1;
            self.next_change += Self::CHANGE_MS;
        }
        if self.changes_left == 0 && now >= self.next_change {
            self.visible = false;
        }
        started
    }

    pub fn visible(&self) -> bool {
        self.visible
    }
}

/// The PDA: its body, tab highlight and page background. The pages' contents are task 3F;
/// this wave shows the welcome page and the backgrounds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pda {
    /// `None` until a tab is chosen: the welcome page.
    pub tab: Option<usize>,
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
    /// Page backgrounds per tab (the field guide's and the email page's aren't known).
    const PAGES: [Option<u32>; 7] =
        [Some(302), Some(303), None, None, Some(305), Some(306), Some(321)];
    const WELCOME: u32 = 314;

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
    pub fn page(screen: Rect) -> Rect {
        let b = Self::body(screen);
        Rect::new(b.x + 37, b.y + 57, 502, 399)
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        let screen = c.screen();
        let b = Self::body(screen);
        let page = Self::page(screen);
        c.sprite(fb, Self::BODY, b.x, b.y);
        match self.tab {
            None => {
                c.sprite(fb, Self::WELCOME, page.x, page.y);
                let text = format!(" Welcome, {}.| | Select a menu function.", c.sim.view().name);
                let area = Rect::new(page.x, page.y, 502, 351);
                Label::centred(area, &text, FontId::F, colour::WHITE).plain().draw(fb, &c.fonts);
            }
            Some(i) => {
                if let Some(&Some(bg)) = Self::PAGES.get(i) {
                    c.sprite(fb, bg, page.x, page.y);
                }
                if let Some(&(sprite, x)) = Self::HIGHLIGHTS.get(i) {
                    c.sprite(fb, sprite, b.x + x - 32, b.y + 31);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::ltrb;

    #[test]
    fn cheat_words_complete_on_the_last_letter() {
        let mut b = CheatBuffer::default();
        let hits: Vec<_> = "xxwarbucks".chars().filter_map(|c| b.push(c)).collect();
        assert_eq!(hits, ["WARBUCKS"]);
        let hits: Vec<_> = "merrymerry".chars().filter_map(|c| b.push(c)).collect();
        assert_eq!(hits, ["MERRYMERRY"]);
        let hits: Vec<_> = "Sdi".chars().filter_map(|c| b.push(c)).collect();
        assert_eq!(hits, ["SDI"]);
        let mut b = CheatBuffer::default();
        assert!("WARBUCKX".chars().all(|c| b.push(c).is_none()));
    }

    #[test]
    fn mail_flag_flashes_16_times() {
        let mut f = MailFlag::new(0, 0);
        assert!(!f.update(4_999, 1));
        assert!(f.update(5_000, 1), "the count grew at the 5 s check");
        assert!(f.visible());
        f.update(5_499, 1);
        assert!(f.visible());
        f.update(5_500, 1);
        assert!(!f.visible());
        // 16 changes from 5 s: on at 5.0, 6.0 … 12.0 s, off for good at 12.5 s.
        let mut shown = 0;
        for t in (6_000..14_000).step_by(500) {
            f.update(t, 1);
            shown += u32::from(f.visible());
        }
        assert_eq!(shown, 7, "seven more after the first");
        f.update(20_000, 1);
        assert!(!f.visible());
        assert!(!f.update(30_000, 1), "no new mail");
    }

    #[test]
    fn pda_frame_and_tabs() {
        let screen = Rect::new(0, 0, 640, 480);
        assert_eq!(Pda::body(screen), ltrb(32, 2, 608, 477));
        assert_eq!(Pda::tab_rect(screen, 0), ltrb(69, 30, 140, 57));
        assert_eq!(Pda::tab_rect(screen, 6).x, 69 + 6 * 71);
        assert_eq!(Pda::tab_at(screen, 98, 44), Some(0));
        assert_eq!(Pda::tab_at(screen, 540, 44), Some(6));
        assert_eq!(Pda::page(screen), ltrb(69, 59, 571, 458));
    }
}

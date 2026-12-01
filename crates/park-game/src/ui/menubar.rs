//! The in-game menu bar (`interface.md`, Menu bar). The original shows its Windows menu bar
//! while the pointer is in the top 10 pixels of an in-game screen; the port draws its own bar
//! there with the same menus. Items the port can't do yet are shown greyed.

use park_platform::Framebuffer;

use super::{Rect, colour, fill, frame, hline};
use crate::text::{FontId, Fonts};

/// The open title's background (nearest palette entry to the reference's blue).
const MENU_HIGHLIGHT: u8 = 41;
/// Drop-down border and separators (nearest to the reference's grey).
const MENU_LINE: u8 = 71;

/// The invisible hover strip at the top of in-game screens.
pub const STRIP_HEIGHT: i32 = 10;
/// The drawn bar's height (a Windows menu bar, as seen in the reference: y 0–18).
pub const BAR_HEIGHT: i32 = 19;
const ITEM_H: i32 = 18;
const TITLE_PAD: i32 = 8;
const ITEM_PAD: i32 = 20;

/// What a menu item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCmd {
    Minimize,
    New,
    Open,
    Save,
    PrintCertificate,
    PageSetup,
    Print,
    Exit,
    Fire,
    Kudzu,
    GarbageDump,
    AlienInvasion,
    NoDisasters,
    Pause,
    SoundOff,
    MusicOff,
    RizzoOff,
    About,
}

struct Item {
    label: &'static str,
    cmd: Option<MenuCmd>,
}

const fn item(label: &'static str, cmd: MenuCmd) -> Item {
    Item { label, cmd: Some(cmd) }
}

const SEP: Item = Item { label: "", cmd: None };

const MENUS: [(&str, &[Item]); 4] = [
    (
        "Park",
        &[
            item("Minimize", MenuCmd::Minimize),
            SEP,
            item("New", MenuCmd::New),
            item("Open...", MenuCmd::Open),
            item("Save...", MenuCmd::Save),
            SEP,
            item("Print Certificate", MenuCmd::PrintCertificate),
            item("Page Setup...", MenuCmd::PageSetup),
            item("Print...", MenuCmd::Print),
            SEP,
            item("Exit", MenuCmd::Exit),
        ],
    ),
    (
        "Disasters",
        &[
            item("Fire", MenuCmd::Fire),
            item("Kudzu", MenuCmd::Kudzu),
            item("Garbage Dump", MenuCmd::GarbageDump),
            item("Alien Invasion", MenuCmd::AlienInvasion),
            SEP,
            item("No Disasters", MenuCmd::NoDisasters),
        ],
    ),
    (
        "Options",
        &[
            item("Pause Simulation", MenuCmd::Pause),
            SEP,
            item("Sound Off", MenuCmd::SoundOff),
            item("Background Sounds Off", MenuCmd::MusicOff),
            SEP,
            item("Rizzo Off", MenuCmd::RizzoOff),
        ],
    ),
    ("About", &[item("About SimPark...", MenuCmd::About)]),
];

/// Which items are available, checked and visible; the owner of the bar decides.
pub trait MenuModel {
    fn enabled(&self, cmd: MenuCmd) -> bool;
    fn checked(&self, cmd: MenuCmd) -> bool;
    fn visible(&self, _cmd: MenuCmd) -> bool {
        true
    }
}

/// The outcome of a press while the bar might be involved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuPress {
    /// Not on the bar or a menu: the screen below handles it.
    NotMine,
    /// The bar used the press (opened or closed a menu, or hit a disabled item).
    Consumed,
    Command(MenuCmd),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuBar {
    shown: bool,
    open: Option<usize>,
}

impl MenuBar {
    /// Whether the bar is drawn (and takes presses on it).
    pub fn shown(&self) -> bool {
        self.shown || self.open.is_some()
    }

    pub fn close(&mut self) {
        self.shown = false;
        self.open = None;
    }

    /// The pointer moved: the bar appears when it enters the top strip and goes once it
    /// leaves the bar (unless a menu is open).
    pub fn pointer(&mut self, _x: i32, y: i32) {
        if y < STRIP_HEIGHT {
            self.shown = true;
        } else if y >= BAR_HEIGHT && self.open.is_none() {
            self.shown = false;
        }
    }

    fn titles(fonts: &Fonts) -> Vec<Rect> {
        let mut x = 0;
        MENUS
            .iter()
            .map(|(title, _)| {
                let w = fonts.width(FontId::Menu, title) + 2 * TITLE_PAD;
                let r = Rect::new(x, 0, w, BAR_HEIGHT);
                x += w;
                r
            })
            .collect()
    }

    fn visible_items(i: usize, model: &dyn MenuModel) -> Vec<&'static Item> {
        MENUS
            .get(i)
            .map_or(&[][..], |m| m.1)
            .iter()
            .filter(|it| it.cmd.is_none_or(|c| model.visible(c)))
            .collect()
    }

    fn drop_rect(i: usize, title: Rect, fonts: &Fonts, model: &dyn MenuModel) -> Rect {
        let items = Self::visible_items(i, model);
        let w = items.iter().map(|it| fonts.width(FontId::Menu, it.label)).max().unwrap_or(0);
        let h: i32 = items.iter().map(|it| if it.cmd.is_some() { ITEM_H } else { 8 }).sum();
        Rect::new(title.x, BAR_HEIGHT, w + 2 * ITEM_PAD + 10, h + 4)
    }

    /// The item rectangles of open menu `i`.
    fn item_rects(i: usize, drop: Rect, model: &dyn MenuModel) -> Vec<(Rect, Option<MenuCmd>)> {
        let items = Self::visible_items(i, model);
        let mut y = drop.y + 2;
        items
            .iter()
            .map(|it| {
                let h = if it.cmd.is_some() { ITEM_H } else { 8 };
                let r = Rect::new(drop.x + 2, y, drop.width - 4, h);
                y += h;
                (r, it.cmd)
            })
            .collect()
    }

    pub fn press(&mut self, x: i32, y: i32, fonts: &Fonts, model: &dyn MenuModel) -> MenuPress {
        let titles = Self::titles(fonts);
        if let Some(i) = self.open {
            let title = titles.get(i).copied().unwrap_or(Rect::new(0, 0, 0, 0));
            let drop = Self::drop_rect(i, title, fonts, model);
            if drop.contains(x, y) {
                let hit =
                    Self::item_rects(i, drop, model).into_iter().find(|(r, _)| r.contains(x, y));
                return match hit.and_then(|(_, c)| c) {
                    Some(cmd) if model.enabled(cmd) => {
                        self.close();
                        MenuPress::Command(cmd)
                    }
                    _ => MenuPress::Consumed,
                };
            }
        }
        if self.shown() && y < BAR_HEIGHT {
            let hit = titles.iter().position(|r| r.contains(x, y));
            self.open = if hit == self.open { None } else { hit };
            return MenuPress::Consumed;
        }
        if self.open.is_some() {
            // A click elsewhere closes the menu and is otherwise ignored, as in Windows.
            self.close();
            return MenuPress::Consumed;
        }
        MenuPress::NotMine
    }

    pub fn draw(&self, fb: &mut Framebuffer, fonts: &Fonts, model: &dyn MenuModel) {
        if !self.shown() {
            return;
        }
        let width = i32::try_from(fb.width()).unwrap_or(0);
        fill(fb, Rect::new(0, 0, width, BAR_HEIGHT), colour::WHITE);
        let titles = Self::titles(fonts);
        for (i, ((title, _), r)) in MENUS.iter().zip(&titles).enumerate() {
            if self.open == Some(i) {
                fill(fb, *r, MENU_HIGHLIGHT);
            }
            let c = if self.open == Some(i) { colour::WHITE } else { colour::BLACK };
            fonts.draw(fb, FontId::Menu, r.x + TITLE_PAD, 2, title, c);
        }
        let Some(i) = self.open else { return };
        let Some(&title) = titles.get(i) else { return };
        let drop = Self::drop_rect(i, title, fonts, model);
        fill(fb, drop, colour::WHITE);
        frame(fb, drop, MENU_LINE);
        let items = Self::visible_items(i, model);
        for ((r, cmd), it) in Self::item_rects(i, drop, model).into_iter().zip(items) {
            let Some(cmd) = cmd else {
                hline(fb, r.x + 2, r.right() - 3, r.y + 3, MENU_LINE);
                continue;
            };
            let c = if model.enabled(cmd) { colour::BLACK } else { colour::SHADOW };
            if model.checked(cmd) {
                fonts.draw(fb, FontId::Menu, r.x + 5, r.y + 1, "x", c);
            }
            fonts.draw(fb, FontId::Menu, r.x + ITEM_PAD, r.y + 1, it.label, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct All;
    impl MenuModel for All {
        fn enabled(&self, cmd: MenuCmd) -> bool {
            cmd != MenuCmd::Fire
        }
        fn checked(&self, _: MenuCmd) -> bool {
            false
        }
    }

    #[test]
    fn appears_in_the_strip_and_runs_items() {
        let fonts = Fonts::new();
        let mut bar = MenuBar::default();
        bar.pointer(300, 200);
        assert!(!bar.shown());
        assert_eq!(bar.press(20, 5, &fonts, &All), MenuPress::NotMine);
        bar.pointer(20, 9);
        assert!(bar.shown());
        bar.pointer(20, 15);
        assert!(bar.shown(), "stays while over the bar");
        // Open "Options" and pick "Pause Simulation".
        let titles = MenuBar::titles(&fonts);
        let opts = titles[2];
        assert_eq!(bar.press(opts.x + 5, 5, &fonts, &All), MenuPress::Consumed);
        bar.pointer(opts.x + 5, 30);
        assert!(bar.shown(), "stays while a menu is open");
        assert_eq!(
            bar.press(opts.x + 30, BAR_HEIGHT + 8, &fonts, &All),
            MenuPress::Command(MenuCmd::Pause)
        );
        assert!(!bar.shown());
        // A disabled item is consumed without a command.
        bar.pointer(5, 2);
        let dis = titles[1];
        bar.press(dis.x + 5, 5, &fonts, &All);
        assert_eq!(bar.press(dis.x + 30, BAR_HEIGHT + 8, &fonts, &All), MenuPress::Consumed);
        // A press elsewhere closes the open menu.
        assert_eq!(bar.press(300, 300, &fonts, &All), MenuPress::Consumed);
        bar.pointer(300, 300);
        assert!(!bar.shown());
    }
}

//! The screens as a state machine: each screen handles input and time and may name the next
//! one; the shell builds it.

use park_platform::{Framebuffer, Palette, egui};

use crate::common::Common;
use crate::input::Input;
use crate::launch::location::LocationScreen;
use crate::launch::map_choice::MapChoice;
use crate::launch::menu::MainMenu;
use crate::launch::name::NameScreen;
use crate::launch::startup::Startup;
use crate::park::ParkScreen;
use crate::save;
use crate::ui::tooltip::Tip;

/// Where to go next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    MainMenu,
    Name,
    Location,
    MapChoice,
    /// Into the park view with the sim's current park.
    Park,
    /// Open a saved park (Play a Saved Park, Park > Open).
    LoadPark,
    Quit,
}

#[derive(Debug)]
pub enum Screen {
    Startup(Box<Startup>),
    MainMenu(MainMenu),
    Name(NameScreen),
    Location(LocationScreen),
    MapChoice(MapChoice),
    Park(Box<ParkScreen>),
}

impl Screen {
    /// A short name for traces and tests.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Startup(s) => s.step_name(),
            Self::MainMenu(_) => "main-menu",
            Self::Name(_) => "name",
            Self::Location(_) => "location",
            Self::MapChoice(_) => "map-choice",
            Self::Park(_) => "park",
        }
    }

    /// Builds the screen for `next`; `None` for `Quit`.
    pub fn enter(next: Next, c: &mut Common) -> Option<Self> {
        Some(match next {
            Next::MainMenu => Self::MainMenu(MainMenu::new(c)),
            Next::Name => Self::Name(NameScreen::new(c)),
            Next::Location => Self::Location(LocationScreen::new()),
            Next::MapChoice => Self::MapChoice(MapChoice::new(c)),
            Next::Park => Self::Park(Box::new(ParkScreen::new(c))),
            Next::LoadPark => {
                let path = c.options.load.take().or_else(|| save::latest(&c.save_dir()));
                let result = match &path {
                    Some(p) => save::open(c, p),
                    None => Err("There are no saved parks to open.".to_owned()),
                };
                match result {
                    Ok(()) => Self::Park(Box::new(ParkScreen::new(c))),
                    Err(message) => {
                        let mut menu = MainMenu::new(c);
                        menu.message(message);
                        Self::MainMenu(menu)
                    }
                }
            }
            Next::Quit => return None,
        })
    }

    pub fn input(&mut self, input: Input, c: &mut Common) -> Option<Next> {
        match self {
            Self::Startup(s) => s.input(input, c),
            Self::MainMenu(s) => s.input(input, c),
            Self::Name(s) => s.input(input, c),
            Self::Location(s) => s.input(input, c),
            Self::MapChoice(s) => s.input(input, c),
            Self::Park(s) => s.input(input, c),
        }
    }

    pub fn update(&mut self, c: &mut Common) -> Option<Next> {
        match self {
            Self::Startup(s) => s.update(c),
            Self::Park(s) => s.update(c),
            _ => None,
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, palette: &mut Palette, c: &mut Common) {
        *palette.colors_mut() = c.palette;
        match self {
            Self::Startup(s) => s.draw(fb, palette, c),
            Self::MainMenu(s) => s.draw(fb, c),
            Self::Name(s) => s.draw(fb, c),
            Self::Location(s) => s.draw(fb, c),
            Self::MapChoice(s) => s.draw(fb, c),
            Self::Park(s) => s.draw(fb, c),
        }
    }

    /// The caption under the pointer.
    pub fn tip(&self, x: i32, y: i32, c: &Common) -> Option<Tip> {
        match self {
            Self::Name(s) => s.tip(x, y),
            Self::Location(s) => s.tip(x, y),
            Self::MapChoice(s) => s.tip(x, y),
            Self::Park(s) => s.tip(x, y, c),
            Self::Startup(_) | Self::MainMenu(_) => None,
        }
    }

    /// Whether this screen currently has a blocking native-DPI touch overlay open.
    pub fn has_blocking_touch_overlay(&self, c: &Common) -> bool {
        match self {
            Self::MainMenu(s) => s.has_blocking_touch_overlay(c),
            Self::Name(s) => s.has_blocking_touch_overlay(),
            Self::Park(s) => s.has_blocking_touch_overlay(c),
            Self::Startup(_) | Self::Location(_) | Self::MapChoice(_) => false,
        }
    }

    /// Draws the active screen's native-DPI touch overlays.
    pub fn overlay(&mut self, ui: &egui::Context, c: &mut Common) -> Option<Next> {
        match self {
            Self::MainMenu(s) => s.overlay(ui, c),
            Self::Name(s) => {
                s.overlay(ui, c);
                None
            }
            Self::Park(s) => s.overlay(ui, c),
            Self::Startup(_) | Self::Location(_) | Self::MapChoice(_) => None,
        }
    }

    /// Dismisses an open native-DPI touch overlay on Android Back; returns `true` if handled.
    pub fn dismiss_touch_overlay(&mut self, c: &Common) -> bool {
        match self {
            Self::MainMenu(s) => s.dismiss_touch_overlay(c),
            Self::Name(s) => s.dismiss_touch_overlay(),
            Self::Park(s) => s.dismiss_touch_overlay(c),
            Self::Startup(_) | Self::Location(_) | Self::MapChoice(_) => false,
        }
    }
}

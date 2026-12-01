//! The park map choice screen (`interface.md`, Park map choice screen; `park-rendering.md`
//! §12, setup preview): a generated map, "New map" to roll another, then Start Game.

use park_platform::Framebuffer;
use park_render::{OVERVIEW_BG_SETUP, OVERVIEW_SIZE};
use park_sim::{Command, Layers};

use super::{MAP_BACK, NEXT, back_next_tip};
use crate::common::Common;
use crate::input::{ESCAPE, Input};
use crate::screen::Next;
use crate::sound::id;
use crate::text::FontId;
use crate::ui::tooltip::Tip;
use crate::ui::{HAlign, Label, Rect, VAlign, colour, ltrb};

const BACKGROUND: u32 = 98;
const BACK_ARROW: u32 = 99;

pub const TITLE: Rect = ltrb(85, 74, 565, 100);
/// The 256 × 256 preview's top-left.
pub const PREVIEW: (i32, i32) = (120, 110);
pub const NEW_MAP: Rect = ltrb(415, 230, 560, 270);

#[derive(Debug)]
pub struct MapChoice {
    preview: Vec<u8>,
}

impl MapChoice {
    /// Entering the screen generates a new terrain.
    pub fn new(c: &mut Common) -> Self {
        c.apply(Command::NewMap);
        Self { preview: preview(c) }
    }

    pub fn input(&mut self, input: Input, c: &mut Common) -> Option<Next> {
        if matches!(input, Input::Char(ESCAPE)) {
            c.sounds.play(id::BACK);
            return Some(Next::Location);
        }
        let Input::Press(x, y) = input else { return None };
        if NEXT.contains(x, y) {
            c.sounds.play(id::NEXT);
            let s = &c.setup;
            let cmd = Command::NewPark {
                name: s.name.clone(),
                difficulty: s.difficulty,
                climate: s.climate,
            };
            c.apply(cmd);
            return Some(Next::Park);
        }
        if MAP_BACK.contains(x, y) {
            c.sounds.play(id::BACK);
            return Some(Next::Location);
        }
        if NEW_MAP.contains(x, y) {
            c.sounds.play(id::NEW_MAP);
            c.apply(Command::NewMap);
            self.preview = preview(c);
        }
        None
    }

    pub fn tip(&self, x: i32, y: i32) -> Option<Tip> {
        back_next_tip(x, y, MAP_BACK, "Start Game")
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        fb.fill(0);
        c.sprite(fb, BACKGROUND, 0, 0);
        let f = &c.fonts;
        Label::centred(TITLE, "Choose a Park Map", FontId::F, colour::LAUNCH_TEXT)
            .align(HAlign::Centre, VAlign::Top)
            .draw(fb, f);
        let side = i32::try_from(OVERVIEW_SIZE).unwrap_or(256);
        for (row, line) in self.preview.chunks(OVERVIEW_SIZE).enumerate() {
            let y = PREVIEW.1 + i32::try_from(row).unwrap_or(side);
            for (col, &p) in line.iter().enumerate() {
                fb.set(PREVIEW.0 + i32::try_from(col).unwrap_or(side), y, p);
            }
        }
        let hot = NEW_MAP.contains(c.pointer.0, c.pointer.1);
        let col = if hot { colour::LAUNCH_HOT } else { colour::LAUNCH_TEXT };
        // Right- and top-aligned (`interface.md`, Text labels).
        Label::centred(NEW_MAP, "New map", FontId::C, col)
            .align(HAlign::Right, VAlign::Top)
            .draw(fb, f);
        c.sprite(fb, BACK_ARROW, MAP_BACK.x, MAP_BACK.y);
    }
}

fn preview(c: &Common) -> Vec<u8> {
    c.renderer.overview(c.sim.view(), Layers::ALL, OVERVIEW_BG_SETUP)
}

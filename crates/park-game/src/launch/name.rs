//! The name and difficulty screen (`interface.md`, Name and difficulty screen).

use park_platform::{Framebuffer, egui};
use park_sim::Difficulty;

use super::{BACK, NEXT, back_next_tip};
use crate::common::Common;
use crate::input::{BACKSPACE, ESCAPE, Input};
use crate::screen::Next;
use crate::sound::id;
use crate::text::FontId;
use crate::touch_ui::TouchNameInput;
use crate::ui::tooltip::Tip;
use crate::ui::{Label, Rect, colour, fill, ltrb};

const BACKGROUND: u32 = 94;
/// The name is cut at this many characters.
pub const NAME_LIMIT: usize = 16;

pub const QUESTION_NAME: Rect = ltrb(85, 85, 555, 120);
pub const NAME_FIELD: Rect = ltrb(129, 126, 510, 153);
pub const QUESTION_DIFFICULTY: Rect = ltrb(85, 175, 555, 205);
pub const DIFFICULTIES: [(Rect, &str, Difficulty); 3] = [
    (ltrb(160, 240, 270, 290), "Easy", Difficulty::Easy),
    (ltrb(270, 240, 380, 290), "Medium", Difficulty::Medium),
    (ltrb(380, 240, 476, 290), "Hard", Difficulty::Hard),
];

/// Character 255 (ÿ in Windows-1252), which the original treats as Backspace (R12).
pub const Y_DIAERESIS: char = '\u{ff}';

/// Applies one typed character to the name: Backspace (and ÿ) deletes, printable characters
/// are appended while the name is shorter than the limit, anything else is ignored. The
/// caller plays 20072 first for every character, whatever it does.
pub fn type_char(name: &mut String, c: char) {
    if c == BACKSPACE || c == Y_DIAERESIS {
        name.pop();
    } else if (c == ' ' || c.is_ascii_graphic() || (!c.is_ascii() && !c.is_control()))
        && name.chars().count() < NAME_LIMIT
    {
        name.push(c);
    }
}

#[derive(Debug, Default)]
pub struct NameScreen {
    touch_editor: TouchNameInput,
}

impl NameScreen {
    pub fn new(c: &mut Common) -> Self {
        c.sounds.set_system(true);
        // The music plays only in the park view (`interface.md` question 26).
        c.sounds.want_music(false);
        Self { touch_editor: TouchNameInput::default() }
    }

    pub fn has_blocking_touch_overlay(&self) -> bool {
        self.touch_editor.is_open()
    }

    pub fn dismiss_touch_overlay(&mut self) -> bool {
        if self.touch_editor.is_open() {
            self.touch_editor.close();
            true
        } else {
            false
        }
    }

    pub fn overlay(&mut self, ui: &egui::Context, c: &mut Common) {
        self.touch_editor.draw(ui, c.safe_insets, &mut c.setup.name);
    }

    pub fn input(&mut self, input: Input, c: &mut Common) -> Option<Next> {
        match input {
            Input::Char(ESCAPE) => {
                if self.touch_editor.is_open() {
                    self.touch_editor.close();
                    None
                } else {
                    c.sounds.play(id::BACK);
                    Some(Next::MainMenu)
                }
            }
            Input::Char(ch) => {
                c.sounds.play(id::NAME_KEY);
                type_char(&mut c.setup.name, ch);
                None
            }
            Input::Press(x, y) => {
                if c.touch_mode && NAME_FIELD.contains(x, y) {
                    self.touch_editor.open();
                    None
                } else if let Some(&(_, _, d)) =
                    DIFFICULTIES.iter().find(|(r, _, _)| r.contains(x, y))
                {
                    c.sounds.play(id::MENU_CHOICE);
                    c.setup.difficulty = d;
                    None
                } else if NEXT.contains(x, y) {
                    c.sounds.play(id::NEXT);
                    Some(Next::Location)
                } else if BACK.contains(x, y) {
                    c.sounds.play(id::BACK);
                    Some(Next::MainMenu)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn tip(&self, x: i32, y: i32) -> Option<Tip> {
        back_next_tip(x, y, BACK, "Next")
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        fb.fill(0);
        c.sprite(fb, BACKGROUND, 0, 0);
        let f = &c.fonts;
        Label::centred(QUESTION_NAME, "What is your name?", FontId::F, colour::LAUNCH_TEXT)
            .draw(fb, f);
        fill(fb, NAME_FIELD, colour::NAME_FIELD);
        let shown = format!("{}_", c.setup.name);
        Label::centred(NAME_FIELD, &shown, FontId::C, colour::BLACK).plain().draw(fb, f);
        let q = "How hard do you want your game to be?";
        Label::centred(QUESTION_DIFFICULTY, q, FontId::F, colour::LAUNCH_TEXT).draw(fb, f);
        for &(rect, text, d) in &DIFFICULTIES {
            let col =
                if d == c.setup.difficulty { colour::LAUNCH_HOT } else { colour::LAUNCH_TEXT };
            Label::centred(rect, text, FontId::E, col).draw(fb, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_rules() {
        let mut name = "Ranger ".to_owned();
        for c in "Tess".chars() {
            type_char(&mut name, c);
        }
        assert_eq!(name, "Ranger Tess");
        for c in "abcdefghij".chars() {
            type_char(&mut name, c);
        }
        assert_eq!(name.len(), NAME_LIMIT);
        type_char(&mut name, '\r');
        assert_eq!(name.len(), NAME_LIMIT, "Enter does nothing");
        for _ in 0..20 {
            type_char(&mut name, BACKSPACE);
        }
        assert_eq!(name, "", "the name may become empty");
        type_char(&mut name, '!');
        assert_eq!(name, "!");
        type_char(&mut name, Y_DIAERESIS);
        assert_eq!(name, "", "ÿ is Backspace");
    }

    #[test]
    fn difficulty_rectangles() {
        let at = |x, y| DIFFICULTIES.iter().find(|(r, _, _)| r.contains(x, y)).map(|d| d.2);
        assert_eq!(at(215, 263), Some(Difficulty::Easy));
        assert_eq!(at(323, 263), Some(Difficulty::Medium));
        assert_eq!(at(427, 263), Some(Difficulty::Hard));
        assert_eq!(at(270, 263), Some(Difficulty::Medium), "shared edge goes to the right one");
        assert_eq!(at(476, 263), None);
    }
}

//! Message boxes. The original uses standard Windows message boxes (`interface.md`, Message
//! boxes); the port draws its own in the same spirit: a bevelled box centred on the screen,
//! the text, and a row of buttons. Modal: while one is open nothing else gets input and the
//! park's clock doesn't run (Windows message boxes are task-modal).

use park_platform::Framebuffer;

use super::{HAlign, Label, Rect, VAlign, bevel, colour, frame};
use crate::text::{FontId, Fonts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buttons {
    Ok,
    YesNo,
    YesNoCancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Yes,
    No,
    Cancel,
}

impl Answer {
    fn caption(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Yes => "Yes",
            Self::No => "No",
            Self::Cancel => "Cancel",
        }
    }
}

impl Buttons {
    fn answers(self) -> &'static [Answer] {
        match self {
            Self::Ok => &[Answer::Ok],
            Self::YesNo => &[Answer::Yes, Answer::No],
            Self::YesNoCancel => &[Answer::Yes, Answer::No, Answer::Cancel],
        }
    }

    /// The answer Escape gives: Cancel where offered, else No, else OK.
    fn escape(self) -> Answer {
        match self {
            Self::Ok => Answer::Ok,
            Self::YesNo => Answer::No,
            Self::YesNoCancel => Answer::Cancel,
        }
    }
}

/// An open message box; `T` says what the answer is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog<T> {
    pub text: String,
    pub buttons: Buttons,
    pub purpose: T,
}

const BUTTON_W: i32 = 75;
const BUTTON_H: i32 = 23;
const PAD: i32 = 12;
const GAP: i32 = 8;

impl<T> Dialog<T> {
    pub fn new(text: impl Into<String>, buttons: Buttons, purpose: T) -> Self {
        Self { text: text.into(), buttons, purpose }
    }

    /// The box and its buttons on a screen of `screen`'s size.
    pub fn layout(&self, screen: Rect, fonts: &Fonts) -> (Rect, Vec<(Rect, Answer)>) {
        let lines: Vec<&str> = self.text.split('|').collect();
        let text_w = lines.iter().map(|l| fonts.width(FontId::Menu, l)).max().unwrap_or(0);
        let text_h = fonts.line_height(FontId::Menu) * i32::try_from(lines.len()).unwrap_or(1);
        let answers = self.buttons.answers();
        let count = i32::try_from(answers.len()).unwrap_or(1);
        let row_w = count * BUTTON_W + (count - 1) * GAP;
        let width = (text_w + 2 * PAD).max(row_w + 2 * PAD).min(screen.width);
        let height = PAD + text_h + PAD + BUTTON_H + PAD;
        let x = screen.x + (screen.width - width) / 2;
        let boxed = Rect::new(x, screen.y + (screen.height - height) / 2, width, height);
        let left = boxed.x + (width - row_w) / 2;
        let top = boxed.bottom() - PAD - BUTTON_H;
        let buttons = answers
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let x = left + i32::try_from(i).unwrap_or(0) * (BUTTON_W + GAP);
                (Rect::new(x, top, BUTTON_W, BUTTON_H), a)
            })
            .collect();
        (boxed, buttons)
    }

    /// A press at (`x`, `y`): the answer of the button under it.
    pub fn press(&self, x: i32, y: i32, screen: Rect, fonts: &Fonts) -> Option<Answer> {
        let (_, buttons) = self.layout(screen, fonts);
        buttons.into_iter().find(|(r, _)| r.contains(x, y)).map(|(_, a)| a)
    }

    /// A typed character: Enter gives the first answer, Escape the cancelling one, and a
    /// button's initial letter that button.
    pub fn typed(&self, c: char) -> Option<Answer> {
        let answers = self.buttons.answers();
        match c {
            '\r' | '\n' => answers.first().copied(),
            '\u{1b}' => Some(self.buttons.escape()),
            c => answers
                .iter()
                .copied()
                .find(|a| a.caption().chars().next().is_some_and(|f| f.eq_ignore_ascii_case(&c))),
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, fonts: &Fonts) {
        let screen = Rect::of(fb);
        let (b, buttons) = self.layout(screen, fonts);
        bevel(fb, b);
        let text =
            Rect::new(b.x + PAD, b.y + PAD - 2, b.width - 2 * PAD, b.height - BUTTON_H - 2 * PAD);
        Label::centred(text, &self.text, FontId::Menu, colour::BLACK)
            .plain()
            .align(HAlign::Centre, VAlign::Centre)
            .draw(fb, fonts);
        for (i, (r, a)) in buttons.iter().enumerate() {
            bevel(fb, *r);
            if i == 0 {
                frame(fb, Rect::new(r.x - 1, r.y - 1, r.width + 2, r.height + 2), colour::BLACK);
            }
            Label::centred(*r, a.caption(), FontId::Menu, colour::BLACK).plain().draw(fb, fonts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_hit_and_keys() {
        let fonts = Fonts::new();
        let screen = Rect::new(0, 0, 640, 480);
        let d = Dialog::new(
            "Do you want to save your game before leaving SimPark?",
            Buttons::YesNoCancel,
            (),
        );
        let (b, buttons) = d.layout(screen, &fonts);
        assert!(b.x > 0 && b.right() < 640);
        assert_eq!(buttons.len(), 3);
        for (r, a) in &buttons {
            assert_eq!(d.press(r.x + 3, r.y + 3, screen, &fonts), Some(*a));
        }
        assert_eq!(d.press(b.x + 1, b.y + 1, screen, &fonts), None);
        assert_eq!(d.typed('\r'), Some(Answer::Yes));
        assert_eq!(d.typed('\u{1b}'), Some(Answer::Cancel));
        assert_eq!(d.typed('n'), Some(Answer::No));
        assert_eq!(Dialog::new("x", Buttons::YesNo, ()).typed('\u{1b}'), Some(Answer::No));
    }
}

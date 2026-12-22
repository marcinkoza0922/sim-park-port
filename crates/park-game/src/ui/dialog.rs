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
const MARGIN: i32 = 16;

/// Splits `text` on explicit `'|'` line breaks, then word-wraps any segment wider than `max_w`
/// so long messages and file paths stay inside the dialog box.
fn wrap_lines(text: &str, max_w: i32, fonts: &Fonts) -> Vec<String> {
    let mut out = Vec::new();
    for segment in text.split('|') {
        if segment.is_empty() || fonts.width(FontId::Menu, segment) <= max_w {
            out.push(segment.to_owned());
            continue;
        }
        let mut current = String::new();
        for word in segment.split_whitespace() {
            let candidate =
                if current.is_empty() { word.to_owned() } else { format!("{current} {word}") };
            if fonts.width(FontId::Menu, &candidate) <= max_w {
                current = candidate;
                continue;
            }
            if !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            if fonts.width(FontId::Menu, word) <= max_w {
                word.clone_into(&mut current);
            } else {
                wrap_long_token(word, max_w, fonts, &mut out, &mut current);
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Breaks a single token wider than `max_w` (typically a file path), preferring `/` or `\`
/// boundaries before falling back to character boundaries.
fn wrap_long_token(
    token: &str,
    max_w: i32,
    fonts: &Fonts,
    out: &mut Vec<String>,
    current: &mut String,
) {
    let mut parts: Vec<String> = Vec::new();
    let mut start = 0;
    for (idx, ch) in token.char_indices() {
        if matches!(ch, '/' | '\\') {
            let end = idx + ch.len_utf8();
            if let Some(slice) = token.get(start..end) {
                parts.push(slice.to_owned());
            }
            start = end;
        }
    }
    if let Some(tail) = token.get(start..).filter(|s| !s.is_empty()) {
        parts.push(tail.to_owned());
    }
    for part in parts {
        let mut candidate = current.clone();
        candidate.push_str(&part);
        if fonts.width(FontId::Menu, &candidate) <= max_w {
            *current = candidate;
            continue;
        }
        if !current.is_empty() {
            out.push(std::mem::take(current));
        }
        if fonts.width(FontId::Menu, &part) <= max_w {
            *current = part;
            continue;
        }
        for ch in part.chars() {
            let mut next = current.clone();
            next.push(ch);
            if !current.is_empty() && fonts.width(FontId::Menu, &next) > max_w {
                out.push(std::mem::take(current));
            }
            current.push(ch);
        }
    }
}

impl<T> Dialog<T> {
    pub fn new(text: impl Into<String>, buttons: Buttons, purpose: T) -> Self {
        Self { text: text.into(), buttons, purpose }
    }

    /// The wrapped text lines and bounding box layout on a screen of `screen`'s size.
    fn layout_with_lines(
        &self,
        screen: Rect,
        fonts: &Fonts,
    ) -> (Rect, Vec<(Rect, Answer)>, Vec<String>) {
        let answers = self.buttons.answers();
        let count = i32::try_from(answers.len()).unwrap_or(1);
        let row_w = count * BUTTON_W + (count - 1) * GAP;
        let max_box_w = (screen.width - 2 * MARGIN).max(row_w + 2 * PAD).min(screen.width);
        let max_text_w = (max_box_w - 2 * PAD).max(1);
        let lines = wrap_lines(&self.text, max_text_w, fonts);
        let text_w = lines.iter().map(|l| fonts.width(FontId::Menu, l)).max().unwrap_or(0);
        let line_h = fonts.line_height(FontId::Menu);
        let raw_text_h = line_h * i32::try_from(lines.len()).unwrap_or(1);
        let width = (text_w + 2 * PAD).max(row_w + 2 * PAD).min(max_box_w);
        let height = (PAD + raw_text_h + PAD + BUTTON_H + PAD).min(screen.height);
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
        (boxed, buttons, lines)
    }

    /// The box and its buttons on a screen of `screen`'s size.
    pub fn layout(&self, screen: Rect, fonts: &Fonts) -> (Rect, Vec<(Rect, Answer)>) {
        let (boxed, buttons, _) = self.layout_with_lines(screen, fonts);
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
        let (b, buttons, lines) = self.layout_with_lines(screen, fonts);
        let wrapped = lines.join("|");
        bevel(fb, b);
        let text =
            Rect::new(b.x + PAD, b.y + PAD - 2, b.width - 2 * PAD, b.height - BUTTON_H - 2 * PAD);
        Label::centred(text, &wrapped, FontId::Menu, colour::BLACK)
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

    #[test]
    fn wraps_long_single_line_and_long_paths_inside_screen() {
        let fonts = Fonts::new();
        let screen = Rect::new(0, 0, 640, 480);
        let long = "Could not open /very/long/directory/path/with/many/segments/for/testing/SIMPARK/SAVEDPAR/BEAR.PRK: corrupt save: saved park MAP chunk header bytes 6-7 are unexpected";
        let d = Dialog::new(long, Buttons::Ok, ());
        let (b, buttons, lines) = d.layout_with_lines(screen, &fonts);
        assert!(lines.len() >= 2, "expected wrapped lines, got {lines:?}");
        assert!(b.x >= MARGIN && b.right() <= 640 - MARGIN, "box {b:?}");
        let inner_w = b.width - 2 * PAD;
        for line in &lines {
            assert!(
                fonts.width(FontId::Menu, line) <= inner_w,
                "line {line:?} exceeds inner width {inner_w}"
            );
        }
        assert!(buttons[0].0.bottom() <= 480);

        let explicit = Dialog::new("First line|Second line", Buttons::Ok, ());
        let (_, _, exp_lines) = explicit.layout_with_lines(screen, &fonts);
        assert_eq!(exp_lines, ["First line", "Second line"]);
    }
}

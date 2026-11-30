//! The Identa-Species statement line (`pda.md` §4, Statement): laid out word by word in
//! font 2 from 4 px inside the area's top-left, wrapping at its right edge − 4. A marked
//! phrase is one word group; one with a level other than 0 can be clicked.

use park_formats::call_text::identify::Span;

use crate::text::{FontId, Fonts};
use crate::ui::Rect;

pub const FONT: FontId = FontId::B;

/// One placed word or phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub rect: Rect,
    pub text: String,
    /// The mark's level; 0 for plain text (not clickable).
    pub level: u32,
}

/// A word (or a whole marked phrase) and whether whitespace came before it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    text: String,
    level: u32,
    space_before: bool,
}

fn tokens(spans: &[Span]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut space = false;
    for span in spans {
        match span {
            Span::Text(text) => {
                let mut word = String::new();
                for ch in text.chars() {
                    if ch.is_whitespace() {
                        if !word.is_empty() {
                            let text = std::mem::take(&mut word);
                            out.push(Token { text, level: 0, space_before: space });
                        }
                        space = true;
                    } else {
                        // A word glued to the previous piece (punctuation after a phrase)
                        // keeps `space` false.
                        word.push(ch);
                    }
                }
                if !word.is_empty() {
                    out.push(Token { text: word, level: 0, space_before: space });
                    space = false;
                }
            }
            Span::Mark { text, level, .. } => {
                out.push(Token { text: text.clone(), level: *level, space_before: space });
                space = false;
            }
        }
    }
    out
}

/// Places the statement in `area`.
pub fn layout(fonts: &Fonts, spans: &[Span], area: Rect) -> Vec<Piece> {
    let (left, right) = (area.x + 4, area.right() - 4);
    let line_h = fonts.line_height(FONT);
    let space_w = fonts.width(FONT, " ");
    let (mut x, mut y) = (left, area.y + 4);
    let mut out = Vec::new();
    for t in tokens(spans) {
        let w = fonts.width(FONT, &t.text);
        let mut gap = if t.space_before && x > left { space_w } else { 0 };
        if x + gap + w > right && x > left {
            x = left;
            y += line_h;
            gap = 0;
        }
        out.push(Piece { rect: Rect::new(x + gap, y, w, line_h), text: t.text, level: t.level });
        x += gap + w;
    }
    out
}

/// The node to go back to when a mark of `level` is clicked on node `path`: the path cut to
/// `level` − 1 digits (the question the phrase answers). `None` for level 0.
pub fn back_to(path: &str, level: u32) -> Option<String> {
    let keep = usize::try_from(level.checked_sub(1)?).ok()?;
    Some(path.chars().take(keep).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::ltrb;

    fn spans() -> Vec<Span> {
        vec![
            Span::Text("It is a ".into()),
            Span::Mark { text: "beeping".into(), upper: true, level: 1 },
            Span::Text(" gadget with ".into()),
            Span::Mark { text: "two lights".into(), upper: false, level: 2 },
            Span::Text(".".into()),
        ]
    }

    #[test]
    fn words_and_phrases_are_placed_in_order_with_spaces() {
        let fonts = Fonts::new();
        let pieces = layout(&fonts, &spans(), ltrb(77, 357, 557, 405));
        let texts: Vec<&str> = pieces.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(texts, ["It", "is", "a", "beeping", "gadget", "with", "two lights", "."]);
        assert_eq!((pieces[0].rect.x, pieces[0].rect.y), (81, 361));
        let levels: Vec<u32> = pieces.iter().map(|p| p.level).collect();
        assert_eq!(levels, [0, 0, 0, 1, 0, 0, 2, 0]);
        let space = fonts.width(FONT, " ");
        assert_eq!(pieces[1].rect.x, pieces[0].rect.right() + space);
        assert_eq!(pieces[7].rect.x, pieces[6].rect.right(), "the full stop is glued on");
    }

    #[test]
    fn long_statements_wrap_and_keep_phrases_whole() {
        let fonts = Fonts::new();
        let pieces = layout(&fonts, &spans(), ltrb(0, 0, 90, 100));
        assert!(pieces.iter().all(|p| p.rect.right() <= 86 || p.rect.x == 4), "{pieces:?}");
        let two = pieces.iter().find(|p| p.text == "two lights").unwrap();
        assert!(two.rect.y > 4, "on a later line");
        let lines: std::collections::BTreeSet<i32> = pieces.iter().map(|p| p.rect.y).collect();
        assert!(lines.len() >= 3);
    }

    #[test]
    fn marks_go_back_to_the_question_they_answer() {
        assert_eq!(back_to("0110", 1).as_deref(), Some(""));
        assert_eq!(back_to("0110", 3).as_deref(), Some("01"));
        assert_eq!(back_to("0110", 0), None);
    }
}

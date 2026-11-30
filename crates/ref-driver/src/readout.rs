//! Reads the date and money from the park view's top-left panel.
//!
//! Both fields are drawn in the game's bitmap font in one pale yellow (`#FFFFBB`),
//! right-aligned, over a textured background. A field is turned into a mask of text-coloured
//! pixels, split into glyphs ([`segment`]), and each glyph is looked up in a [`Font`] learned
//! from labelled screenshots. Snowflakes in winter are white or pale blue, so they don't count
//! as text, though one may hide a text pixel (the font's matching tolerates one).

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};

use crate::font::{Font, Mask};
use crate::image::Rgb;
use crate::segment::{self, Piece};

/// A rectangle in game coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

/// The date box ("May '00"), inside its frame.
pub const DATE: Rect = Rect { x: 42, y: 10, w: 64, h: 14 };
/// The money box ("$10,000"), inside its frame. Same size and text offset as [`DATE`], so
/// digits learned in one field are recognized in the other.
pub const MONEY: Rect = Rect { x: 42, y: 26, w: 64, h: 14 };

/// What [`read`] found; `None` where a field was empty or had unknown glyphs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Readout {
    pub date: Option<String>,
    pub money: Option<i64>,
    /// The raw text of each field, `?` for unknown glyphs (for diagnosing).
    pub raw_date: String,
    pub raw_money: String,
}

/// Whether a pixel has the panel's text colour.
pub fn is_text([r, g, b]: [u8; 3]) -> bool {
    r >= 0xf0 && g >= 0xf0 && (0xa0..=0xd8).contains(&b)
}

/// The text-coloured pixels of `rect`.
pub fn mask(img: &Rgb, rect: Rect) -> Mask {
    let mut m = Mask::new(rect.w, rect.h);
    for y in 0..rect.h {
        for x in 0..rect.w {
            let on = img.get(rect.x + x, rect.y + y).is_some_and(is_text);
            m.set(x, y, on);
        }
    }
    m
}

/// Reads one field as text; unknown glyphs come out as `?`.
pub fn read_field(img: &Rgb, rect: Rect, font: &Font) -> String {
    segment::segment(&mask(img, rect))
        .iter()
        .map(|p| match p {
            Piece::Run(m) => font.recognize_run(m),
            Piece::Space => " ".to_owned(),
        })
        .collect()
}

/// Reads the date and money.
pub fn read(img: &Rgb, font: &Font) -> Readout {
    let raw_date = read_field(img, DATE, font);
    let raw_money = read_field(img, MONEY, font);
    let date = (!raw_date.is_empty() && !raw_date.contains('?')).then(|| raw_date.clone());
    let money = parse_money(&raw_money);
    Readout { date, money, raw_date, raw_money }
}

/// Parses "$10,000" or "-$250" into dollars.
pub fn parse_money(text: &str) -> Option<i64> {
    let negative = text.starts_with('-');
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let valid = text.chars().all(|c| c.is_ascii_digit() || matches!(c, '$' | ',' | '-'));
    if digits.is_empty() || !valid {
        return None;
    }
    let value: i64 = digits.parse().ok()?;
    Some(if negative { -value } else { value })
}

/// Learns templates from a screenshot showing the park view with known `date` and `money`
/// texts (as displayed, e.g. "May '00" and "$10,000"). Returns the number of new templates.
pub fn learn(font: &mut Font, img: &Rgb, date: Option<&str>, money: Option<&str>) -> Result<usize> {
    let mut added = 0;
    if let Some(text) = date {
        added += learn_field(font, img, DATE, text)?;
    }
    if let Some(text) = money {
        added += learn_field(font, img, MONEY, text)?;
    }
    Ok(added)
}

/// Learns from every line `screenshot|date|money` of the file `list` (blank lines and lines
/// starting with `#` are skipped; empty date or money fields are not learned). Screenshot
/// paths are relative to the list's directory.
pub fn learn_list(font: &mut Font, list: &Path) -> Result<usize> {
    let text = fs::read_to_string(list).with_context(|| format!("reading {}", list.display()))?;
    let dir = list.parent().unwrap_or_else(|| Path::new("."));
    let mut added = 0;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut fields = line.split('|');
        let (Some(file), date, money) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let img = Rgb::load_png(&dir.join(file))?;
        added += learn(font, &img, nonempty(date), nonempty(money))
            .with_context(|| format!("learning from {file}"))?;
    }
    Ok(added)
}

fn nonempty(field: Option<&str>) -> Option<&str> {
    field.map(str::trim).filter(|s| !s.is_empty())
}

fn learn_field(font: &mut Font, img: &Rgb, rect: Rect, text: &str) -> Result<usize> {
    let count = text.chars().filter(|c| !c.is_whitespace()).count();
    let glyphs = segment::glyphs_for_learning(&mask(img, rect), count, font)
        .with_context(|| format!("learning '{text}'"))?;
    font.learn(&glyphs, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: [u8; 3] = [0xff, 0xff, 0xbb];
    const BACK: [u8; 3] = [0x77, 0x73, 0x53];

    /// Made-up 3×5 glyphs (not the game's font) for the synthetic tests.
    const GLYPHS: [(char, [&str; 5]); 4] = [
        ('1', [".#.", "##.", ".#.", ".#.", "###"]),
        ('0', ["###", "#.#", "#.#", "#.#", "###"]),
        ('$', [".##", "##.", ".#.", ".##", "##."]),
        (',', ["...", "...", "...", ".#.", "#.."]),
    ];

    fn draw(img: &mut Rgb, rect: Rect, text: &str) {
        // Right-aligned, one blank column between glyphs, three-pixel top margin.
        let width = text.chars().count() * 4 - 1;
        let mut x = rect.x + rect.w - 2 - width;
        for c in text.chars() {
            if let Some((_, rows)) = GLYPHS.iter().find(|(g, _)| *g == c) {
                for (dy, row) in rows.iter().enumerate() {
                    for (dx, b) in row.bytes().enumerate() {
                        if b == b'#' {
                            img.set(x + dx, rect.y + 3 + dy, TEXT);
                        }
                    }
                }
            }
            x += 4;
        }
    }

    fn screen(money: &str) -> Rgb {
        let mut img = Rgb::filled(640, 480, BACK);
        draw(&mut img, MONEY, money);
        img
    }

    #[test]
    fn learns_then_reads_money() {
        let mut font = Font::default();
        assert_eq!(learn(&mut font, &screen("$10,000"), None, Some("$10,000")).unwrap(), 4);
        let r = read(&screen("$1,010"), &font);
        assert_eq!(r.raw_money, "$1,010");
        assert_eq!(r.money, Some(1010));
        assert_eq!(r.date, None);
    }

    #[test]
    fn unknown_glyphs_read_as_question_marks() {
        let mut font = Font::default();
        learn(&mut font, &screen("$1,1"), None, Some("$1,1")).unwrap();
        let r = read(&screen("$10"), &font);
        assert_eq!(r.raw_money, "$1?");
        assert_eq!(r.money, None);
    }

    #[test]
    fn parses_money() {
        assert_eq!(parse_money("$10,000"), Some(10_000));
        assert_eq!(parse_money("-$250"), Some(-250));
        assert_eq!(parse_money("$1?0"), None);
        assert_eq!(parse_money(""), None);
    }
}

//! Glyph templates for reading the game's on-screen text, learned from labelled screenshots.
//!
//! The templates are the game's own glyph shapes, so they are game-derived data: they live in
//! the reference install (`font.txt`), never in the repository. The file is plain text, one
//! block per glyph:
//!
//! ```text
//! glyph 7
//! ######
//! ....##
//! ...##.
//!
//! ```

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};

/// A binary image: `true` where the text colour is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    pub bits: Vec<bool>,
}

impl Mask {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, bits: vec![false; width * height] }
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        x < self.width && self.bits.get(y * self.width + x).copied().unwrap_or(false)
    }

    pub fn set(&mut self, x: usize, y: usize, on: bool) {
        if x < self.width
            && let Some(b) = self.bits.get_mut(y * self.width + x)
        {
            *b = on;
        }
    }

    pub fn column_empty(&self, x: usize) -> bool {
        (0..self.height).all(|y| !self.get(x, y))
    }

    /// Columns `from..to` as a new mask.
    #[must_use]
    pub fn columns(&self, from: usize, to: usize) -> Self {
        let to = to.min(self.width);
        let from = from.min(to);
        let mut out = Self::new(to - from, self.height);
        for y in 0..self.height {
            for x in from..to {
                out.set(x - from, y, self.get(x, y));
            }
        }
        out
    }

    /// Number of differing pixels, or `None` if the sizes differ.
    pub fn distance(&self, other: &Self) -> Option<usize> {
        if self.width != other.width || self.height != other.height {
            return None;
        }
        Some(self.bits.iter().zip(&other.bits).filter(|(a, b)| a != b).count())
    }

    fn rows(&self) -> impl Iterator<Item = String> + '_ {
        (0..self.height)
            .map(|y| (0..self.width).map(|x| if self.get(x, y) { '#' } else { '.' }).collect())
    }
}

/// Pixels a glyph may differ by and still match when no template matches exactly. The game's
/// bitmap font is drawn pixel-exact, so this only absorbs a stray background pixel.
const TOLERANCE: usize = 1;

/// A set of labelled glyph templates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Font {
    pub glyphs: Vec<(char, Mask)>,
}

impl Font {
    /// Loads `path`; a missing file is an empty font.
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).with_context(|| format!("parsing {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        fs::write(path, self.to_text()).with_context(|| format!("writing {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut font = Self::default();
        let mut lines = text.lines().peekable();
        while let Some(line) = lines.next() {
            if line.trim().is_empty() {
                continue;
            }
            let label = line.strip_prefix("glyph ").context("expected 'glyph <char>'")?;
            let mut chars = label.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                bail!("glyph label '{label}' is not one character");
            };
            let mut rows: Vec<&str> = Vec::new();
            while let Some(row) = lines.next_if(|l| !l.trim().is_empty()) {
                rows.push(row);
            }
            let width = rows.first().map_or(0, |r| r.len());
            ensure!(rows.iter().all(|r| r.len() == width), "glyph '{c}' has ragged rows");
            let mut mask = Mask::new(width, rows.len());
            for (y, row) in rows.iter().enumerate() {
                for (x, b) in row.bytes().enumerate() {
                    mask.set(x, y, b == b'#');
                }
            }
            font.glyphs.push((c, mask));
        }
        Ok(font)
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (c, mask) in &self.glyphs {
            out.push_str("glyph ");
            out.push(*c);
            out.push('\n');
            for row in mask.rows() {
                out.push_str(&row);
                out.push('\n');
            }
            out.push('\n');
        }
        out
    }

    fn exact(&self, glyph: &Mask) -> Option<char> {
        self.glyphs.iter().find(|(_, t)| t == glyph).map(|(c, _)| *c)
    }

    /// The character whose template matches `glyph` best within [`TOLERANCE`].
    pub fn recognize(&self, glyph: &Mask) -> Option<char> {
        self.glyphs
            .iter()
            .filter_map(|(c, t)| Some((t.distance(glyph)?, *c)))
            .filter(|(d, _)| *d <= TOLERANCE)
            .min_by_key(|(d, _)| *d)
            .map(|(_, c)| c)
    }

    /// Reads a run of touching glyphs: whole if it matches, otherwise the shortest known
    /// prefix followed by the rest. Unknown runs read as `?`.
    pub fn recognize_run(&self, run: &Mask) -> String {
        if let Some(c) = self.recognize(run) {
            return c.to_string();
        }
        for split in 1..run.width {
            if let Some(c) = self.recognize(&run.columns(0, split)) {
                let rest = self.recognize_run(&run.columns(split, run.width));
                if !rest.contains('?') {
                    return format!("{c}{rest}");
                }
            }
        }
        "?".to_owned()
    }

    /// Adds templates for `glyphs` labelled by the non-space characters of `text`. Existing
    /// matches are kept. Returns how many templates were added.
    pub fn learn(&mut self, glyphs: &[Mask], text: &str) -> Result<usize> {
        let labels: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
        ensure!(
            labels.len() == glyphs.len(),
            "'{text}' has {} characters but the image has {} glyphs",
            labels.len(),
            glyphs.len()
        );
        let mut added = 0;
        for (c, glyph) in labels.into_iter().zip(glyphs) {
            match self.exact(glyph) {
                Some(known) if known == c => {}
                Some(known) => bail!("glyph labelled '{c}' is identical to '{known}'"),
                None => {
                    self.glyphs.push((c, glyph.clone()));
                    added += 1;
                }
            }
        }
        Ok(added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn mask(rows: &[&str]) -> Mask {
        let mut m = Mask::new(rows[0].len(), rows.len());
        for (y, row) in rows.iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                m.set(x, y, b == b'#');
            }
        }
        m
    }

    #[test]
    fn text_round_trip() {
        let mut font = Font::default();
        font.glyphs.push(('1', mask(&[".#", "##", ".#"])));
        font.glyphs.push(('\'', mask(&["#", "#", "."])));
        assert_eq!(Font::parse(&font.to_text()).unwrap(), font);
    }

    #[test]
    fn recognizes_with_tolerance_and_splits_runs() {
        let one = mask(&[".#", "##", ".#", ".#"]);
        let bar = mask(&["###", "...", "...", "###"]);
        let font = Font { glyphs: vec![('1', one.clone()), ('=', bar.clone())] };
        let mut noisy = one.clone();
        noisy.set(0, 3, true);
        assert_eq!(font.recognize(&noisy), Some('1'));
        // '1' and '=' touching, no blank column between them.
        let mut run = Mask::new(5, 4);
        for y in 0..4 {
            for x in 0..2 {
                run.set(x, y, one.get(x, y));
            }
            for x in 0..3 {
                run.set(x + 2, y, bar.get(x, y));
            }
        }
        assert_eq!(font.recognize_run(&run), "1=");
        assert_eq!(font.recognize_run(&mask(&["#.#", "###", "#.#", "#.#"])), "?");
    }

    #[test]
    fn learn_checks_counts_and_conflicts() {
        let a = mask(&["##", "#."]);
        let b = mask(&["#.", "##"]);
        let mut font = Font::default();
        assert_eq!(font.learn(&[a.clone(), b.clone()], "a b").unwrap(), 2);
        assert_eq!(font.learn(std::slice::from_ref(&a), "a").unwrap(), 0);
        font.learn(std::slice::from_ref(&a), "ab").unwrap_err();
        font.learn(&[b], "a").unwrap_err();
    }
}

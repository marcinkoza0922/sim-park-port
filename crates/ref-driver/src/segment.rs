//! Splitting a line of text (a [`Mask`]) into glyphs.
//!
//! Glyphs are found as connected groups of text pixels whose column ranges overlap, so dotted
//! letters stay whole. With 8-connectivity a letter's thin diagonal stroke stays in one piece
//! (the "N" of "Nov"), but two letters that touch corner to corner merge (the "ay" of "May").
//! With 4-connectivity it's the other way round. Reading uses 8-connected runs and lets the
//! font split runs it doesn't know ([`Font::recognize_run`]); learning, which has no templates
//! to split with yet, falls back to 4-connected pieces only where it needs more glyphs.

use anyhow::{Result, bail};

use crate::font::{Font, Mask};

/// Blank columns that separate words rather than letters.
const SPACE_GAP: usize = 4;

/// A piece of a line: a run of glyph columns, or a word gap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Run(Mask),
    Space,
}

/// Splits a line into 8-connected runs and word gaps.
pub fn segment(m: &Mask) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut prev_end: Option<usize> = None;
    for (start, end) in ranges(m, true) {
        if prev_end.is_some_and(|p| start > p + SPACE_GAP) {
            pieces.push(Piece::Space);
        }
        pieces.push(Piece::Run(m.columns(start, end + 1)));
        prev_end = Some(end);
    }
    pieces
}

/// The runs of a line without its spaces.
pub fn runs(m: &Mask) -> Vec<Mask> {
    segment(m)
        .into_iter()
        .filter_map(|p| match p {
            Piece::Run(r) => Some(r),
            Piece::Space => None,
        })
        .collect()
}

/// Glyphs for learning `count` labels from line `m`: its runs if there are `count` of them;
/// otherwise runs that `font` doesn't recognize are split into their 4-connected pieces.
pub fn glyphs_for_learning(m: &Mask, count: usize, font: &Font) -> Result<Vec<Mask>> {
    let whole = runs(m);
    if whole.len() == count {
        return Ok(whole);
    }
    let mut split = Vec::new();
    for run in &whole {
        if font.recognize(run).is_some() {
            split.push(run.clone());
        } else {
            split.extend(ranges(run, false).into_iter().map(|(s, e)| run.columns(s, e + 1)));
        }
    }
    if split.len() != count {
        bail!(
            "found {} glyphs ({} when split), expected {count}; try another screenshot",
            whole.len(),
            split.len()
        );
    }
    Ok(split)
}

/// Sorted, merged inclusive column ranges of the connected pixel groups of `m`.
fn ranges(m: &Mask, eight: bool) -> Vec<(usize, usize)> {
    let mut groups = column_ranges(m, eight);
    groups.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in groups {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// Inclusive column range of each 4- or 8-connected group of set pixels.
fn column_ranges(m: &Mask, eight: bool) -> Vec<(usize, usize)> {
    let mut seen = Mask::new(m.width, m.height);
    let mut ranges = Vec::new();
    for y0 in 0..m.height {
        for x0 in 0..m.width {
            if !m.get(x0, y0) || seen.get(x0, y0) {
                continue;
            }
            let (mut lo, mut hi) = (x0, x0);
            let mut stack = vec![(x0, y0)];
            seen.set(x0, y0, true);
            while let Some((x, y)) = stack.pop() {
                lo = lo.min(x);
                hi = hi.max(x);
                for (dx, dy) in
                    [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)]
                        .into_iter()
                        .take(if eight { 8 } else { 4 })
                {
                    let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                    else {
                        continue;
                    };
                    if ny < m.height && m.get(nx, ny) && !seen.get(nx, ny) {
                        seen.set(nx, ny, true);
                        stack.push((nx, ny));
                    }
                }
            }
            ranges.push((lo, hi));
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(pieces: &[Mask]) -> Vec<usize> {
        pieces.iter().map(|g| g.width).collect()
    }

    /// "a" (columns 0-2, row 2) touching "y" (columns 3-4, rows 0-1) only at a corner, then
    /// a diagonal "N"-like stroke (columns 6-8) and an "i" with a dot (column 10).
    fn line() -> Mask {
        let mut m = Mask::new(11, 3);
        let on = [(0, 2), (1, 2), (2, 2), (3, 1), (3, 0), (4, 0)]
            .into_iter()
            .chain([(6, 0), (7, 1), (8, 2)])
            .chain([(10, 0), (10, 2)]);
        for (x, y) in on {
            m.set(x, y, true);
        }
        m
    }

    #[test]
    fn segments_eight_connected_and_keeps_dots() {
        assert_eq!(widths(&runs(&line())), [5, 3, 1]);
    }

    #[test]
    fn learning_splits_only_unknown_runs() {
        let m = line();
        assert_eq!(widths(&glyphs_for_learning(&m, 3, &Font::default()).unwrap()), [5, 3, 1]);
        // Splitting everything would give a, y, three diagonal pixels and i: too many.
        glyphs_for_learning(&m, 4, &Font::default()).unwrap_err();
        // Once the diagonal is known, only "ay" is split.
        let mut font = Font::default();
        font.glyphs.push(('N', runs(&m)[1].clone()));
        assert_eq!(widths(&glyphs_for_learning(&m, 4, &font).unwrap()), [3, 2, 3, 1]);
    }

    #[test]
    fn marks_word_gaps() {
        let mut m = Mask::new(12, 2);
        m.set(0, 0, true);
        m.set(2, 0, true);
        m.set(8, 1, true);
        let pieces = segment(&m);
        assert_eq!(pieces.len(), 4);
        assert_eq!(pieces[2], Piece::Space);
    }
}

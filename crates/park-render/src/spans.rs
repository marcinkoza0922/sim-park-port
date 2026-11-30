//! A faster blit for park sprites: each sprite's opaque runs, found once and cached, are
//! copied as slices, and transparent runs cost nothing. Draws exactly what [`blit::blit`]
//! draws (the tests compare them).

use std::collections::BTreeMap;

use park_formats::sprite::Sprite;
use park_platform::Framebuffer;

use crate::blit::{self, Blit, Rect};

/// The opaque runs of one sprite: `(first column, length)` per row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spans {
    /// Start of each row's runs in `runs`, plus one past the last.
    rows: Vec<usize>,
    runs: Vec<(u16, u16)>,
}

impl Spans {
    pub fn new(sprite: &Sprite) -> Self {
        let w = usize::from(sprite.width);
        let mut rows = vec![0];
        let mut runs = Vec::new();
        for row in sprite.opacity().chunks(w.max(1)).take(usize::from(sprite.height)) {
            let mut x = 0;
            while x < row.len() {
                let skip = row.iter().skip(x).take_while(|&&o| !o).count();
                x += skip;
                let len = row.iter().skip(x).take_while(|&&o| o).count();
                if len > 0 {
                    let to_u16 = |v: usize| u16::try_from(v).unwrap_or(u16::MAX);
                    runs.push((to_u16(x), to_u16(len)));
                }
                x += len;
            }
            rows.push(runs.len());
        }
        Self { rows, runs }
    }

    fn row(&self, r: usize) -> &[(u16, u16)] {
        match (self.rows.get(r), self.rows.get(r + 1)) {
            (Some(&a), Some(&b)) => self.runs.get(a..b).unwrap_or_default(),
            _ => &[],
        }
    }
}

/// Spans per sprite ID, built on first use.
#[derive(Debug, Clone, Default)]
pub struct SpanCache {
    spans: BTreeMap<u32, Spans>,
}

impl SpanCache {
    pub fn get(&mut self, id: u32, sprite: &Sprite) -> &Spans {
        self.spans.entry(id).or_insert_with(|| Spans::new(sprite))
    }
}

/// [`blit::blit`] using the sprite's `spans`.
pub fn blit(fb: &mut Framebuffer, sprite: &Sprite, spans: &Spans, x: i32, y: i32, opts: Blit<'_>) {
    let target = blit::bounds(sprite, x, y, opts.mirrored);
    let full = Rect::of(fb);
    let area = target.intersect(opts.clip.map_or(full, |c| c.intersect(full)));
    if area.is_empty() {
        return;
    }
    let to_usize = |v: i32| usize::try_from(v).unwrap_or(0);
    let (w, fb_w) = (usize::from(sprite.width), to_usize(full.width));
    // Image columns visible through the clip, as a half-open range.
    let (lo, hi) = if opts.mirrored {
        (target.right() - area.right(), target.right() - area.x)
    } else {
        (area.x - target.x, area.right() - target.x)
    };
    let indices = sprite.indices();
    let pixels = fb.pixels_mut();
    for sy in area.y..area.bottom() {
        let row = to_usize(sy - target.y);
        let dst_row = to_usize(sy) * fb_w;
        for &(start, len) in spans.row(row) {
            // The run's visible image columns, half-open.
            let first = i32::from(start).max(lo);
            let end = (i32::from(start) + i32::from(len)).min(hi);
            if first >= end {
                continue;
            }
            let src_range = row * w + to_usize(first)..row * w + to_usize(end);
            let dst_x = if opts.mirrored { target.right() - end } else { target.x + first };
            let dst_range = dst_row + to_usize(dst_x)..dst_row + to_usize(dst_x + end - first);
            let (Some(src), Some(dst)) = (indices.get(src_range), pixels.get_mut(dst_range)) else {
                continue;
            };
            match (opts.mirrored, opts.remap) {
                (false, None) => dst.copy_from_slice(src),
                (false, Some(table)) => copy(dst.iter_mut().zip(src), table),
                (true, None) => {
                    for (out, &index) in dst.iter_mut().rev().zip(src) {
                        *out = index;
                    }
                }
                (true, Some(table)) => copy(dst.iter_mut().rev().zip(src), table),
            }
        }
    }
}

fn copy<'a>(pairs: impl Iterator<Item = (&'a mut u8, &'a u8)>, table: &[u8; 256]) {
    for (d, &s) in pairs {
        *d = table.get(usize::from(s)).copied().unwrap_or(s);
    }
}

#[cfg(test)]
mod tests {
    use park_platform::Size;

    use super::*;
    use crate::synthetic::Canvas;

    #[test]
    fn matches_the_plain_blit_everywhere() {
        // Ragged rows, holes and fully transparent rows.
        let canvas = Canvas::new(23, 9, (-11, -9)).paint(|x, y| {
            ((x * 7 + y * 3) % 5 != 0 && y != 4).then_some(u8::try_from(x + 10 * y).unwrap())
        });
        let sprite = Sprite::parse(&canvas.encode()).unwrap();
        let spans = Spans::new(&sprite);
        let mut remap = [0u8; 256];
        for (i, r) in remap.iter_mut().enumerate() {
            *r = u8::try_from(255 - i).unwrap();
        }
        let clips = [None, Some(Rect::new(5, 3, 9, 4)), Some(Rect::new(-3, -3, 12, 30))];
        for (mirrored, remap, clip) in [false, true].into_iter().flat_map(|m| {
            [None, Some(&remap)]
                .into_iter()
                .flat_map(move |r| clips.into_iter().map(move |c| (m, r, c)))
        }) {
            for (x, y) in [(10, 8), (0, 0), (25, 12), (-5, 3)] {
                let opts = Blit { mirrored, clip, remap };
                let mut a = Framebuffer::new(Size::new(30, 14));
                let mut b = a.clone();
                blit::blit(&mut a, &sprite, x, y, opts);
                blit(&mut b, &sprite, &spans, x, y, opts);
                assert_eq!(a, b, "at ({x}, {y}), mirrored {mirrored}, clip {clip:?}");
            }
        }
    }
}

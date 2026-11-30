//! Drawing one sprite into the framebuffer: hotspot, mirroring, clipping and colour
//! substitution (`park-rendering.md` §6 and §9). Used for park and interface sprites alike.

use park_formats::sprite::Sprite;
use park_platform::Framebuffer;

/// A pixel rectangle with exclusive right and bottom edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    /// The whole framebuffer.
    pub fn of(fb: &Framebuffer) -> Self {
        let w = i32::try_from(fb.width()).unwrap_or(i32::MAX);
        let h = i32::try_from(fb.height()).unwrap_or(i32::MAX);
        Self::new(0, 0, w, h)
    }

    pub fn right(self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The overlap of two rectangles (possibly empty).
    #[must_use]
    pub fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        Self::new(x, y, (right - x).max(0), (bottom - y).max(0))
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// How to draw a sprite.
#[derive(Debug, Clone, Copy, Default)]
pub struct Blit<'a> {
    /// Reflect about the vertical line through the drawing position.
    pub mirrored: bool,
    /// Clip to this rectangle as well as to the framebuffer.
    pub clip: Option<Rect>,
    /// Replace each opaque index *i* with `remap[i]` (visitor colours).
    pub remap: Option<&'a [u8; 256]>,
}

/// The screen rectangle `sprite` covers when drawn at (`x`, `y`).
pub fn bounds(sprite: &Sprite, x: i32, y: i32, mirrored: bool) -> Rect {
    let (w, h) = (i32::from(sprite.width), i32::from(sprite.height));
    let (hx, hy) = (i32::from(sprite.hotspot.0), i32::from(sprite.hotspot.1));
    let left = if mirrored { x - hx - w } else { x + hx };
    Rect::new(left, y + hy, w, h)
}

/// Draws `sprite` with its hotspot at (`x`, `y`). Transparent pixels are skipped.
pub fn blit(fb: &mut Framebuffer, sprite: &Sprite, x: i32, y: i32, opts: Blit<'_>) {
    let target = bounds(sprite, x, y, opts.mirrored);
    let full = Rect::of(fb);
    let clip = opts.clip.map_or(full, |c| c.intersect(full));
    let area = target.intersect(clip);
    if area.is_empty() {
        return;
    }
    let to_usize = |v: i32| usize::try_from(v).unwrap_or(0);
    let (w, fb_w) = (usize::from(sprite.width), to_usize(Rect::of(fb).width));
    let n = to_usize(area.width);
    // The first image column drawn (leftmost on screen, or rightmost when mirrored).
    let first = if opts.mirrored { target.right() - 1 - area.x } else { area.x - target.x };
    let first = to_usize(first);
    let (indices, opacity) = (sprite.indices(), sprite.opacity());
    let pixels = fb.pixels_mut();
    for sy in area.y..area.bottom() {
        let row = to_usize(sy - target.y) * w;
        let src = if opts.mirrored {
            row + first + 1 - n..row + first + 1
        } else {
            row + first..row + first + n
        };
        let dst_start = to_usize(sy) * fb_w + to_usize(area.x);
        let (Some(src_i), Some(src_o), Some(dst)) =
            (indices.get(src.clone()), opacity.get(src), pixels.get_mut(dst_start..dst_start + n))
        else {
            continue;
        };
        if opts.mirrored {
            copy_row(dst, src_i.iter().rev().zip(src_o.iter().rev()), opts.remap);
        } else {
            copy_row(dst, src_i.iter().zip(src_o), opts.remap);
        }
    }
}

/// Copies one row's opaque pixels, through `remap` if given.
fn copy_row<'s>(
    dst: &mut [u8],
    src: impl Iterator<Item = (&'s u8, &'s bool)>,
    remap: Option<&[u8; 256]>,
) {
    match remap {
        None => {
            // Branch-free, so the compiler can vectorise it.
            for (d, (&i, &o)) in dst.iter_mut().zip(src) {
                *d = if o { i } else { *d };
            }
        }
        Some(table) => {
            for (d, (&i, &o)) in dst.iter_mut().zip(src) {
                if o {
                    *d = table.get(usize::from(i)).copied().unwrap_or(i);
                }
            }
        }
    }
}

/// Whether `sprite` drawn at (`x`, `y`) has an opaque pixel at screen (`px`, `py`): the
/// pixel-exact hit test used for picking.
pub fn hit(sprite: &Sprite, x: i32, y: i32, mirrored: bool, px: i32, py: i32) -> bool {
    let b = bounds(sprite, x, y, mirrored);
    if !b.contains(px, py) {
        return false;
    }
    let col = if mirrored { b.right() - 1 - px } else { px - b.x };
    let (Ok(col), Ok(row)) = (u16::try_from(col), u16::try_from(py - b.y)) else { return false };
    sprite.pixel(col, row).is_some()
}

#[cfg(test)]
mod tests {
    use park_platform::Size;

    use super::*;

    /// A 3 × 2 sprite, hotspot (−1, −2), pixels 1 2 3 / 4 _ 6 (one transparent).
    fn sprite() -> Sprite {
        let mut data = Vec::new();
        data.extend_from_slice(&3u16.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&(-1i16).to_le_bytes());
        data.extend_from_slice(&(-2i16).to_le_bytes());
        data.push(0);
        // Row 0: literal 1 2 3. Row 1: literal 4, skip 1, literal 6. Counts are stored − 1.
        for body in [vec![1u8, 2, 1, 2, 3], vec![1, 0, 4, 3, 0, 1, 0, 6]] {
            data.extend_from_slice(&u16::try_from(body.len() + 2).unwrap().to_le_bytes());
            data.extend_from_slice(&body);
        }
        let mut file = u32::try_from(data.len()).unwrap().to_le_bytes().to_vec();
        file.extend_from_slice(&data);
        Sprite::parse(&file).unwrap()
    }

    fn row(fb: &Framebuffer, y: u32) -> Vec<u8> {
        fb.pixels()[(y * fb.width()) as usize..((y + 1) * fb.width()) as usize].to_vec()
    }

    #[test]
    fn hotspot_places_the_image() {
        let s = sprite();
        assert_eq!(s.pixel(1, 1), None);
        let mut fb = Framebuffer::new(Size::new(5, 3));
        blit(&mut fb, &s, 2, 2, Blit::default());
        assert_eq!(row(&fb, 0), [0, 1, 2, 3, 0]);
        assert_eq!(row(&fb, 1), [0, 4, 0, 6, 0]);
    }

    #[test]
    fn mirroring_reflects_about_the_position() {
        let s = sprite();
        let mut fb = Framebuffer::new(Size::new(5, 3));
        blit(&mut fb, &s, 2, 2, Blit { mirrored: true, ..Blit::default() });
        // Columns X − hx − w … X − hx − 1 = 0 … 2, image column 0 at X − hx − 1 = 2.
        assert_eq!(row(&fb, 0), [3, 2, 1, 0, 0]);
        assert!(hit(&s, 2, 2, true, 0, 1));
        assert!(!hit(&s, 2, 2, true, 1, 1));
    }

    #[test]
    fn clipping_and_remap() {
        let s = sprite();
        let mut fb = Framebuffer::new(Size::new(5, 3));
        let mut remap = [0u8; 256];
        for (i, r) in remap.iter_mut().enumerate() {
            *r = u8::try_from(i).unwrap().wrapping_add(10);
        }
        let clip = Rect::new(2, 0, 2, 1);
        blit(&mut fb, &s, 2, 2, Blit { clip: Some(clip), remap: Some(&remap), mirrored: false });
        assert_eq!(row(&fb, 0), [0, 0, 12, 13, 0]);
        assert_eq!(row(&fb, 1), [0; 5]);
        blit(&mut fb, &s, -10, -10, Blit::default());
    }
}

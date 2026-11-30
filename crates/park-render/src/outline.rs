//! The facility footprint outline (`park-rendering.md` §10): a 1-px diamond in system
//! yellow around the footprint the hovered tile would get.

use park_platform::Framebuffer;

use crate::blit::Rect;
use crate::camera::{Camera, HALF_TILE_H, HALF_TILE_W};

/// Footprint outline colour: system yellow.
pub const OUTLINE_COLOUR: u8 = 251;

/// The four vertices (top, right, bottom, left) in framebuffer pixels.
pub fn vertices(camera: &Camera, tile: (i32, i32), footprint: u8) -> [(i32, i32); 4] {
    let n = i32::from(footprint.max(1));
    let (cx, cy) = (tile.0 - camera.origin.0, tile.1 - camera.origin.1);
    let left = HALF_TILE_W * (cx - cy - n);
    let right = left + 2 * HALF_TILE_W * n - 1;
    let top = HALF_TILE_H * (cx + cy - 2 * n + 1);
    let bottom = top + 2 * HALF_TILE_H * n - 1;
    // Integer halves, rounded toward zero as in C.
    let (mx, my) = (i32::midpoint(left, right), i32::midpoint(top, bottom));
    let (vx, vy) = (camera.viewport.x, camera.viewport.y);
    [(vx + mx, vy + top), (vx + right, vy + my), (vx + mx, vy + bottom), (vx + left, vy + my)]
}

/// Draws the outline, clipped to the viewport.
pub fn draw(fb: &mut Framebuffer, camera: &Camera, tile: (i32, i32), footprint: u8) {
    let clip = camera.viewport.intersect(Rect::of(fb));
    let v = vertices(camera, tile, footprint);
    for i in 0..4 {
        let (Some(&a), Some(&b)) = (v.get(i), v.get((i + 1) % 4)) else { continue };
        line(fb, clip, a, b, OUTLINE_COLOUR);
    }
}

/// A 1-px Bresenham line from `a` to `b`, both ends included.
pub fn line(fb: &mut Framebuffer, clip: Rect, a: (i32, i32), b: (i32, i32), colour: u8) {
    let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
    let (sx, sy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let (mut x, mut y, mut err) = (a.0, a.1, dx + dy);
    loop {
        if clip.contains(x, y) {
            fb.set(x, y, colour);
        }
        if (x, y) == b {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use park_platform::Size;

    use super::*;

    #[test]
    fn one_tile_outline_sits_on_the_diamond() {
        let cam = Camera::new((10, 10), Rect::new(0, 0, 640, 480));
        // Tile (12, 11): anchor (40, 84), so its diamond spans x 0…79, y 42…83.
        assert_eq!(cam.anchor(12, 11), (40, 84));
        assert_eq!(vertices(&cam, (12, 11), 1), [(39, 42), (79, 62), (39, 83), (0, 62)]);
    }

    #[test]
    fn footprint_grows_up_from_the_hovered_tile() {
        let cam = Camera::new((0, 0), Rect::new(100, 0, 540, 480));
        assert_eq!(cam.anchor(6, 4), (180, 231));
        let [top, right, bottom, left] = vertices(&cam, (6, 4), 2);
        // Bottom vertex just above and left of the hovered tile's anchor; 160 × 84 px.
        assert_eq!([top, right, bottom, left], [(179, 147), (259, 188), (179, 230), (100, 188)]);
        let lit = |fb: &Framebuffer| -> usize {
            fb.pixels().iter().map(|&p| usize::from(p == OUTLINE_COLOUR)).sum()
        };
        let mut fb = Framebuffer::new(Size::new(640, 480));
        draw(&mut fb, &cam, (6, 4), 2);
        assert_eq!(fb.get(top.0, top.1), Some(OUTLINE_COLOUR));
        assert_eq!(fb.get(left.0, left.1), Some(OUTLINE_COLOUR));
        // Edges of 81, 81, 80 and 80 pixels (the top vertex is left of centre), sharing their
        // vertices.
        let full = 81 + 81 + 80 + 80 - 4;
        assert_eq!(lit(&fb), full);
        // One column further left, the left vertex falls outside the viewport.
        let mut fb = Framebuffer::new(Size::new(640, 480));
        draw(&mut fb, &cam, (5, 4), 2);
        assert_eq!(fb.get(99, 188), Some(0));
        assert!(lit(&fb) < full);
    }
}

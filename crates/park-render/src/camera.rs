//! The view origin and the tile ↔ pixel mapping (`park-rendering.md` §2).

use crate::blit::Rect;

/// Where the park view sits in the framebuffer and which tile is at its top-left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Camera {
    /// The origin tile (*ox*, *oy*): its diamond's centre is on the viewport's top-left pixel.
    /// Scrolling moves it by whole tiles. It may lie off the map (limits are the shell's).
    pub origin: (i32, i32),
    /// The park view's area in the framebuffer. The original fills the window with it.
    pub viewport: Rect,
}

/// Tile steps on screen: +x is (+40, +21), +y is (−40, +21).
pub const HALF_TILE_W: i32 = 40;
pub const HALF_TILE_H: i32 = 21;

impl Camera {
    pub fn new(origin: (i32, i32), viewport: Rect) -> Self {
        Self { origin, viewport }
    }

    /// The framebuffer position of tile (`x`, `y`)'s anchor, the diamond's bottom vertex.
    /// Works for off-map positions too (the map edge).
    pub fn anchor(&self, x: i32, y: i32) -> (i32, i32) {
        let (cx, cy) = (x - self.origin.0, y - self.origin.1);
        (
            self.viewport.x + HALF_TILE_W * (cx - cy),
            self.viewport.y + HALF_TILE_H * (cx + cy + 1),
        )
    }

    /// The tile whose diamond contains framebuffer pixel (`fx`, `fy`), possibly off the map.
    /// Computed as the original does, in 16.16 fixed point with each quotient truncated.
    pub fn tile_at(&self, fx: i32, fy: i32) -> (i32, i32) {
        let (px, py) = (i64::from(fx - self.viewport.x), i64::from(fy - self.viewport.y));
        let qy = py * 65536 / 42;
        let qx = px * 65536 / 80;
        let round = |q: i64| i32::try_from((q + 32768).div_euclid(65536)).unwrap_or(0);
        (round(qx + qy) + self.origin.0, round(qy - qx) + self.origin.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_and_tile_at_agree() {
        let cam = Camera::new((10, 20), Rect::new(0, 0, 640, 480));
        assert_eq!(cam.anchor(10, 20), (0, 21));
        assert_eq!(cam.anchor(11, 20), (40, 42));
        assert_eq!(cam.anchor(10, 21), (-40, 42));
        assert_eq!(cam.tile_at(0, 0), (10, 20));
        for (x, y) in [(10, 20), (13, 22), (25, 18), (9, 30)] {
            let (ax, ay) = cam.anchor(x, y);
            // The diamond's centre is 21 px above the anchor.
            assert_eq!(cam.tile_at(ax, ay - 21), (x, y), "tile ({x}, {y})");
            assert_eq!(cam.tile_at(ax + 30, ay - 21), (x, y));
            assert_eq!(cam.tile_at(ax, ay - 2), (x, y));
        }
    }

    #[test]
    fn viewport_offset_shifts_both_ways() {
        let cam = Camera::new((0, 0), Rect::new(100, 50, 400, 300));
        assert_eq!(cam.anchor(0, 0), (100, 71));
        assert_eq!(cam.tile_at(100, 50), (0, 0));
    }
}

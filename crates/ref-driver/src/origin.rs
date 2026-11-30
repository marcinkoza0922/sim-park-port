//! Reading the park view's origin from the open park map: the map's magenta rectangle marks
//! the area in view, and its top-left corner gives the origin tile.
//!
//! The geometry is from `docs/research/behaviour/park-rendering.md` (overview map window), for
//! a 640×480 screen: the map image is *S* = 320 pixels square at (160, 55), and the
//! rectangle's top-left is at *S*/2 + (*ox* − *oy*) · *S*/(2*W*) across and
//! (*ox* + *oy*) · *S*/(2*H*) down from the image's corner, for a *W* × *H* tile park.

use crate::image::Rgb;

/// The rectangle's colour (palette 253).
pub const MAGENTA: [u8; 3] = [255, 0, 255];

/// The map image's top-left on screen and its size.
pub const MAP_LEFT: f64 = 160.0;
pub const MAP_TOP: f64 = 55.0;
pub const MAP_SIZE: f64 = 320.0;

/// Where the rectangle is searched: the map panel with room for a rectangle hanging over its
/// edges (it isn't clamped to the map).
const SEARCH: (usize, usize, usize, usize) = (100, 0, 540, 440);

/// The bounding box (left, top, right, bottom; inclusive) of the magenta pixels around the
/// map, or `None` if there are none (the map isn't open).
pub fn find_rect(img: &Rgb) -> Option<(usize, usize, usize, usize)> {
    let (x0, y0, x1, y1) = SEARCH;
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for y in y0..=y1.min(img.height.saturating_sub(1)) {
        for x in x0..=x1.min(img.width.saturating_sub(1)) {
            if img.get(x, y) == Some(MAGENTA) {
                found = Some(match found {
                    None => (x, y, x, y),
                    Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
                });
            }
        }
    }
    found
}

/// The view origin (*ox*, *oy*) for a rectangle whose top-left is at screen (`x`, `y`), in a
/// park of `size` × `size` tiles, as read without rounding.
pub fn origin(x: usize, y: usize, size: u16) -> (f64, f64) {
    let (diff, sum) = diff_sum(x, y, size);
    (f64::midpoint(sum, diff), (sum - diff) / 2.0)
}

/// *ox* − *oy* and *ox* + *oy* as read from the rectangle's corner, unrounded.
fn diff_sum(x: usize, y: usize, size: u16) -> (f64, f64) {
    let per = MAP_SIZE / (2.0 * f64::from(size));
    ((x as f64 - MAP_LEFT - MAP_SIZE / 2.0) / per, (y as f64 - MAP_TOP) / per)
}

/// The origin tile for a rectangle at (`x`, `y`). The map draws the corner at a fractional
/// position rounded down to a pixel (1.25 pixels per step on a 128-tile park), so *ox* − *oy*
/// and *ox* + *oy* are the next whole numbers up from the pixel's reading. `None` when those
/// two disagree in parity, which no whole origin gives: the reading is then off by one.
pub fn origin_tile(x: usize, y: usize, size: u16) -> Option<(i32, i32)> {
    let (diff, sum) = diff_sum(x, y, size);
    #[expect(clippy::cast_possible_truncation, reason = "whole numbers well inside i32")]
    let (diff, sum) = ((diff - 1e-6).ceil() as i32, (sum - 1e-6).ceil() as i32);
    ((diff + sum) % 2 == 0).then_some((i32::midpoint(sum, diff), (sum - diff) / 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_and_origin() {
        let mut img = Rgb::filled(640, 480, [10, 20, 30]);
        assert_eq!(find_rect(&img), None);
        // A 20×10 outline with its top-left at (330, 80).
        for x in 330..350 {
            img.set(x, 80, MAGENTA);
            img.set(x, 89, MAGENTA);
        }
        for y in 80..90 {
            img.set(330, y, MAGENTA);
            img.set(349, y, MAGENTA);
        }
        // A magenta card frame in the card strip is outside the search area.
        img.set(70, 420, MAGENTA);
        assert_eq!(find_rect(&img), Some((330, 80, 349, 89)));
        // 128-tile park: (330 − 320) / 1.25 = 8 = ox − oy, (80 − 55) / 1.25 = 20 = ox + oy.
        assert_eq!(origin(330, 80, 128), (14.0, 6.0));
        assert_eq!(origin(320, 55, 128), (0.0, 0.0));
    }

    #[test]
    fn whole_tiles_from_rounded_down_pixels() {
        // Seen in the game: (336, 111) after a new park, (336, 91) after 8 steps up (−1, −1)
        // and (356, 91) after 8 more right (+1, −1).
        assert_eq!(origin_tile(336, 111, 128), Some((29, 16)));
        assert_eq!(origin_tile(336, 91, 128), Some((21, 8)));
        assert_eq!(origin_tile(356, 91, 128), Some((29, 0)));
        assert_eq!(origin_tile(320, 55, 128), Some((0, 0)));
        // Every whole origin reads back from its rounded-down corner.
        for ox in -10..60 {
            for oy in -10..60 {
                let x = (320.0 + 1.25 * f64::from(ox - oy)).floor();
                let y = (55.0 + 1.25 * f64::from(ox + oy)).floor();
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "on screen"
                )]
                let (x, y) = (x as usize, y as usize);
                assert_eq!(origin_tile(x, y, 128), Some((ox, oy)), "({ox}, {oy})");
            }
        }
    }
}

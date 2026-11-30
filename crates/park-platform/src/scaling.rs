//! Integer scaling with letterboxing, and mapping window positions back to the framebuffer.
//!
//! Everything here works in physical pixels of the target (window surface or offscreen
//! image). The GPU shader and the CPU reference both use [`Viewport::source_pixel`]'s rule,
//! so their output matches pixel for pixel.

use crate::framebuffer::Size;

/// A position in framebuffer pixels. May lie outside the framebuffer (see
/// [`Viewport::to_logical`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Where the scaled framebuffer sits in the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    /// Framebuffer size.
    pub source: Size,
    /// Target size.
    pub target: Size,
    /// Each framebuffer pixel covers `scale` × `scale` target pixels; at least 1.
    pub scale: u32,
    /// Target position of the framebuffer's top-left corner. Negative when the target is
    /// smaller than the framebuffer at scale 1, which crops the image evenly on both sides.
    pub x: i32,
    pub y: i32,
}

impl Viewport {
    /// The largest integer scale at which `source` fits in `target` (at least 1), centred.
    pub fn fit(source: Size, target: Size) -> Self {
        let fit = |s: u32, t: u32| t.checked_div(s).unwrap_or(1);
        let scale = fit(source.width, target.width).min(fit(source.height, target.height));
        Self::with_scale(source, target, scale)
    }

    /// `source` at a fixed `scale` (at least 1), centred in `target`.
    pub fn with_scale(source: Size, target: Size, scale: u32) -> Self {
        let scale = scale.max(1);
        let offset = |s: u32, t: u32| {
            let spare = i64::from(t) - i64::from(s) * i64::from(scale);
            i32::try_from(spare.div_euclid(2)).unwrap_or(i32::MIN)
        };
        Self {
            source,
            target,
            scale,
            x: offset(source.width, target.width),
            y: offset(source.height, target.height),
        }
    }

    /// Size of the scaled image in target pixels.
    pub fn image_size(&self) -> Size {
        Size::new(
            self.source.width.saturating_mul(self.scale),
            self.source.height.saturating_mul(self.scale),
        )
    }

    /// The framebuffer pixel shown at target pixel (`tx`, `ty`), or `None` in the border.
    pub fn source_pixel(&self, tx: u32, ty: u32) -> Option<(u32, u32)> {
        let axis = |t: u32, offset: i32, len: u32| {
            let rel = i64::from(t) - i64::from(offset);
            let s = rel.div_euclid(i64::from(self.scale));
            u32::try_from(s).ok().filter(|&s| rel >= 0 && s < len)
        };
        Some((axis(tx, self.x, self.source.width)?, axis(ty, self.y, self.source.height)?))
    }

    /// Maps a target position (e.g. the cursor, in physical pixels) to framebuffer pixels.
    /// The result can lie outside the framebuffer: in the border, or while dragging past
    /// the window's edge. Check with [`Viewport::contains`] or use [`Viewport::clamp`].
    pub fn to_logical(&self, px: f64, py: f64) -> Point {
        let axis = |p: f64, offset: i32| {
            let v = ((p - f64::from(offset)) / f64::from(self.scale)).floor();
            // Saturating float-to-int conversion; NaN becomes 0.
            #[expect(clippy::cast_possible_truncation, reason = "saturating by definition")]
            let v = v as i32;
            v
        };
        Point::new(axis(px, self.x), axis(py, self.y))
    }

    /// Whether `p` is inside the framebuffer.
    pub fn contains(&self, p: Point) -> bool {
        u32::try_from(p.x).is_ok_and(|x| x < self.source.width)
            && u32::try_from(p.y).is_ok_and(|y| y < self.source.height)
    }

    /// `p` moved to the nearest framebuffer pixel.
    pub fn clamp(&self, p: Point) -> Point {
        let max = |len: u32| i32::try_from(len.saturating_sub(1)).unwrap_or(i32::MAX);
        Point::new(p.x.clamp(0, max(self.source.width)), p.y.clamp(0, max(self.source.height)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FB: Size = Size::DEFAULT;

    #[test]
    fn exact_multiple_has_no_border() {
        let v = Viewport::fit(FB, Size::new(1280, 960));
        assert_eq!((v.scale, v.x, v.y), (2, 0, 0));
    }

    #[test]
    fn widescreen_letterboxes_left_and_right() {
        let v = Viewport::fit(FB, Size::new(1920, 1080));
        // 1080 / 480 = 2.25 -> 2; image 1280 × 960.
        assert_eq!((v.scale, v.x, v.y), (2, 320, 60));
        assert_eq!(v.image_size(), Size::new(1280, 960));
    }

    #[test]
    fn odd_spare_space_rounds_down() {
        let v = Viewport::fit(Size::new(2, 2), Size::new(5, 7));
        assert_eq!((v.scale, v.x, v.y), (2, 0, 1));
    }

    #[test]
    fn small_target_crops_at_scale_one() {
        let v = Viewport::fit(FB, Size::new(600, 400));
        assert_eq!((v.scale, v.x, v.y), (1, -20, -40));
        assert_eq!(v.source_pixel(0, 0), Some((20, 40)));
        let zero = Viewport::fit(FB, Size::new(0, 0));
        assert_eq!(zero.scale, 1);
        assert_eq!(Viewport::fit(Size::new(0, 0), Size::new(10, 10)).scale, 1);
    }

    #[test]
    fn source_pixel_covers_scale_squares_and_border() {
        let v = Viewport::fit(Size::new(2, 1), Size::new(8, 5));
        // min(8 / 2, 5 / 1) = 4: image 8 × 4, one spare row, offset rounds down to 0.
        assert_eq!((v.scale, v.x, v.y), (4, 0, 0));
        assert_eq!(v.source_pixel(3, 3), Some((0, 0)));
        assert_eq!(v.source_pixel(4, 0), Some((1, 0)));
        assert_eq!(v.source_pixel(0, 4), None);
        let boxed = Viewport::with_scale(Size::new(2, 1), Size::new(8, 5), 2);
        assert_eq!((boxed.x, boxed.y), (2, 1));
        assert_eq!(boxed.source_pixel(1, 1), None);
        assert_eq!(boxed.source_pixel(2, 1), Some((0, 0)));
        assert_eq!(boxed.source_pixel(5, 2), Some((1, 0)));
        assert_eq!(boxed.source_pixel(6, 1), None);
        assert_eq!(boxed.source_pixel(2, 3), None);
    }

    #[test]
    fn cursor_maps_back_to_logical_pixels() {
        let v = Viewport::fit(FB, Size::new(1920, 1080)); // scale 2 at (320, 60)
        assert_eq!(v.to_logical(320.0, 60.0), Point::new(0, 0));
        assert_eq!(v.to_logical(321.9, 61.9), Point::new(0, 0));
        assert_eq!(v.to_logical(322.0, 62.0), Point::new(1, 1));
        assert_eq!(v.to_logical(1599.5, 1019.5), Point::new(639, 479));
        let outside = v.to_logical(10.0, 1070.0);
        assert_eq!(outside, Point::new(-155, 505));
        assert!(!v.contains(outside));
        assert_eq!(v.clamp(outside), Point::new(0, 479));
        assert!(v.contains(Point::new(639, 0)));
        assert!(!v.contains(Point::new(640, 0)));
        assert_eq!(v.to_logical(f64::NAN, -1e300), Point::new(0, i32::MIN));
    }

    #[test]
    fn mapping_agrees_with_source_pixel() {
        let v = Viewport::fit(Size::new(7, 5), Size::new(31, 23));
        for ty in 0..23 {
            for tx in 0..31 {
                let p = v.to_logical(f64::from(tx) + 0.5, f64::from(ty) + 0.5);
                let expected = v
                    .contains(p)
                    .then(|| (u32::try_from(p.x).unwrap(), u32::try_from(p.y).unwrap()));
                assert_eq!(v.source_pixel(tx, ty), expected, "({tx}, {ty})");
            }
        }
    }
}

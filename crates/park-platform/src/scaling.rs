//! Framebuffer scaling with letterboxing, and mapping window positions back to the framebuffer.
//!
//! Everything here works in physical pixels of the target (window surface or offscreen
//! image). The GPU shader, the CPU reference, and [`Viewport::to_logical`] all follow
//! [`Viewport::source_pixel`]'s exact integer rule, so their output matches pixel for pixel.

use crate::framebuffer::Size;

/// How the framebuffer is scaled into the presentation target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScalingMode {
    /// Largest integer multiple that fits (at least 1×), centred with letterboxing (or evenly
    /// cropped at 1× if the target is smaller than the framebuffer). Keeps every pixel
    /// strictly square.
    #[default]
    Integer,
    /// Aspect-preserving nearest-neighbour fit: scales the framebuffer to fill as much of the
    /// target as possible (width-bound or height-bound), centred with letterboxing.
    Fit,
}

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
    /// Integer scale factor (at least 1). In [`ScalingMode::Integer`] each framebuffer pixel
    /// covers `scale` × `scale` target pixels; in [`ScalingMode::Fit`] this is the integer
    /// floor of the scale (at least 1) and [`Self::dest_size`] holds the exact drawn rectangle.
    pub scale: u32,
    /// Exact size of the drawn framebuffer rectangle in target pixels.
    pub dest_size: Size,
    /// Target position of the framebuffer's top-left corner. Negative when the target is
    /// smaller than the framebuffer at scale 1, which crops the image evenly on both sides.
    pub x: i32,
    pub y: i32,
}

impl Viewport {
    /// The largest integer scale at which `source` fits in `target` (at least 1), centred.
    /// Equivalent to [`Self::fit_with`] with [`ScalingMode::Integer`].
    pub fn fit(source: Size, target: Size) -> Self {
        Self::fit_with(source, target, ScalingMode::Integer)
    }

    /// Scales `source` into `target` according to `mode`, centred with letterboxing.
    pub fn fit_with(source: Size, target: Size, mode: ScalingMode) -> Self {
        match mode {
            ScalingMode::Integer => {
                let fit = |s: u32, t: u32| t.checked_div(s).unwrap_or(1);
                let scale = fit(source.width, target.width).min(fit(source.height, target.height));
                Self::with_scale(source, target, scale)
            }
            ScalingMode::Fit => Self::fit_aspect(source, target),
        }
    }

    /// `source` at a fixed integer `scale` (at least 1), centred in `target`.
    pub fn with_scale(source: Size, target: Size, scale: u32) -> Self {
        let scale = scale.max(1);
        let dest_size =
            Size::new(source.width.saturating_mul(scale), source.height.saturating_mul(scale));
        Self {
            source,
            target,
            scale,
            dest_size,
            x: center_offset(dest_size.width, target.width),
            y: center_offset(dest_size.height, target.height),
        }
    }

    fn fit_aspect(source: Size, target: Size) -> Self {
        if source.is_empty() || target.is_empty() {
            return Self {
                source,
                target,
                scale: 1,
                dest_size: Size::new(0, 0),
                x: center_offset(0, target.width),
                y: center_offset(0, target.height),
            };
        }
        let sw = u64::from(source.width);
        let sh = u64::from(source.height);
        let tw = u64::from(target.width);
        let th = u64::from(target.height);
        // Compare target aspect (tw/th) vs source aspect (sw/sh) via cross-multiplication.
        let (dest_w, dest_h) = if tw * sh <= th * sw {
            // Width-bound (or exact aspect match).
            let h = ((tw * sh) + sw / 2) / sw;
            let h = u32::try_from(h).unwrap_or(target.height).clamp(1, target.height);
            (target.width, h)
        } else {
            // Height-bound.
            let w = ((th * sw) + sh / 2) / sh;
            let w = u32::try_from(w).unwrap_or(target.width).clamp(1, target.width);
            (w, target.height)
        };
        let dest_size = Size::new(dest_w, dest_h);
        let scale = (dest_w / source.width).min(dest_h / source.height).max(1);
        Self {
            source,
            target,
            scale,
            dest_size,
            x: center_offset(dest_size.width, target.width),
            y: center_offset(dest_size.height, target.height),
        }
    }

    /// Size of the scaled image in target pixels.
    pub fn image_size(&self) -> Size {
        self.dest_size
    }

    /// The framebuffer pixel shown at target pixel (`tx`, `ty`), or `None` in the border.
    ///
    /// Uses exact integer scaling `(tx - x) * source.width / dest_size.width`, which reduces
    /// to `(tx - x) / scale` in [`ScalingMode::Integer`] and matches the GPU shader bit for bit.
    pub fn source_pixel(&self, tx: u32, ty: u32) -> Option<(u32, u32)> {
        let axis = |t: u32, offset: i32, src_len: u32, dest_len: u32| -> Option<u32> {
            if src_len == 0 || dest_len == 0 {
                return None;
            }
            let rel = i64::from(t) - i64::from(offset);
            if rel < 0 || rel >= i64::from(dest_len) {
                return None;
            }
            let s = (u64::try_from(rel).ok()? * u64::from(src_len)) / u64::from(dest_len);
            u32::try_from(s).ok().filter(|&s| s < src_len)
        };
        Some((
            axis(tx, self.x, self.source.width, self.dest_size.width)?,
            axis(ty, self.y, self.source.height, self.dest_size.height)?,
        ))
    }

    /// Maps a target position (e.g. the cursor, in physical pixels) to framebuffer pixels.
    /// The result can lie outside the framebuffer: in the border, or while dragging past
    /// the window's edge. Check with [`Viewport::contains`] or use [`Viewport::clamp`].
    pub fn to_logical(&self, px: f64, py: f64) -> Point {
        let axis = |p: f64, offset: i32, src_len: u32, dest_len: u32| -> i32 {
            if p.is_nan() {
                return 0;
            }
            if src_len == 0 || dest_len == 0 {
                return -1;
            }
            let rel_f = p.floor() - f64::from(offset);
            if !rel_f.is_finite() {
                return if rel_f.is_sign_negative() { i32::MIN } else { i32::MAX };
            }
            if (-1e12..=1e12).contains(&rel_f) {
                #[expect(clippy::cast_possible_truncation, reason = "bounded exact integer")]
                let rel = rel_f as i64;
                let num = i128::from(rel) * i128::from(src_len);
                let q = num.div_euclid(i128::from(dest_len));
                i32::try_from(q).unwrap_or(if q < 0 { i32::MIN } else { i32::MAX })
            } else {
                let v = (rel_f * f64::from(src_len) / f64::from(dest_len)).floor();
                #[expect(clippy::cast_possible_truncation, reason = "saturating by definition")]
                let v = v as i32;
                v
            }
        };
        Point::new(
            axis(px, self.x, self.source.width, self.dest_size.width),
            axis(py, self.y, self.source.height, self.dest_size.height),
        )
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

fn center_offset(dest: u32, target: u32) -> i32 {
    let spare = i64::from(target) - i64::from(dest);
    i32::try_from(spare.div_euclid(2)).unwrap_or(i32::MIN)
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
        let cases = [
            (Size::new(7, 5), Size::new(31, 23), ScalingMode::Integer),
            (Size::new(7, 5), Size::new(31, 23), ScalingMode::Fit),
            (Size::new(11, 7), Size::new(19, 29), ScalingMode::Fit),
            (Size::new(19, 13), Size::new(11, 7), ScalingMode::Fit), // downscale
            (Size::new(19, 13), Size::new(11, 7), ScalingMode::Integer), // cropped
        ];
        for (source, target, mode) in cases {
            let v = Viewport::fit_with(source, target, mode);
            for ty in 0..target.height {
                for tx in 0..target.width {
                    for sub in [0.0, 0.5, 0.99] {
                        let p = v.to_logical(f64::from(tx) + sub, f64::from(ty) + sub);
                        let expected = v
                            .contains(p)
                            .then(|| (u32::try_from(p.x).unwrap(), u32::try_from(p.y).unwrap()));
                        assert_eq!(
                            v.source_pixel(tx, ty),
                            expected,
                            "{mode:?} {source:?} in {target:?} at ({tx}+{sub}, {ty}+{sub})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn fit_mode_common_displays() {
        // 1366×768 (16:9 laptop): height-bound, 1024×768 with 171px pillarboxes.
        let laptop = Viewport::fit_with(FB, Size::new(1366, 768), ScalingMode::Fit);
        assert_eq!(laptop.dest_size, Size::new(1024, 768));
        assert_eq!(laptop.image_size(), Size::new(1024, 768));
        assert_eq!((laptop.x, laptop.y), (171, 0));
        assert_eq!(laptop.source_pixel(170, 0), None);
        assert_eq!(laptop.source_pixel(171, 0), Some((0, 0)));
        assert_eq!(laptop.source_pixel(171 + 1023, 767), Some((639, 479)));
        assert_eq!(laptop.source_pixel(171 + 1024, 0), None);

        // 1920×1080 (16:9 desktop): height-bound, 1440×1080 with 240px pillarboxes.
        let fhd = Viewport::fit_with(FB, Size::new(1920, 1080), ScalingMode::Fit);
        assert_eq!(fhd.dest_size, Size::new(1440, 1080));
        assert_eq!((fhd.x, fhd.y), (240, 0));

        // 1080×2400 (portrait phone): width-bound, 1080×810 centred vertically.
        let phone = Viewport::fit_with(FB, Size::new(1080, 2400), ScalingMode::Fit);
        assert_eq!(phone.dest_size, Size::new(1080, 810));
        assert_eq!((phone.x, phone.y), (0, 795));
        assert_eq!(phone.source_pixel(0, 794), None);
        assert_eq!(phone.source_pixel(0, 795), Some((0, 0)));
        assert_eq!(phone.source_pixel(1079, 795 + 809), Some((639, 479)));
        assert_eq!(phone.source_pixel(0, 795 + 810), None);

        // 800×600 (exact 4:3, non-integer 1.25×): fills completely, zero border.
        let svga = Viewport::fit_with(FB, Size::new(800, 600), ScalingMode::Fit);
        assert_eq!(svga.dest_size, Size::new(800, 600));
        assert_eq!((svga.x, svga.y), (0, 0));
        assert_eq!(svga.source_pixel(0, 0), Some((0, 0)));
        assert_eq!(svga.source_pixel(799, 599), Some((639, 479)));
    }

    #[test]
    fn fit_mode_handles_small_odd_and_empty_sizes() {
        // Downscaling: 640×480 into 300×200 -> height-bound, 267×200, x = 16.
        let small = Viewport::fit_with(FB, Size::new(300, 200), ScalingMode::Fit);
        assert_eq!(small.dest_size, Size::new(267, 200));
        assert_eq!((small.x, small.y), (16, 0));
        assert_eq!(small.source_pixel(16, 0), Some((0, 0)));
        assert_eq!(small.source_pixel(16 + 266, 199), Some((637, 477)));
        assert_eq!(small.source_pixel(16 + 267, 0), None);

        // Extreme aspect ratio clamps dest dimension to at least 1.
        let thin = Viewport::fit_with(Size::new(1000, 1), Size::new(1, 1000), ScalingMode::Fit);
        assert_eq!(thin.dest_size, Size::new(1, 1));
        assert!(thin.source_pixel(0, u32::try_from(thin.y).unwrap()).is_some());

        // Empty source or target yields empty dest and never divides by zero.
        let empty_t = Viewport::fit_with(FB, Size::new(0, 0), ScalingMode::Fit);
        assert_eq!(empty_t.dest_size, Size::new(0, 0));
        assert_eq!(empty_t.source_pixel(0, 0), None);
        assert!(!empty_t.contains(empty_t.to_logical(0.0, 0.0)));

        let empty_s = Viewport::fit_with(Size::new(0, 0), Size::new(10, 10), ScalingMode::Fit);
        assert_eq!(empty_s.dest_size, Size::new(0, 0));
        assert_eq!(empty_s.source_pixel(5, 5), None);
    }
}

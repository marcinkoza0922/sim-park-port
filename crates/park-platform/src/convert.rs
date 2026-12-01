//! CPU reference for the presentation pipeline: indexed pixels plus palette to RGBA, scaled
//! and letterboxed exactly as the GPU shader does it. Tests compare GPU output with this, and
//! the headless screenshot falls back to it when no GPU adapter exists.

use crate::framebuffer::{Framebuffer, Palette, Size, to_usize};
use crate::scaling::Viewport;

/// Row-major RGBA8 of the framebuffer at its own size.
pub fn to_rgba(fb: &Framebuffer, palette: &Palette) -> Vec<u8> {
    let lut = palette.to_rgba();
    let (lut, _) = lut.as_chunks::<4>();
    fb.pixels().iter().flat_map(|&i| lut.get(usize::from(i)).copied().unwrap_or_default()).collect()
}

/// Row-major RGBA8 of a `viewport.target`-sized image: the framebuffer scaled into
/// `viewport.dest_size` at (`viewport.x`, `viewport.y`), `border` everywhere else.
pub fn render(
    fb: &Framebuffer,
    palette: &Palette,
    viewport: &Viewport,
    border: [u8; 3],
) -> Vec<u8> {
    let Size { width, height } = viewport.target;
    let lut = palette.to_rgba();
    let (lut, _) = lut.as_chunks::<4>();
    let border = [border[0], border[1], border[2], 255];
    let stride = to_usize(fb.width());
    let mut out = Vec::with_capacity(viewport.target.area() * 4);
    for ty in 0..height {
        for tx in 0..width {
            let rgba = viewport
                .source_pixel(tx, ty)
                .and_then(|(sx, sy)| fb.pixels().get(to_usize(sy) * stride + to_usize(sx)))
                .and_then(|&i| lut.get(usize::from(i)).copied())
                .unwrap_or(border);
            out.extend_from_slice(&rgba);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Framebuffer, Palette) {
        let fb = Framebuffer::from_pixels(Size::new(2, 2), vec![0, 1, 2, 255]).unwrap();
        let mut palette = Palette::grey_ramp();
        palette.set(1, [10, 20, 30]);
        palette.set(2, [40, 50, 60]);
        (fb, palette)
    }

    #[test]
    fn converts_through_the_palette() {
        let (fb, palette) = sample();
        assert_eq!(
            to_rgba(&fb, &palette),
            [0, 0, 0, 255, 10, 20, 30, 255, 40, 50, 60, 255, 255, 255, 255, 255]
        );
    }

    #[test]
    fn scales_and_letterboxes() {
        let (fb, palette) = sample();
        let v = Viewport::with_scale(fb.size(), Size::new(6, 4), 2);
        let out = render(&fb, &palette, &v, [9, 9, 9]);
        let px = |x: usize, y: usize| <[u8; 4]>::try_from(&out[(y * 6 + x) * 4..][..4]).unwrap();
        assert_eq!(out.len(), 6 * 4 * 4);
        assert_eq!(px(0, 0), [9, 9, 9, 255]);
        assert_eq!(px(1, 0), [0, 0, 0, 255]);
        assert_eq!(px(2, 1), [0, 0, 0, 255]);
        assert_eq!(px(3, 1), [10, 20, 30, 255]);
        assert_eq!(px(4, 3), [255, 255, 255, 255]);
        assert_eq!(px(5, 3), [9, 9, 9, 255]);
    }

    #[test]
    fn identity_scale_matches_to_rgba() {
        let (fb, palette) = sample();
        let v = Viewport::fit(fb.size(), fb.size());
        assert_eq!(render(&fb, &palette, &v, [0; 3]), to_rgba(&fb, &palette));
    }

    #[test]
    fn fit_mode_scales_non_integer_and_letterboxes() {
        use crate::scaling::ScalingMode;

        let (fb, palette) = sample();
        // 2×2 in 5×3 -> height-bound: 3×3 at x = 1, y = 0.
        let v = Viewport::fit_with(fb.size(), Size::new(5, 3), ScalingMode::Fit);
        assert_eq!(v.dest_size, Size::new(3, 3));
        assert_eq!((v.x, v.y), (1, 0));
        let out = render(&fb, &palette, &v, [7, 8, 9]);
        let px = |x: usize, y: usize| <[u8; 4]>::try_from(&out[(y * 5 + x) * 4..][..4]).unwrap();
        assert_eq!(px(0, 0), [7, 8, 9, 255]); // left border
        assert_eq!(px(4, 2), [7, 8, 9, 255]); // right border
        assert_eq!(px(1, 0), [0, 0, 0, 255]); // rel (0, 0) -> src (0, 0)
        assert_eq!(px(2, 0), [0, 0, 0, 255]); // rel (1, 0) -> 1*2/3 = 0 -> src (0, 0)
        assert_eq!(px(3, 0), [10, 20, 30, 255]); // rel (2, 0) -> 2*2/3 = 1 -> src (1, 0)
        assert_eq!(px(3, 2), [255, 255, 255, 255]); // rel (2, 2) -> src (1, 1)
    }
}

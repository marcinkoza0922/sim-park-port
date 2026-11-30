//! The 8-bit indexed framebuffer and the 256-colour palette the game draws with.

/// Width of the original game's screen.
pub const DEFAULT_WIDTH: u32 = 640;
/// Height of the original game's screen.
pub const DEFAULT_HEIGHT: u32 = 480;

/// A width and height in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    /// The original game's 640 × 480.
    pub const DEFAULT: Self = Self::new(DEFAULT_WIDTH, DEFAULT_HEIGHT);

    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Number of pixels.
    pub fn area(self) -> usize {
        to_usize(self.width) * to_usize(self.height)
    }

    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

impl Default for Size {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Converts a pixel count or coordinate; `u32` always fits in `usize` on the 64-bit targets.
pub(crate) fn to_usize(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// Row-major palette indices, one byte per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Framebuffer {
    size: Size,
    pixels: Vec<u8>,
}

impl Framebuffer {
    /// A framebuffer filled with index 0.
    pub fn new(size: Size) -> Self {
        Self { size, pixels: vec![0; size.area()] }
    }

    /// Wraps existing pixels; `None` if their number doesn't match `size`.
    pub fn from_pixels(size: Size, pixels: Vec<u8>) -> Option<Self> {
        (pixels.len() == size.area()).then_some(Self { size, pixels })
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn width(&self) -> u32 {
        self.size.width
    }

    pub fn height(&self) -> u32 {
        self.size.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// Changes the size (e.g. a larger park view when the window grows). The contents are
    /// cleared to index 0 if the size changes.
    pub fn resize(&mut self, size: Size) {
        if size != self.size {
            self.size = size;
            self.pixels = vec![0; size.area()];
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let x = u32::try_from(x).ok().filter(|&x| x < self.size.width)?;
        let y = u32::try_from(y).ok().filter(|&y| y < self.size.height)?;
        Some(to_usize(y) * to_usize(self.size.width) + to_usize(x))
    }

    /// The index at (`x`, `y`), or `None` outside the framebuffer.
    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        self.index(x, y).and_then(|i| self.pixels.get(i).copied())
    }

    /// Sets one pixel; coordinates outside the framebuffer are ignored.
    pub fn set(&mut self, x: i32, y: i32, color: u8) {
        if let Some(p) = self.index(x, y).and_then(|i| self.pixels.get_mut(i)) {
            *p = color;
        }
    }

    pub fn fill(&mut self, color: u8) {
        self.pixels.fill(color);
    }

    /// Fills a rectangle, clipped to the framebuffer.
    pub fn fill_rect(&mut self, x: i32, y: i32, width: u32, height: u32, color: u8) {
        let clip = |start: i32, len: u32, max: u32| {
            let end = i64::from(start) + i64::from(len);
            let lo = i64::from(start).clamp(0, i64::from(max));
            let hi = end.clamp(0, i64::from(max));
            (usize::try_from(lo).unwrap_or(0), usize::try_from(hi).unwrap_or(0))
        };
        let (x0, x1) = clip(x, width, self.size.width);
        let (y0, y1) = clip(y, height, self.size.height);
        let stride = to_usize(self.size.width);
        for row in y0..y1 {
            if let Some(span) = self.pixels.get_mut(row * stride + x0..row * stride + x1) {
                span.fill(color);
            }
        }
    }

    /// One row of pixels, or `None` outside the framebuffer.
    pub fn row_mut(&mut self, y: u32) -> Option<&mut [u8]> {
        let stride = to_usize(self.size.width);
        let start = to_usize(y).checked_mul(stride)?;
        self.pixels.get_mut(start..start + stride)
    }
}

/// 256 RGB colours. The palette can change every frame (colour cycling, fades).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    colors: [[u8; 3]; 256],
}

impl Palette {
    pub const fn new(colors: [[u8; 3]; 256]) -> Self {
        Self { colors }
    }

    /// Index *i* is grey level *i*; a neutral default before the game sets its own.
    pub fn grey_ramp() -> Self {
        let mut colors = [[0; 3]; 256];
        for (level, color) in (0..=u8::MAX).zip(colors.iter_mut()) {
            *color = [level; 3];
        }
        Self { colors }
    }

    pub fn colors(&self) -> &[[u8; 3]; 256] {
        &self.colors
    }

    pub fn colors_mut(&mut self) -> &mut [[u8; 3]; 256] {
        &mut self.colors
    }

    pub fn color(&self, index: u8) -> [u8; 3] {
        self.colors.get(usize::from(index)).copied().unwrap_or_default()
    }

    pub fn set(&mut self, index: u8, rgb: [u8; 3]) {
        if let Some(c) = self.colors.get_mut(usize::from(index)) {
            *c = rgb;
        }
    }

    /// RGBA8 bytes (alpha 255), the layout of the palette texture.
    pub fn to_rgba(&self) -> [u8; 1024] {
        let mut out = [255; 1024];
        for (dst, src) in out.as_chunks_mut::<4>().0.iter_mut().zip(&self.colors) {
            dst[..3].copy_from_slice(src);
        }
        out
    }

    /// The index whose colour is closest to `rgb` (squared distance; lowest index on ties).
    pub fn nearest(&self, rgb: [u8; 3]) -> u8 {
        let distance = |c: &[u8; 3]| {
            c.iter().zip(rgb).map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2)).sum::<i32>()
        };
        (0..=u8::MAX).zip(&self.colors).min_by_key(|(_, c)| distance(c)).map_or(0, |(i, _)| i)
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::grey_ramp()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_clips_at_every_edge() {
        let mut fb = Framebuffer::new(Size::new(4, 3));
        fb.fill_rect(-1, -1, 3, 2, 7);
        fb.fill_rect(3, 2, 10, 10, 9);
        fb.fill_rect(i32::MAX, 0, u32::MAX, 1, 5);
        assert_eq!(fb.pixels(), [7, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9]);
    }

    #[test]
    fn set_and_get_ignore_out_of_bounds() {
        let mut fb = Framebuffer::new(Size::new(2, 2));
        fb.set(1, 1, 3);
        fb.set(2, 0, 4);
        fb.set(-1, 0, 4);
        assert_eq!(fb.get(1, 1), Some(3));
        assert_eq!(fb.get(2, 0), None);
        assert_eq!(fb.pixels(), [0, 0, 0, 3]);
    }

    #[test]
    fn resize_clears_only_on_change() {
        let mut fb = Framebuffer::new(Size::new(2, 1));
        fb.fill(1);
        fb.resize(Size::new(2, 1));
        assert_eq!(fb.pixels(), [1, 1]);
        fb.resize(Size::new(3, 1));
        assert_eq!(fb.pixels(), [0, 0, 0]);
    }

    #[test]
    fn palette_rgba_and_nearest() {
        let mut p = Palette::grey_ramp();
        p.set(3, [250, 0, 0]);
        let rgba = p.to_rgba();
        assert_eq!(&rgba[12..16], &[250, 0, 0, 255]);
        assert_eq!(&rgba[1020..], &[255, 255, 255, 255]);
        assert_eq!(p.nearest([255, 10, 10]), 3);
        assert_eq!(p.nearest([100, 100, 101]), 100);
    }
}

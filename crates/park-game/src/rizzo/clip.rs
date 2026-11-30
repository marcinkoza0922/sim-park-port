//! Rizzo's videos (`rizzo.md` "Videos"): decoded once, every frame mapped onto the game's
//! palette, drawn over the screen with palette entry 253 (the magenta key) transparent.

use std::path::Path;

use park_platform::Framebuffer;
use park_smacker::Smacker;

/// Pixels that land on this game palette entry are not drawn.
pub const TRANSPARENT: u8 = 253;

/// One video, every frame already in game palette indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    pub width: usize,
    pub height: usize,
    /// Milliseconds per frame, from the file.
    pub frame_ms: u64,
    pub frames: Vec<Vec<u8>>,
}

/// The game palette entry nearest to `rgb` (squared distance; the lowest index on a tie).
fn nearest(palette: &[[u8; 3]; 256], rgb: [u8; 3]) -> u8 {
    let d = |c: &[u8; 3]| {
        c.iter().zip(rgb).map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2)).sum::<i32>()
    };
    let best = palette.iter().enumerate().min_by_key(|&(i, c)| (d(c), i)).map_or(0, |(i, _)| i);
    u8::try_from(best).unwrap_or(0)
}

impl Clip {
    /// Decodes `path`; `None` if it is missing or unreadable.
    pub fn load(path: &Path, palette: &[[u8; 3]; 256]) -> Option<Self> {
        let bytes = std::fs::read(path)
            .inspect_err(|e| log::warn!("video {}: {e}", path.display()))
            .ok()?;
        Self::decode(bytes, palette)
    }

    /// Decodes a Smacker file's bytes, mapping each frame's palette onto `palette`.
    pub fn decode(bytes: Vec<u8>, palette: &[[u8; 3]; 256]) -> Option<Self> {
        let mut smk = Smacker::new(bytes).inspect_err(|e| log::warn!("video: {e}")).ok()?;
        let header = smk.header();
        let frame_ms = u64::try_from(header.frame_duration().as_millis()).unwrap_or(100).max(1);
        let width = usize::try_from(header.width).ok()?;
        let height = usize::try_from(header.height).ok()?;
        let mut map = [0u8; 256];
        let mut mapped_from: Option<[[u8; 3]; 256]> = None;
        let mut frames = vec![];
        loop {
            match smk.next_frame() {
                Ok(Some(frame)) => {
                    if mapped_from.as_ref() != Some(frame.palette) {
                        for (m, &rgb) in map.iter_mut().zip(frame.palette.iter()) {
                            *m = nearest(palette, rgb);
                        }
                        mapped_from = Some(*frame.palette);
                    }
                    frames.push(
                        frame
                            .pixels
                            .iter()
                            .map(|&p| map.get(usize::from(p)).copied().unwrap_or(TRANSPARENT))
                            .collect(),
                    );
                }
                Ok(None) => break,
                // A bad frame repeats the previous picture.
                Err(e) => {
                    log::warn!("video: {e}");
                    let last =
                        frames.last().cloned().unwrap_or_else(|| vec![TRANSPARENT; width * height]);
                    frames.push(last);
                }
            }
        }
        (!frames.is_empty()).then_some(Self { width, height, frame_ms, frames })
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Draws frame `index` (wrapping past the last) with its top-left at (`x`, `y`), clipped
    /// to the framebuffer, skipping [`TRANSPARENT`] pixels.
    pub fn draw(&self, fb: &mut Framebuffer, index: usize, x: i32, y: i32) {
        self.draw_where(fb, index, x, y, |_, _| true);
    }

    /// [`Self::draw`] for the screen pixels where `keep(x, y)` holds.
    pub fn draw_where(
        &self,
        fb: &mut Framebuffer,
        index: usize,
        x: i32,
        y: i32,
        keep: impl Fn(i64, i64) -> bool,
    ) {
        let Some(pixels) = self.frames.get(index % self.frames.len().max(1)) else { return };
        for (row, src) in pixels.chunks(self.width.max(1)).enumerate() {
            let fy = i64::from(y) + i64::try_from(row).unwrap_or(0);
            let Some(dst) = u32::try_from(fy).ok().and_then(|fy| fb.row_mut(fy)) else {
                continue;
            };
            for (col, &p) in src.iter().enumerate() {
                if p == TRANSPARENT {
                    continue;
                }
                let fx = i64::from(x) + i64::try_from(col).unwrap_or(0);
                if !keep(fx, fy) {
                    continue;
                }
                if let Some(d) = usize::try_from(fx).ok().and_then(|fx| dst.get_mut(fx)) {
                    *d = p;
                }
            }
        }
    }

    /// The rectangle (x, y, width, height) the clip covers at (`x`, `y`).
    pub fn rect(&self, x: i32, y: i32) -> (i32, i32, i32, i32) {
        let w = i32::try_from(self.width).unwrap_or(0);
        let h = i32::try_from(self.height).unwrap_or(0);
        (x, y, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_colour_and_transparent_draw() {
        let mut palette = [[0u8; 3]; 256];
        palette[10] = [200, 0, 0];
        palette[usize::from(TRANSPARENT)] = [255, 0, 255];
        assert_eq!(nearest(&palette, [190, 10, 5]), 10);
        assert_eq!(nearest(&palette, [250, 5, 250]), TRANSPARENT);
        let clip =
            Clip { width: 2, height: 2, frame_ms: 100, frames: vec![vec![1, TRANSPARENT, 3, 4]] };
        let mut fb = Framebuffer::new(park_platform::Size::new(4, 4));
        fb.fill(9);
        clip.draw(&mut fb, 0, 2, 3);
        assert_eq!(fb.row_mut(3).unwrap(), &[9, 9, 1, 9]);
        clip.draw(&mut fb, 0, -1, -1);
        assert_eq!(fb.row_mut(0).unwrap(), &[4, 9, 9, 9]);
        clip.draw_where(&mut fb, 0, 0, 1, |x, _| x != 0);
        assert_eq!(fb.row_mut(1).unwrap(), &[9, 9, 9, 9]);
        assert_eq!(fb.row_mut(2).unwrap(), &[9, 4, 9, 9]);
    }
}

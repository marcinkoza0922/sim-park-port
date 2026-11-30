//! A plain 8-bit RGB image with PNG input and output.

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};

/// Row-major RGB pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgb {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Rgb {
    /// A `width`×`height` image filled with `colour`.
    pub fn filled(width: usize, height: usize, colour: [u8; 3]) -> Self {
        Self { width, height, data: colour.repeat(width * height) }
    }

    /// The pixel at (`x`, `y`), or `None` outside the image.
    pub fn get(&self, x: usize, y: usize) -> Option<[u8; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y * self.width + x) * 3;
        <[u8; 3]>::try_from(self.data.get(i..i + 3)?).ok()
    }

    /// Sets the pixel at (`x`, `y`); ignored outside the image.
    pub fn set(&mut self, x: usize, y: usize, colour: [u8; 3]) {
        if x >= self.width || y >= self.height {
            return;
        }
        let i = (y * self.width + x) * 3;
        if let Some(p) = self.data.get_mut(i..i + 3) {
            p.copy_from_slice(&colour);
        }
    }

    /// The `w`×`h` region at (`x`, `y`), clipped to the image.
    #[must_use]
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Self {
        let w = w.min(self.width.saturating_sub(x));
        let h = h.min(self.height.saturating_sub(y));
        let mut data = Vec::with_capacity(w * h * 3);
        for row in y..y + h {
            let start = (row * self.width + x) * 3;
            data.extend_from_slice(self.data.get(start..start + w * 3).unwrap_or_default());
        }
        Self { width: w, height: h, data }
    }

    pub fn save_png(&self, path: &Path) -> Result<()> {
        let file = File::create(path).with_context(|| format!("creating {}", path.display()))?;
        let width = u32::try_from(self.width)?;
        let height = u32::try_from(self.height)?;
        let mut enc = png::Encoder::new(BufWriter::new(file), width, height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()?.write_image_data(&self.data)?;
        Ok(())
    }

    /// Loads an 8-bit RGB or RGBA PNG (alpha is dropped).
    pub fn load_png(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        let mut reader = png::Decoder::new(BufReader::new(file)).read_info()?;
        let mut buf = vec![0; reader.output_buffer_size().context("PNG too large")?];
        let info = reader.next_frame(&mut buf)?;
        ensure!(info.bit_depth == png::BitDepth::Eight, "{}: not 8-bit", path.display());
        let channels = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            other => bail!("{}: unsupported PNG colour type {other:?}", path.display()),
        };
        let (width, height) = (info.width as usize, info.height as usize);
        let mut data = Vec::with_capacity(width * height * 3);
        for row in buf.chunks(info.line_size).take(height) {
            for px in row.chunks(channels).take(width) {
                data.extend_from_slice(px.get(..3).unwrap_or(&[0, 0, 0]));
            }
        }
        Ok(Self { width, height, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_clips_and_keeps_pixels() {
        let mut img = Rgb::filled(4, 3, [0, 0, 0]);
        img.set(2, 1, [9, 8, 7]);
        let c = img.crop(2, 1, 10, 10);
        assert_eq!((c.width, c.height), (2, 2));
        assert_eq!(c.get(0, 0), Some([9, 8, 7]));
        assert_eq!(c.get(2, 0), None);
    }

    #[test]
    fn png_round_trip() {
        let dir = std::env::temp_dir().join(format!("ref-driver-png-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.png");
        let mut img = Rgb::filled(5, 2, [1, 2, 3]);
        img.set(4, 1, [200, 100, 50]);
        img.save_png(&path).unwrap();
        assert_eq!(Rgb::load_png(&path).unwrap(), img);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

//! Writing PNG and WAV files.

use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::path::Path;

use anyhow::Context as _;
use park_formats::dwd::Dwd;
use park_formats::palette::Palette;

/// Writes row-major RGBA8 pixels as a PNG.
pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> anyhow::Result<()> {
    let file = File::create(path).with_context(|| path.display().to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(())
}

/// Writes a palette as a 16 × 16 grid of 8-pixel swatches, index 0 at the top left.
pub fn write_palette_png(path: &Path, palette: &Palette) -> anyhow::Result<()> {
    const CELL: usize = 8;
    const SIDE: usize = 16 * CELL;
    let mut rgba = vec![0u8; SIDE * SIDE * 4];
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let (column, row) = (i % SIDE / CELL, i / SIDE / CELL);
        let [red, green, blue] = palette.color(u8::try_from(row * 16 + column).unwrap_or_default());
        *pixel = [red, green, blue, 255];
    }
    let side = u32::try_from(SIDE)?;
    write_png(path, side, side, &rgba)
}

/// Writes a sound as a PCM WAV file (8-bit samples become unsigned, as WAV requires).
pub fn write_wav(path: &Path, sound: &Dwd<'_>) -> anyhow::Result<()> {
    let data: Vec<u8> = if sound.bits_per_sample == 8 {
        sound.data.iter().map(|&s| s ^ 0x80).collect()
    } else {
        sound.data.to_vec()
    };
    let channels = u16::from(sound.channels);
    let block_align = channels * u16::from(sound.bits_per_sample / 8);
    let byte_rate = u32::from(sound.sample_rate) * u32::from(block_align);
    let data_len = u32::try_from(data.len())?;
    let mut w = BufWriter::new(File::create(path).with_context(|| path.display().to_string())?);
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_len).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&channels.to_le_bytes())?;
    w.write_all(&u32::from(sound.sample_rate).to_le_bytes())?;
    w.write_all(&byte_rate.to_le_bytes())?;
    w.write_all(&block_align.to_le_bytes())?;
    w.write_all(&u16::from(sound.bits_per_sample).to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_len.to_le_bytes())?;
    w.write_all(&data)?;
    w.flush()?;
    Ok(())
}

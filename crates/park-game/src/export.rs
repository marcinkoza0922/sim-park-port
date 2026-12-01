//! PNG export for `Park > Print...` and the three PDA print buttons (Species Checklist, Park
//! Census, Population Graphs). Writes into the player's save directory via `park-platform`.

use std::fs;
use std::path::{Path, PathBuf};

use park_platform::{Framebuffer, Palette, Size};

use crate::common::Common;
use crate::park::ParkScreen;
use crate::pda::Pda;
use crate::ui::Rect;

/// Sanitised `<name> - <suffix>.png` filename safe on every platform.
pub fn file_name(park_name: &str, suffix: &str) -> String {
    let base: String = park_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let base = base.trim();
    format!("{} - {suffix}.png", if base.is_empty() { "Ranger" } else { base })
}

/// Crops `rect` out of `fb` into a new framebuffer of `rect`'s dimensions.
pub fn crop(fb: &Framebuffer, rect: Rect) -> Framebuffer {
    let w = u32::try_from(rect.width.max(0)).unwrap_or(0);
    let h = u32::try_from(rect.height.max(0)).unwrap_or(0);
    let mut out = Framebuffer::new(Size::new(w, h));
    let src_w = usize::try_from(fb.width()).unwrap_or(0);
    let src_h = usize::try_from(fb.height()).unwrap_or(0);
    let dst_w = usize::try_from(w).unwrap_or(0);
    let dst_h = usize::try_from(h).unwrap_or(0);
    for row in 0..dst_h {
        let sy = rect.y + i32::try_from(row).unwrap_or(0);
        let Ok(sy) = usize::try_from(sy) else { continue };
        if sy >= src_h {
            continue;
        }
        let dst_row = row * dst_w;
        for col in 0..dst_w {
            let sx = rect.x + i32::try_from(col).unwrap_or(0);
            let Ok(sx) = usize::try_from(sx) else { continue };
            if sx < src_w
                && let (Some(&p), Some(dst)) =
                    (fb.pixels().get(sy * src_w + sx), out.pixels_mut().get_mut(dst_row + col))
            {
                *dst = p;
            }
        }
    }
    out
}

/// Converts `fb` with `palette_colors` to RGBA and writes `dir / filename` as PNG.
pub fn write_framebuffer(
    fb: &Framebuffer,
    palette_colors: &[[u8; 3]; 256],
    dir: &Path,
    filename: &str,
) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    let palette = Palette::new(*palette_colors);
    let rgba = park_platform::convert::to_rgba(fb, &palette);
    let out_path = dir.join(filename);
    park_platform::headless::write_png(&out_path, fb.size(), &rgba).map_err(|e| e.to_string())?;
    Ok(out_path)
}

/// Exports a clean snapshot of the current park view (without menu bar or dialogs) to PNG.
pub fn park_view(park: &ParkScreen, c: &mut Common) -> Result<PathBuf, String> {
    let mut fb = Framebuffer::new(c.size);
    park.draw_clean(&mut fb, c);
    let name = file_name(&c.sim.view().name, "Park View");
    write_framebuffer(&fb, &c.palette, &c.save_dir(), &name)
}

/// Renders the current PDA page cleanly onto a 640 × 480 framebuffer, crops the 576 × 475 PDA
/// body at `(32, 2)`, and writes `<name> - <page_name>.png` to `save_dir`.
pub fn pda_page(pda: &Pda, page_name: &str, c: &Common) -> Result<PathBuf, String> {
    let mut fb = Framebuffer::new(Size::DEFAULT);
    pda.draw_panel(&mut fb, c);
    let cropped = crop(&fb, Pda::body(Rect::of(&fb)));
    let name = file_name(&c.sim.view().name, page_name);
    write_framebuffer(&cropped, &c.palette, &c.save_dir(), &name)
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::BufReader;

    use super::*;

    #[test]
    fn sanitises_export_filenames() {
        assert_eq!(file_name("Ranger Tess", "Park View"), "Ranger Tess - Park View.png");
        assert_eq!(file_name("a/b:c?", "Park Census"), "abc - Park Census.png");
        assert_eq!(file_name("   ", "Species Checklist"), "Ranger - Species Checklist.png");
    }

    #[test]
    fn crop_and_write_png_preserve_dimensions_and_pixels() {
        let mut fb = Framebuffer::new(Size::new(10, 8));
        fb.fill(1);
        fb.set(3, 2, 2);
        fb.set(6, 5, 3);
        let cropped = crop(&fb, Rect::new(2, 1, 5, 5));
        assert_eq!(cropped.size(), Size::new(5, 5));
        assert_eq!(cropped.get(1, 1), Some(2));
        assert_eq!(cropped.get(4, 4), Some(3));
        assert_eq!(cropped.get(0, 0), Some(1));

        let mut pal = [[0u8; 3]; 256];
        pal[1] = [10, 20, 30];
        pal[2] = [200, 100, 50];
        pal[3] = [0, 255, 128];
        let dir = std::env::temp_dir().join(format!("simpark-export-unit-{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        let path = write_framebuffer(&cropped, &pal, &dir, "test.png").unwrap();
        assert!(path.exists());

        let decoder = png::Decoder::new(BufReader::new(File::open(&path).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (5, 5));
        assert_eq!(&buf[0..4], &[10, 20, 30, 255]);
        assert_eq!(&buf[(5 + 1) * 4..(5 + 1) * 4 + 4], &[200, 100, 50, 255]);
        drop(fs::remove_dir_all(&dir));
    }
}

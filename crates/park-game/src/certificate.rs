//! Elk-level Ranger Certificate PNG export (`events.md` §6).
//!
//! At Elk Class the Park menu offers **Print Certificate**. The original sends `DATA/SIMPARK.SMK`
//! (an 8-bit Windows BMP, 476 × 282) directly to the Windows printer with one line of text drawn
//! at `(45, H - 25)`. The port renders the same line onto the decoded bitmap and exports a PNG
//! into the save directory.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use park_formats::bmp::Bmp;
use park_platform::Size;

use crate::common::Common;
use crate::text::{FontId, Fonts};

/// Filename of the certificate bitmap in `[smacker] path` / `DATA/`.
pub const BITMAP_FILE: &str = "SIMPARK.SMK";
/// Horizontal offset of the printed line in bitmap pixels (`events.md` §6).
pub const TEXT_X: i32 = 45;
/// Distance above the bitmap's bottom edge (`H - 25`, `events.md` §6).
pub const TEXT_FROM_BOTTOM: i32 = 25;

/// Converts Unix timestamp seconds (UTC) to `MM/DD/YY` without external date crates.
pub fn format_unix_date(secs: u64) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let (year, month, day) = civil_from_days(days);
    format!("{month:02}/{day:02}/{:02}", year.rem_euclid(100))
}

/// Howard Hinnant's civil-from-days algorithm (proleptic Gregorian calendar, day 0 = 1970-01-01).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    (y, u32::try_from(m).unwrap_or(1), u32::try_from(d).unwrap_or(1))
}

/// Today's system date as `MM/DD/YY`.
pub fn today_mmddyy() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    format_unix_date(secs)
}

/// Generates the 10-character certificate verification code (`events.md` §6):
/// draw integers in `0..127` keeping ASCII alphanumerics (upper-cased), then replace the 6th
/// character (1-based) with the last character of `name` upper-cased (or `' '` if empty) and the
/// 7th with the 2nd character of `date_mmddyy`.
pub fn generate_code(name: &str, date_mmddyy: &str, mut draw_127: impl FnMut() -> u32) -> String {
    let mut chars = [b'A'; 10];
    let mut count = 0usize;
    let mut attempts = 0usize;
    while count < 10 {
        let v = draw_127() % 127;
        let b = u8::try_from(v).unwrap_or(0);
        if b.is_ascii_alphanumeric() {
            if let Some(slot) = chars.get_mut(count) {
                *slot = b.to_ascii_uppercase();
            }
            count += 1;
        }
        attempts += 1;
        // Guard against a pathological test closure that never yields an alphanumeric value.
        if attempts > 100_000 {
            break;
        }
    }
    let name_char = name
        .chars()
        .last()
        .filter(char::is_ascii)
        .map_or(b' ', |ch| (ch as u8).to_ascii_uppercase());
    let month_char = date_mmddyy.as_bytes().get(1).copied().filter(u8::is_ascii).unwrap_or(b'0');
    chars[5] = name_char;
    chars[6] = month_char;
    chars.iter().map(|&b| char::from(b)).collect()
}

/// Formats the certificate line: `*name* *MM/DD/YY*    *CODE*` (`events.md` §6).
pub fn format_line(name: &str, date_mmddyy: &str, code: &str) -> String {
    format!("{name} {date_mmddyy}    {code}")
}

/// Output PNG filename for `name`, sanitised for every platform.
pub fn file_name(name: &str) -> String {
    let base: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let base = base.trim();
    format!("{} - Certificate.png", if base.is_empty() { "Ranger" } else { base })
}

/// Decodes `bmp` to RGBA8 and draws `line` in black on white at `(45, H - 25)`.
pub fn render_certificate(bmp: &Bmp, fonts: &Fonts, line: &str) -> Vec<u8> {
    let mut rgba = bmp.to_rgba();
    let y = i32::try_from(bmp.height).unwrap_or(0) - TEXT_FROM_BOTTOM;
    fonts.draw_rgba(
        &mut rgba,
        bmp.width,
        bmp.height,
        FontId::Cert,
        TEXT_X,
        y,
        line,
        [0, 0, 0, 255],
        Some([255, 255, 255, 255]),
    );
    rgba
}

/// Exports the certificate PNG using an explicit date string and RNG draw closure (for tests).
pub fn export_with(
    c: &Common,
    date_mmddyy: &str,
    draw_127: impl FnMut() -> u32,
) -> Result<PathBuf, String> {
    let bmp_path =
        c.video_path(BITMAP_FILE).ok_or_else(|| format!("{BITMAP_FILE} was not found"))?;
    let bytes = fs::read(&bmp_path).map_err(|e| format!("reading {}: {e}", bmp_path.display()))?;
    let bmp = Bmp::parse(&bytes).map_err(|e| format!("decoding {}: {e}", bmp_path.display()))?;
    let name = &c.sim.view().name;
    let code = generate_code(name, date_mmddyy, draw_127);
    let line = format_line(name, date_mmddyy, &code);
    let rgba = render_certificate(&bmp, &c.fonts, &line);
    let dir = c.save_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    let out_path = dir.join(file_name(name));
    park_platform::headless::write_png(&out_path, Size::new(bmp.width, bmp.height), &rgba)
        .map_err(|e| e.to_string())?;
    Ok(out_path)
}

/// Exports the Elk-level certificate PNG into `save_dir` with today's system date.
pub fn export(c: &Common) -> Result<PathBuf, String> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos());
    #[expect(clippy::cast_possible_truncation, reason = "seeding a small LCG from clock nanos")]
    let mut state = (nanos as u32).wrapping_add(u32::try_from(c.now).unwrap_or(0)) | 1;
    let draw = move || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) % 127
    };
    export_with(c, &today_mmddyy(), draw)
}

#[cfg(test)]
mod tests {
    use park_formats::palette::Palette;

    use super::*;

    #[test]
    fn unix_date_conversion_handles_epoch_leaps_and_modern_dates() {
        assert_eq!(format_unix_date(0), "01/01/70");
        // 1996-11-15: SimPark's release year.
        assert_eq!(format_unix_date(848_016_000), "11/15/96");
        // 2000-02-29: leap day on a century multiple of 400.
        assert_eq!(format_unix_date(951_782_400), "02/29/00");
        // 2026-12-01.
        assert_eq!(format_unix_date(1_796_083_200), "12/01/26");
    }

    #[test]
    fn code_generation_filters_alphanumerics_and_embeds_name_and_month() {
        // Includes non-alphanumeric values (0, 32, 47, 58, 91) that must be skipped,
        // plus lowercase letters that must be upper-cased.
        let draws: [u32; 15] = [
            0,
            32,
            b'a'.into(),
            b'1'.into(),
            47,
            b'b'.into(),
            b'Z'.into(),
            58,
            b'c'.into(),
            b'9'.into(),
            b'd'.into(),
            b'e'.into(),
            91,
            b'f'.into(),
            b'0'.into(),
        ];
        let mut iter = draws.into_iter().cycle();
        let code = generate_code("Ranger Tess", "12/01/26", || iter.next().unwrap());
        assert_eq!(code.len(), 10);
        // Raw kept chars: A, 1, B, Z, C, 9, D, E, F, 0
        // Position 6 (idx 5) -> last char of "Ranger Tess" upper-cased = 'S'
        // Position 7 (idx 6) -> 2nd char of "12/01/26" = '2'
        assert_eq!(code, "A1BZCS2EF0");
        assert_eq!(
            format_line("Ranger Tess", "12/01/26", &code),
            "Ranger Tess 12/01/26    A1BZCS2EF0"
        );

        // Empty name uses a space for the 6th character.
        let mut iter = draws.into_iter().cycle();
        let empty = generate_code("", "09/15/96", || iter.next().unwrap());
        assert_eq!(empty.as_bytes()[5], b' ');
        assert_eq!(empty.as_bytes()[6], b'9');

        // Default name "Ranger " ends with space -> two spaces before date, space at 6th char.
        let mut iter = draws.into_iter().cycle();
        let default_name = generate_code("Ranger ", "05/03/00", || iter.next().unwrap());
        assert_eq!(default_name.as_bytes()[5], b' ');
        assert_eq!(default_name.as_bytes()[6], b'5');
        assert!(
            format_line("Ranger ", "05/03/00", &default_name).starts_with("Ranger  05/03/00    ")
        );
    }

    #[test]
    fn renders_black_on_white_text_at_expected_bitmap_coordinates() {
        let mut colors = [[0u8; 3]; 256];
        colors[0] = [100, 150, 200];
        let bmp = Bmp {
            width: 300,
            height: 100,
            colors_used: 1,
            palette: Palette::new(colors),
            pixels: vec![0; 300 * 100],
        };
        let fonts = Fonts::new();
        let rgba = render_certificate(&bmp, &fonts, "Ranger Tess 12/01/26    A1BZCS2EF0");
        assert_eq!(rgba.len(), 300 * 100 * 4);
        // Pixel outside the text area stays the original background colour.
        assert_eq!(&rgba[0..4], &[100, 150, 200, 255]);
        // Inspect the region starting at (45, 100 - 25) = (45, 75).
        let mut black = 0usize;
        let mut white = 0usize;
        for y in 75..90 {
            for x in 45..260 {
                let i = (y * 300 + x) * 4;
                let px = &rgba[i..i + 4];
                if px == [0, 0, 0, 255] {
                    black += 1;
                } else if px == [255, 255, 255, 255] {
                    white += 1;
                }
            }
        }
        assert!(black > 50, "expected black text pixels, got {black}");
        assert!(white > 100, "expected white background box, got {white}");
    }

    #[test]
    fn sanitises_certificate_filename() {
        assert_eq!(file_name("Ranger Tess"), "Ranger Tess - Certificate.png");
        assert_eq!(file_name("a/b:c?"), "abc - Certificate.png");
        assert_eq!(file_name("   "), "Ranger - Certificate.png");
    }
}

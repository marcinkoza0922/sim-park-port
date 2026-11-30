//! `ref-driver burst`: a quick series of screenshots for animation checks.
//!
//! Frames are due at start + k · interval. All frames are kept in memory and written as PNGs
//! only after the last one, so encoding doesn't slow the series down. A frame taken late (the
//! capture took longer than the interval) is taken at once, not skipped; `burst.csv` gives
//! each frame's actual time, so the spacing can be checked.

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, ensure};

use crate::capture;
use crate::display::GameWindow;
use crate::image::Rgb;
use crate::session::unix_millis;

/// Most frames in one burst (each takes about 0.9 MB of memory until it is written).
pub const MAX_FRAMES: u32 = 500;

/// The CSV header.
pub const HEADER: &str = "frame,unix_ms,offset_ms,late_ms,file";

/// Options for [`run`].
#[derive(Debug, Clone)]
pub struct Options {
    pub count: u32,
    pub interval: Duration,
    /// Directory for the frames (`NNNN.png`) and `burst.csv`.
    pub out: PathBuf,
    /// Draw the pointer into each frame.
    pub cursor: bool,
}

/// When frame `k` is due, counted from the first.
pub fn due(interval: Duration, k: u32) -> Duration {
    interval.saturating_mul(k)
}

/// One CSV row.
pub fn row(frame: u32, unix_ms: u128, offset: Duration, late: Duration, file: &str) -> String {
    format!("{frame},{unix_ms},{:.1},{:.1},{file}", ms(offset), ms(late))
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Takes the frames and writes them; returns the CSV path.
pub fn run(win: &GameWindow, opts: &Options) -> Result<PathBuf> {
    ensure!(opts.count > 0, "--count must be positive");
    ensure!(opts.count <= MAX_FRAMES, "at most {MAX_FRAMES} frames per burst");
    fs::create_dir_all(&opts.out).with_context(|| opts.out.display().to_string())?;
    let mut frames: Vec<(u128, Duration, Duration, Rgb)> = Vec::new();
    let start = Instant::now();
    for k in 0..opts.count {
        let due = due(opts.interval, k);
        sleep(due.saturating_sub(start.elapsed()));
        let offset = start.elapsed();
        let unix_ms = unix_millis();
        let mut img = capture::game_area(win)?;
        if opts.cursor {
            capture::draw_cursor(win, &mut img)?;
        }
        frames.push((unix_ms, offset, offset.saturating_sub(due), img));
    }
    let csv_path = opts.out.join("burst.csv");
    let mut csv = fs::File::create(&csv_path)?;
    writeln!(csv, "{HEADER}")?;
    for (k, (unix_ms, offset, late, img)) in (0_u32..).zip(&frames) {
        let name = format!("{k:04}.png");
        img.save_png(&opts.out.join(&name))?;
        writeln!(csv, "{}", row(k, *unix_ms, *offset, *late, &name))?;
    }
    Ok(csv_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_follow_a_fixed_schedule() {
        let eighth = Duration::from_millis(125);
        assert_eq!(due(eighth, 0), Duration::ZERO);
        assert_eq!(due(eighth, 8), Duration::from_secs(1));
        assert_eq!(due(eighth, 3), Duration::from_millis(375));
        assert_eq!(due(Duration::MAX, 2), Duration::MAX);
    }

    #[test]
    fn rows() {
        let r =
            row(3, 1_700_000_000_123, Duration::from_micros(375_200), Duration::ZERO, "0003.png");
        assert_eq!(r, "3,1700000000123,375.2,0.0,0003.png");
        assert_eq!(r.matches(',').count(), HEADER.matches(',').count());
    }
}

//! `ref-driver sample`: for long runs, a screenshot and the date and money every N seconds,
//! logged as CSV.
//!
//! Samples are taken on a fixed schedule (start + k · interval), so a slow capture doesn't
//! make the series drift. Each row is written and flushed as soon as it is taken, so a run
//! that is interrupted still leaves a usable log. The run ends after the requested count or
//! duration, or when the game exits.
//!
//! With `--region`, each row also counts, per watched region, the pixels that changed since
//! the previous sample, and screenshots can be kept only for samples where one did.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, ensure};

use crate::capture;
use crate::font::Font;
use crate::readout::{self, Readout};
use crate::region::{Region, Watch};
use crate::session::Session;

/// The CSV header without region columns.
pub const HEADER: &str = "sample,unix_ms,elapsed_s,date,money,raw_date,raw_money,shot";

/// Which screenshots a run keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shots {
    None,
    All,
    /// The first sample's, and those where a watched region changed since the previous sample.
    Changed,
}

/// Options for [`run`].
#[derive(Debug, Clone)]
pub struct Options {
    pub interval: Duration,
    /// Stop after this many samples.
    pub count: Option<u64>,
    /// Stop once this much time has passed since the first sample.
    pub duration: Option<Duration>,
    /// Directory for the log and the screenshots (created if missing).
    pub out: PathBuf,
    /// Which screenshots to keep as `<out>/<sample>.png`.
    pub shots: Shots,
    /// Watched regions: one column each, the pixels changed since the previous sample.
    pub regions: Vec<Region>,
}

/// The header for a run watching `regions`: [`HEADER`] and one column per region.
pub fn header(regions: &[Region]) -> String {
    let mut h = HEADER.to_owned();
    for r in regions {
        h.push(',');
        h.push_str(&r.name);
    }
    h
}

/// Why sampling ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Count,
    Duration,
    /// The game (gamescope or Wine) exited.
    GameExited,
}

/// Samples until `opts` says to stop; returns the number of rows written and why it stopped.
/// `echo` gets a copy of every row (for watching a run).
pub fn run(
    session: &Session,
    font: &Font,
    opts: &Options,
    echo: &mut dyn Write,
) -> Result<(u64, End)> {
    ensure!(!opts.interval.is_zero(), "the interval must be positive");
    fs::create_dir_all(&opts.out).with_context(|| opts.out.display().to_string())?;
    let log_path = opts.out.join("samples.csv");
    let file = File::create(&log_path).with_context(|| log_path.display().to_string())?;
    let mut log = BufWriter::new(file);
    ensure!(
        opts.shots != Shots::Changed || !opts.regions.is_empty(),
        "keeping changed shots needs at least one region"
    );
    let head = header(&opts.regions);
    writeln!(log, "{head}")?;
    writeln!(echo, "{head}")?;
    let mut watch = Watch::new(opts.regions.clone());

    let start = Instant::now();
    let mut taken = 0u64;
    loop {
        if opts.count.is_some_and(|n| taken >= n) {
            return Ok((taken, End::Count));
        }
        let due = start + opts.interval.saturating_mul(u32::try_from(taken).unwrap_or(u32::MAX));
        if opts.duration.is_some_and(|d| due.duration_since(start) > d) {
            return Ok((taken, End::Duration));
        }
        sleep(due.saturating_duration_since(Instant::now()));
        if !session.alive() {
            return Ok((taken, End::GameExited));
        }
        let elapsed = start.elapsed();
        let img = match session.window().and_then(|w| capture::game_area(&w)) {
            Ok(img) => img,
            Err(_) if !session.alive() => return Ok((taken, End::GameExited)),
            Err(e) => {
                // A transient X error (a window closing mid-capture) must not end a run of
                // hours: this sample is skipped and its number is missing from the log.
                writeln!(echo, "# sample {taken} skipped: {e:#}")?;
                echo.flush()?;
                taken += 1;
                continue;
            }
        };
        let changes = watch.update(&img);
        let keep = match opts.shots {
            Shots::None => false,
            Shots::All => true,
            Shots::Changed => taken == 0 || changes.iter().any(|&c| c > 0),
        };
        let shot = if keep {
            let path = opts.out.join(format!("{taken:06}.png"));
            img.save_png(&path)?;
            Some(path)
        } else {
            None
        };
        let mut line =
            row(taken, unix_millis(), elapsed, &readout::read(&img, font), shot.as_deref());
        for c in &changes {
            line.push(',');
            line.push_str(&c.to_string());
        }
        writeln!(log, "{line}")?;
        log.flush()?;
        writeln!(echo, "{line}")?;
        echo.flush()?;
        taken += 1;
    }
}

/// One CSV row. Unreadable fields are empty; the raw texts keep `?` for unknown glyphs.
pub fn row(
    sample: u64,
    unix_ms: u128,
    elapsed: Duration,
    r: &Readout,
    shot: Option<&Path>,
) -> String {
    let fields = [
        sample.to_string(),
        unix_ms.to_string(),
        format!("{:.3}", elapsed.as_secs_f64()),
        csv(r.date.as_deref().unwrap_or_default()),
        r.money.map_or_else(String::new, |m| m.to_string()),
        csv(&r.raw_date),
        csv(&r.raw_money),
        csv(&shot.map_or_else(String::new, |p| p.display().to_string())),
    ];
    fields.join(",")
}

/// Quotes a CSV field when it needs it (commas in money, `'` is fine unquoted).
fn csv(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

fn unix_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_quote_fields_with_commas() {
        let r = Readout {
            date: Some("May '00".to_owned()),
            money: Some(10_000),
            raw_date: "May '00".to_owned(),
            raw_money: "$10,000".to_owned(),
        };
        let line = row(3, 1_700_000_000_000, Duration::from_millis(45_250), &r, None);
        assert_eq!(line, "3,1700000000000,45.250,May '00,10000,May '00,\"$10,000\",");
        assert_eq!(line.matches(',').count(), HEADER.matches(',').count() + 1);
        let unread = Readout { raw_money: "$1?,0\"0".to_owned(), ..Readout::default() };
        let line = row(0, 0, Duration::ZERO, &unread, Some(Path::new("s/000000.png")));
        assert_eq!(line, "0,0,0.000,,,,\"$1?,0\"\"0\",s/000000.png");
    }

    #[test]
    fn header_has_a_column_per_region() {
        let regions = ["mail=10,450,20,16".parse().unwrap(), "left=0,100,60,200".parse().unwrap()];
        assert_eq!(header(&[]), HEADER);
        assert_eq!(header(&regions), format!("{HEADER},mail,left"));
    }
}

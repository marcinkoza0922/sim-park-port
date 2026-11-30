//! Decode speed: `cargo run --release -p park-smacker --example smk_bench -- <file.smk>...`
//! Decodes each file repeatedly for about a second and prints frames per second.

use std::io::Write as _;
use std::time::{Duration, Instant};

use park_smacker::Smacker;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = std::io::stdout().lock();
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path)?;
        let Ok(mut video) = Smacker::new(bytes.as_slice()) else {
            writeln!(out, "{path}: not a Smacker file")?;
            continue;
        };
        let (start, mut frames, mut pixels) = (Instant::now(), 0u64, 0u64);
        while start.elapsed() < Duration::from_secs(1) {
            video.rewind();
            while let Some(frame) = video.next_frame()? {
                frames += 1;
                pixels += u64::try_from(frame.pixels.len())?;
            }
        }
        let secs = start.elapsed().as_secs_f64();
        let header = video.header();
        writeln!(
            out,
            "{path}: {} × {}: {:.0} frames/s, {:.0} Mpixel/s",
            header.width,
            header.height,
            frames as f64 / secs,
            pixels as f64 / secs / 1e6
        )?;
    }
    Ok(())
}

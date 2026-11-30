//! A minimal stderr logger for the `log` facade (wgpu and park-platform log through it).
//! Level from `PARK_LOG` (`error`, `warn`, `info`, `debug`, `trace`). Without it: warnings,
//! except that the graphics stack (wgpu, naga) only reports errors, since its warnings are
//! mostly driver-loader noise.

use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

use log::{Level, LevelFilter, Log, Metadata, Record};

struct Stderr {
    quiet_graphics: AtomicBool,
}

static LOGGER: Stderr = Stderr { quiet_graphics: AtomicBool::new(true) };

impl Log for Stderr {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        let graphics = ["wgpu", "naga"].iter().any(|t| metadata.target().starts_with(t));
        if graphics && self.quiet_graphics.load(Ordering::Relaxed) {
            return metadata.level() <= Level::Error;
        }
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            let line = format!("[{} {}] {}\n", record.level(), record.target(), record.args());
            // Nowhere to report a failure to write to stderr.
            std::io::stderr().write_all(line.as_bytes()).unwrap_or_default();
        }
    }

    fn flush(&self) {}
}

pub fn init() {
    let chosen = std::env::var("PARK_LOG").ok().and_then(|l| l.parse::<LevelFilter>().ok());
    LOGGER.quiet_graphics.store(chosen.is_none(), Ordering::Relaxed);
    let level = chosen.unwrap_or(LevelFilter::Warn);
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(level);
    }
}

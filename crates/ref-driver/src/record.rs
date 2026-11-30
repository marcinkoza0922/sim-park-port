//! `ref-driver record`: the session's sound (its sink's monitor) to a 16-bit WAV file.
//!
//! `parec` delivers raw samples, and the WAV header is rewritten after every chunk, so the
//! file is valid at any moment, also when the recorder is killed. The Unix time of the first
//! sample is estimated from when the first chunk arrived and how long it was, so sounds can be
//! matched to the actions in `logs/actions.log`.
//!
//! A recording runs in the foreground for a duration (or until Ctrl+C), or in the background
//! until `record --stop` (or `stop`), which signals it through a stop file next to the session
//! file.

use std::fs::{self, File};
use std::io::{Read as _, Seek as _, SeekFrom, Write};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail, ensure};

use crate::audio;
use crate::paths::Layout;
use crate::session::{Session, pid_alive, unix_millis};

/// Bytes per sample (signed 16-bit).
const SAMPLE_BYTES: u16 = 2;

/// Options for [`run`].
#[derive(Debug, Clone)]
pub struct Options {
    pub out: PathBuf,
    pub rate: u32,
    pub channels: u16,
    /// Stop after this much sound; `None`: until the stop file appears or the sink goes away.
    pub duration: Option<Duration>,
    /// Stop as soon as this file exists.
    pub stop_file: Option<PathBuf>,
}

/// What was recorded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    /// Estimated Unix time of the first sample, in milliseconds.
    pub start_unix_ms: u128,
    pub frames: u64,
    /// Largest absolute sample, 0–32768.
    pub peak: u16,
}

impl Summary {
    /// The peak in dB relative to full scale (`-inf` for silence).
    pub fn peak_dbfs(&self) -> f64 {
        20.0 * (f64::from(self.peak) / 32768.0).log10()
    }
}

/// The 44-byte header of a PCM WAV file holding `data_bytes` bytes of samples.
pub fn wav_header(rate: u32, channels: u16, data_bytes: u32) -> [u8; 44] {
    let block = channels * SAMPLE_BYTES;
    let mut h = [0_u8; 44];
    let fields: [&[u8]; 13] = [
        b"RIFF",
        &data_bytes.saturating_add(36).to_le_bytes(),
        b"WAVE",
        b"fmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(), // PCM
        &channels.to_le_bytes(),
        &rate.to_le_bytes(),
        &(rate * u32::from(block)).to_le_bytes(),
        &block.to_le_bytes(),
        &(SAMPLE_BYTES * 8).to_le_bytes(),
        b"data",
        &data_bytes.to_le_bytes(),
    ];
    let mut at = 0;
    for f in fields {
        if let Some(dst) = h.get_mut(at..at + f.len()) {
            dst.copy_from_slice(f);
        }
        at += f.len();
    }
    h
}

/// The largest absolute value among little-endian 16-bit samples.
pub fn peak(bytes: &[u8]) -> u16 {
    let (samples, _) = bytes.as_chunks::<2>();
    samples.iter().map(|&s| i16::from_le_bytes(s).unsigned_abs()).max().unwrap_or(0)
}

/// Records the monitor of `sink` into `opts.out`. `echo` gets the start line as soon as the
/// first sound arrives.
pub fn run(sink: &str, opts: &Options, echo: &mut dyn Write) -> Result<Summary> {
    ensure!(opts.channels > 0 && opts.rate > 0, "bad sample format");
    if let Some(stop) = &opts.stop_file {
        remove_if_there(stop)?;
    }
    if let Some(dir) = opts.out.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut file = File::create(&opts.out).with_context(|| opts.out.display().to_string())?;
    file.write_all(&wav_header(opts.rate, opts.channels, 0))?;
    let mut parec = parec(sink, opts)?;
    let mut pipe = parec.stdout.take().context("parec has no output")?;

    let frame = u64::from(opts.channels * SAMPLE_BYTES);
    let bytes_per_sec = u64::from(opts.rate) * frame;
    let limit = opts.duration.map(|d| {
        let frames = u64::try_from(d.as_nanos() * u128::from(opts.rate) / 1_000_000_000);
        frames.unwrap_or(u64::MAX).saturating_mul(frame)
    });
    let mut buf = vec![0_u8; 4096];
    let mut written = 0_u64;
    let mut summary = Summary { start_unix_ms: 0, frames: 0, peak: 0 };
    loop {
        let n = match pipe.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        if written == 0 {
            let chunk_ms = u128::from(u64::try_from(n)? * 1000 / bytes_per_sec);
            summary.start_unix_ms = unix_millis().saturating_sub(chunk_ms);
            writeln!(
                echo,
                "recording {} from unix_ms {} ({} Hz, {} ch)",
                opts.out.display(),
                summary.start_unix_ms,
                opts.rate,
                opts.channels
            )?;
            echo.flush()?;
        }
        let keep = limit.map_or(n as u64, |l| (n as u64).min(l - written));
        let chunk = buf.get(..usize::try_from(keep)?).unwrap_or_default();
        file.write_all(chunk)?;
        written += keep;
        summary.peak = summary.peak.max(peak(chunk));
        // Keep the header true at every moment.
        file.seek(SeekFrom::Start(0))?;
        file.write_all(&wav_header(opts.rate, opts.channels, u32::try_from(written)?))?;
        file.seek(SeekFrom::End(0))?;
        if limit.is_some_and(|l| written >= l)
            || opts.stop_file.as_deref().is_some_and(Path::exists)
        {
            break;
        }
    }
    crate::guard::end(&mut parec);
    file.flush()?;
    summary.frames = written / frame;
    Ok(summary)
}

fn parec(sink: &str, opts: &Options) -> Result<Child> {
    let mut cmd = std::process::Command::new("parec");
    cmd.env("LC_ALL", "C")
        .arg(format!("--device={sink}.monitor"))
        .args(["--raw", "--format=s16le", "--latency-msec=20"])
        .arg(format!("--rate={}", opts.rate))
        .arg(format!("--channels={}", opts.channels))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    cmd.spawn().context("running parec (from PulseAudio's utilities)")
}

/// The sink of the running session, or an error saying why there is none.
pub fn session_sink(layout: &Layout) -> Result<(Session, String)> {
    let s = Session::require(layout)?;
    ensure!(s.alive(), "the session is dead; run stop");
    let sink = s.sink.clone().context("this session has no null sink (started with --sound?)")?;
    ensure!(
        audio::sinks()?.iter().any(|(_, n)| *n == sink),
        "the session's sink {sink} is not loaded"
    );
    Ok((s, sink))
}

/// Starts a background recording (`exe record <args>`) in its own process group, so it
/// outlives the shell that started it. `stop` ends it; so does unloading the sink.
/// `args` are the foreground options; the recorder's messages go to `logs/record.log`.
pub fn start_background(layout: &Layout, out: &Path, args: &[String]) -> Result<u32> {
    session_sink(layout)?;
    if let Some((pid, path)) = background(layout)?
        && pid_alive(pid)
    {
        bail!("already recording to {} (pid {pid}); `record --stop` first", path.display());
    }
    let log = layout.logs().join("record.log");
    let log = File::create(&log).with_context(|| log.display().to_string())?;
    let mut cmd = std::process::Command::new(std::env::current_exe()?);
    cmd.arg("record")
        .arg("--out")
        .arg(out)
        .args(args)
        .arg("--stop-file")
        .arg(layout.root.join("recording.stop"))
        .env("SIMPARK_REF", &layout.root)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0);
    let child = cmd.spawn().context("starting the recorder")?;
    let pid = child.id();
    drop(child);
    fs::write(layout.root.join("recording"), format!("{pid}\n{}\n", out.display()))?;
    Ok(pid)
}

/// The background recording, if one was started: its pid and file.
fn background(layout: &Layout) -> Result<Option<(u32, PathBuf)>> {
    let text = match fs::read_to_string(layout.root.join("recording")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut lines = text.lines();
    let pid = lines.next().context("empty recording file")?.parse()?;
    Ok(Some((pid, PathBuf::from(lines.next().unwrap_or_default()))))
}

/// Stops the background recording, if any, and returns its file.
pub fn stop_background(layout: &Layout) -> Result<Option<PathBuf>> {
    let Some((pid, path)) = background(layout)? else { return Ok(None) };
    let stop = layout.root.join("recording.stop");
    fs::write(&stop, "")?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while pid_alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    if pid_alive(pid) {
        // No sound arriving (the sink is gone?): the header is up to date anyway.
        std::process::Command::new("kill").arg(pid.to_string()).status()?;
    }
    remove_if_there(&stop)?;
    remove_if_there(&layout.root.join("recording"))?;
    Ok(Some(path))
}

/// Removes a file; one that isn't there is fine.
fn remove_if_there(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_is_canonical_pcm() {
        let h = wav_header(22_050, 1, 1000);
        assert_eq!(&h[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes([h[4], h[5], h[6], h[7]]), 1036);
        assert_eq!(&h[8..16], b"WAVEfmt ");
        assert_eq!(u16::from_le_bytes([h[22], h[23]]), 1); // channels
        assert_eq!(u32::from_le_bytes([h[24], h[25], h[26], h[27]]), 22_050);
        assert_eq!(u32::from_le_bytes([h[28], h[29], h[30], h[31]]), 44_100); // bytes/s
        assert_eq!(u16::from_le_bytes([h[32], h[33]]), 2); // block
        assert_eq!(u16::from_le_bytes([h[34], h[35]]), 16);
        assert_eq!(&h[36..40], b"data");
        assert_eq!(u32::from_le_bytes([h[40], h[41], h[42], h[43]]), 1000);
    }

    #[test]
    fn peak_of_samples() {
        assert_eq!(peak(&[]), 0);
        assert_eq!(peak(&[0, 0, 0x10, 0, 0xf0, 0xff]), 16); // 0, 16, -16
        assert_eq!(peak(&[0x00, 0x80]), 32768); // i16::MIN
        let s = Summary { start_unix_ms: 0, frames: 0, peak: 16384 };
        assert!((s.peak_dbfs() + 6.02).abs() < 0.01);
    }
}

//! Smoke-fuzzes every target for a fixed time budget and reports crashes.
//!
//! Usage (from the repository root):
//!
//! ```text
//! cargo +nightly run --manifest-path fuzz/Cargo.toml --bin fuzz_all -- \
//!     [--seconds-per-target N] [--targets a,b] [--toolchain nightly] [--timeout-secs N]
//!     [--rss-limit-mb N] [--no-seeds] [-- <extra libFuzzer flags>]
//! ```
//!
//! Targets come from `cargo fuzz list`, so targets added to `fuzz/Cargo.toml` are picked up
//! without changes here. Seeds are (re)written first. Exits non-zero if any target fails to
//! build, crashes, leaks, times out or runs out of memory.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use sim_park_fuzz::seeds;

const USAGE: &str = "usage: fuzz_all [--seconds-per-target N] [--targets a,b] [--toolchain T] \
                     [--timeout-secs N] [--rss-limit-mb N] [--no-seeds] [-- LIBFUZZER_FLAGS...]";

/// Extra wall-clock time a run may take beyond its budget (startup, corpus loading, minimising
/// a crash) before it is killed.
const GRACE: Duration = Duration::from_secs(180);

#[derive(Debug)]
struct Options {
    seconds: u64,
    targets: Option<Vec<String>>,
    toolchain: String,
    timeout_secs: u64,
    rss_limit_mb: u64,
    seeds: bool,
    extra: Vec<String>,
}

#[derive(Debug)]
enum Outcome {
    Clean,
    BuildFailed,
    Crashed { reason: String, artifacts: Vec<PathBuf> },
    Killed,
}

#[derive(Debug)]
struct Report {
    target: String,
    outcome: Outcome,
    runs: Option<u64>,
    corpus: usize,
    elapsed: Duration,
    log: PathBuf,
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            let _ = writeln!(io::stderr(), "fuzz_all: {message}");
            ExitCode::from(2)
        }
    }
}

fn parse_args() -> Result<Option<Options>, String> {
    let mut o = Options {
        seconds: 60,
        targets: None,
        toolchain: "nightly".to_owned(),
        timeout_secs: 10,
        rss_limit_mb: 2048,
        seeds: true,
        extra: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    let number = |flag: &str, v: Option<String>| -> Result<u64, String> {
        v.ok_or_else(|| format!("{flag} needs a value"))?
            .parse()
            .map_err(|e| format!("{flag}: {e}"))
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seconds-per-target" => o.seconds = number(&arg, args.next())?,
            "--timeout-secs" => o.timeout_secs = number(&arg, args.next())?,
            "--rss-limit-mb" => o.rss_limit_mb = number(&arg, args.next())?,
            "--targets" => {
                let list = args.next().ok_or("--targets needs a list")?;
                o.targets = Some(list.split(',').map(str::to_owned).collect());
            }
            "--toolchain" => o.toolchain = args.next().ok_or("--toolchain needs a name")?,
            "--no-seeds" => o.seeds = false,
            "--" => o.extra.extend(args.by_ref()),
            "-h" | "--help" => {
                let _ = writeln!(io::stdout(), "{USAGE}");
                return Ok(None);
            }
            other => return Err(format!("unknown argument {other}\n{USAGE}")),
        }
    }
    Ok(Some(o))
}

fn run() -> Result<bool, String> {
    let Some(options) = parse_args()? else { return Ok(true) };
    let fuzz_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut targets = list_targets(fuzz_dir, &options.toolchain)?;
    if let Some(wanted) = &options.targets {
        if let Some(missing) = wanted.iter().find(|w| !targets.contains(w)) {
            return Err(format!("no fuzz target {missing} (have: {})", targets.join(", ")));
        }
        targets.retain(|t| wanted.contains(t));
    }
    let logs = fuzz_dir.join("target/fuzz_all");
    std::fs::create_dir_all(&logs).map_err(|e| format!("creating {}: {e}", logs.display()))?;

    let mut out = io::stdout().lock();
    let _ = writeln!(
        out,
        "fuzz_all: {} targets, {} s each: {}",
        targets.len(),
        options.seconds,
        targets.join(", ")
    );
    let mut reports = Vec::new();
    for target in &targets {
        let corpus = fuzz_dir.join("corpus").join(target);
        // libFuzzer refuses a corpus directory that doesn't exist.
        std::fs::create_dir_all(&corpus)
            .map_err(|e| format!("creating {}: {e}", corpus.display()))?;
        if options.seeds {
            match seeds::target(target) {
                Some(generator) => {
                    let n =
                        generator.write(&corpus).map_err(|e| format!("seeding {target}: {e}"))?;
                    for line in generator.mismatches() {
                        let _ = writeln!(out, "  warning: seed {line}");
                    }
                    let _ = writeln!(out, "{target}: wrote {n} seeds");
                }
                None => {
                    let _ = writeln!(out, "{target}: warning: no seed generator, empty corpus");
                }
            }
        }
        let _ = writeln!(out, "{target}: building and fuzzing...");
        let _ = out.flush();
        let report = fuzz_one(fuzz_dir, &logs, target, &corpus, &options)?;
        let _ = writeln!(out, "{target}: {}", summary(&report));
        reports.push(report);
    }
    print_reports(&mut out, &options, &reports);
    Ok(reports.iter().all(|r| matches!(r.outcome, Outcome::Clean)))
}

fn cargo(toolchain: &str) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.arg(format!("+{toolchain}"));
    // Running under `cargo run` sets these for the outer toolchain; let rustup pick afresh.
    cmd.env_remove("RUSTUP_TOOLCHAIN").env_remove("CARGO").env_remove("RUSTC");
    cmd
}

fn list_targets(fuzz_dir: &Path, toolchain: &str) -> Result<Vec<String>, String> {
    let output = cargo(toolchain)
        .args(["fuzz", "list"])
        .current_dir(fuzz_dir)
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("running cargo fuzz list: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo fuzz list failed ({})", output.status));
    }
    let targets: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    if targets.is_empty() {
        return Err("cargo fuzz list printed no targets".to_owned());
    }
    Ok(targets)
}

fn fuzz_one(
    fuzz_dir: &Path,
    logs: &Path,
    target: &str,
    corpus: &Path,
    o: &Options,
) -> Result<Report, String> {
    let start = Instant::now();
    let log = logs.join(format!("{target}.log"));
    let artifacts_dir = fuzz_dir.join("artifacts").join(target);
    let before = files_in(&artifacts_dir);
    let open = || {
        File::options()
            .create(true)
            .append(true)
            .open(&log)
            .map_err(|e| format!("opening {}: {e}", log.display()))
    };
    File::create(&log).map_err(|e| format!("creating {}: {e}", log.display()))?;

    let build = cargo(&o.toolchain)
        .args(["fuzz", "build", target])
        .current_dir(fuzz_dir)
        .stdout(open()?)
        .stderr(open()?)
        .status()
        .map_err(|e| format!("running cargo fuzz build: {e}"))?;
    let report = |outcome| Report {
        target: target.to_owned(),
        outcome,
        runs: None,
        corpus: files_in(corpus).len(),
        elapsed: start.elapsed(),
        log: log.clone(),
    };
    if !build.success() {
        return Ok(report(Outcome::BuildFailed));
    }

    let mut child = cargo(&o.toolchain)
        .args(["fuzz", "run", target])
        .arg(corpus)
        .arg("--")
        .arg(format!("-max_total_time={}", o.seconds))
        .arg(format!("-timeout={}", o.timeout_secs))
        .arg(format!("-rss_limit_mb={}", o.rss_limit_mb))
        .arg("-print_final_stats=1")
        .args(&o.extra)
        .current_dir(fuzz_dir)
        .stdout(open()?)
        .stderr(open()?)
        .spawn()
        .map_err(|e| format!("running cargo fuzz run: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(o.seconds) + GRACE;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("waiting for {target}: {e}"))? {
            break Some(status);
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(250));
    };

    let text = std::fs::read(&log)
        .map_or_else(|_| String::new(), |b| String::from_utf8_lossy(&b).into_owned());
    let artifacts: Vec<PathBuf> = files_in(&artifacts_dir).difference(&before).cloned().collect();
    let outcome = match status {
        None => Outcome::Killed,
        Some(s) if s.success() && artifacts.is_empty() => Outcome::Clean,
        Some(s) => Outcome::Crashed {
            reason: crash_reason(&text).unwrap_or_else(|| format!("exit status {s}")),
            artifacts,
        },
    };
    let mut report = report(outcome);
    report.runs = executed_units(&text);
    Ok(report)
}

/// Regular files directly inside `dir` (empty if it doesn't exist).
fn files_in(dir: &Path) -> BTreeSet<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect()
}

/// The number of inputs run, from libFuzzer's final stats.
fn executed_units(log: &str) -> Option<u64> {
    log.lines()
        .rev()
        .find_map(|l| l.strip_prefix("stat::number_of_executed_units:"))
        .and_then(|v| v.trim().parse().ok())
        .or_else(|| {
            // "Done 12345 runs in 60 second(s)"
            log.lines().rev().find_map(|l| l.strip_prefix("Done ")?.split(' ').next()?.parse().ok())
        })
}

/// The most telling line of a crash log: a Rust panic, else libFuzzer's or a sanitizer's
/// summary.
fn crash_reason(log: &str) -> Option<String> {
    let lines: Vec<&str> = log.lines().collect();
    if let Some(i) = lines.iter().position(|l| l.contains("panicked at")) {
        let message = lines.get(i + 1).map_or("", |l| l.trim());
        return Some(format!("{} {message}", lines.get(i)?.trim()));
    }
    lines
        .iter()
        .find(|l| l.starts_with("SUMMARY:") || l.contains("ERROR:") || l.starts_with("error"))
        .map(|l| l.trim().to_owned())
}

fn summary(r: &Report) -> String {
    let status = match &r.outcome {
        Outcome::Clean => "ok".to_owned(),
        Outcome::BuildFailed => "BUILD FAILED".to_owned(),
        Outcome::Crashed { artifacts, .. } => format!("CRASH ({} artifacts)", artifacts.len()),
        Outcome::Killed => "KILLED (over time budget)".to_owned(),
    };
    let runs = r.runs.map_or_else(|| "?".to_owned(), |n| n.to_string());
    format!("{status}, {runs} runs, corpus {} files, {:.0} s", r.corpus, r.elapsed.as_secs_f64())
}

fn print_reports(out: &mut impl io::Write, o: &Options, reports: &[Report]) {
    let _ = writeln!(out, "\n{:<12} result", "target");
    for r in reports {
        let _ = writeln!(out, "{:<12} {}", r.target, summary(r));
    }
    let failures: Vec<&Report> =
        reports.iter().filter(|r| !matches!(r.outcome, Outcome::Clean)).collect();
    for r in &failures {
        let _ = writeln!(out, "\n{}: see {}", r.target, r.log.display());
        if let Outcome::Crashed { reason, artifacts } = &r.outcome {
            let _ = writeln!(out, "  {reason}");
            for a in artifacts {
                let _ = writeln!(out, "  artifact: {}", a.display());
                let _ = writeln!(
                    out,
                    "  reproduce: (cd fuzz && cargo +{} fuzz run {} {})",
                    o.toolchain,
                    r.target,
                    a.display()
                );
            }
        }
    }
    let _ =
        writeln!(out, "\n{} of {} targets clean", reports.len() - failures.len(), reports.len());
}

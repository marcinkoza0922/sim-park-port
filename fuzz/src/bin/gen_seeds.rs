//! Writes the synthetic seed corpora into `fuzz/corpus/<target>/seed-*`.
//!
//! Usage: `cargo run --manifest-path fuzz/Cargo.toml --bin gen_seeds -- [--out DIR] [TARGET...]`
//!
//! Fails if any seed no longer parses the way it claims to (valid or invalid).

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use sim_park_fuzz::seeds::{self, TARGETS, Target};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "gen_seeds: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let mut out = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/corpus"));
    let mut names = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next().ok_or("--out needs a directory")?.into(),
            "-h" | "--help" => {
                let _ = writeln!(std::io::stdout(), "usage: gen_seeds [--out DIR] [TARGET...]");
                return Ok(ExitCode::SUCCESS);
            }
            name => names.push(name.to_owned()),
        }
    }
    let targets: Vec<&Target> = if names.is_empty() {
        TARGETS.iter().collect()
    } else {
        names
            .iter()
            .map(|n| seeds::target(n).ok_or_else(|| format!("no seed generator for target {n}")))
            .collect::<Result<_, _>>()?
    };
    let mut stdout = std::io::stdout().lock();
    let mut failed = false;
    for target in targets {
        let dir = out.join(target.name);
        let count = target.write(&dir).map_err(|e| format!("writing {}: {e}", dir.display()))?;
        let _ = writeln!(stdout, "{:<10} {count:>3} seeds -> {}", target.name, dir.display());
        for line in target.mismatches() {
            failed = true;
            let _ = writeln!(std::io::stderr(), "mismatch: {line}");
        }
    }
    Ok(if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

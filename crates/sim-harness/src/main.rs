//! `sim-harness`: run SimPark simulation scripts headless.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use clap::{Args, Parser, Subcommand, ValueEnum};
use park_assets::GameData;
use park_sim::Tables;
use sim_harness::{DumpMode, M4_SCRIPT, Op, Options, Statement, run, run_source};

#[derive(Debug, Parser)]
#[command(about, version)]
struct Cli {
    #[arg(long, global = true, help = "Game directory [default: $SIMPARK_DIR, then ./SIMPARK]")]
    game_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run a script.
    Run {
        script: PathBuf,
        #[command(flatten)]
        run: RunArgs,
    },
    /// Run a recorded command log; its `expect-hash` line checks the result.
    Replay {
        log: PathBuf,
        #[command(flatten)]
        run: RunArgs,
    },
    /// Open a saved park (`.PRK` or `.spk`), optionally tick it, and dump its state.
    Open {
        file: PathBuf,
        /// Number of weeks to tick after opening
        #[arg(long, default_value_t = 0)]
        weeks: u64,
        #[command(flatten)]
        run: RunArgs,
    },
    /// Run the built-in M4 scenario.
    M4 {
        #[command(flatten)]
        run: RunArgs,
    },
    /// Print the built-in M4 scenario script.
    ShowM4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Dump {
    None,
    Events,
    Week,
    Tick,
    Species,
}

#[derive(Debug, Args)]
struct RunArgs {
    /// Override the script's seed
    #[arg(long)]
    seed: Option<u32>,
    /// What to write while running (`species`: one population line per date change)
    #[arg(long, value_enum, default_value = "week")]
    dump: Dump,
    /// Periodic dumps write the full state instead of a summary line
    #[arg(long)]
    full: bool,
    /// Full dumps include the terrain map
    #[arg(long)]
    terrain: bool,
    /// Write the output here instead of standard output
    #[arg(long)]
    out: Option<PathBuf>,
    /// Write the command log (a replayable script) here
    #[arg(long)]
    record: Option<PathBuf>,
}

enum Source {
    Text(String),
    Statements(Vec<Statement>),
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let (source, run_args) = match cli.command {
        Command::ShowM4 => {
            io::stdout().write_all(M4_SCRIPT.as_bytes())?;
            return Ok(());
        }
        Command::Run { script: path, run } | Command::Replay { log: path, run } => {
            let source =
                fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            (Source::Text(source), run)
        }
        Command::Open { file, weeks, run } => {
            let mut stmts =
                vec![Statement { line: 1, op: Op::Open(file.to_string_lossy().into_owned()) }];
            if weeks > 0 {
                stmts.push(Statement { line: 2, op: Op::Week(weeks) });
            }
            stmts.push(Statement { line: 3, op: Op::Dump });
            (Source::Statements(stmts), run)
        }
        Command::M4 { run } => (Source::Text(M4_SCRIPT.to_owned()), run),
    };
    let data = GameData::locate(cli.game_dir.as_deref())?;
    let tables = Tables::from_game_data(&data);
    let options = Options {
        seed: run_args.seed,
        dump: match run_args.dump {
            Dump::None => DumpMode::None,
            Dump::Events => DumpMode::Events,
            Dump::Week => DumpMode::Week,
            Dump::Tick => DumpMode::Tick,
            Dump::Species => DumpMode::Species,
        },
        full: run_args.full,
        terrain: run_args.terrain,
    };
    let outcome = match source {
        Source::Text(text) => run_source(&text, tables, &options)?,
        Source::Statements(stmts) => run(&stmts, tables, &options)?,
    };
    write(run_args.out.as_deref(), &outcome.output)?;
    if let Some(path) = run_args.record {
        fs::write(&path, &outcome.log).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(())
}

fn write(path: Option<&Path>, text: &str) -> anyhow::Result<()> {
    if let Some(p) = path {
        return fs::write(p, text).with_context(|| format!("writing {}", p.display()));
    }
    let mut out = io::stdout().lock();
    out.write_all(text.as_bytes())?;
    Ok(out.flush()?)
}

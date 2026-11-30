//! Headless runs of the SimPark simulation: scripted commands from a text file, ticks as
//! fast as they go, diffable state dumps, a command log that replays a run exactly, and
//! state-hash checks. Script syntax: `docs/design/sim.md`, sim-harness.

pub mod dump;
pub mod run;
pub mod script;

use park_sim::Tables;

pub use run::{DumpMode, Options, Outcome, RunError, command_line, run};
pub use script::{Op, ParseError, Statement, parse};

/// The M4 scenario: a new park on a generated map, trees, a bench and a path, a bulldozer
/// use, and the first year-end.
pub const M4_SCRIPT: &str = include_str!("../scripts/m4.sim");

/// Parses and runs a script.
pub fn run_source(source: &str, tables: Tables, options: &Options) -> anyhow::Result<Outcome> {
    let statements = parse(source)?;
    Ok(run(&statements, tables, options)?)
}

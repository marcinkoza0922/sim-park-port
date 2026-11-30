//! `park-game`: SimPark, played from the player's own game files.
//!
//! ```sh
//! park-game [--game-dir DIR] [SAVED_PARK]
//! park-game --script steps.txt --out frames/      # headless, no window
//! park-game --script steps.txt --trace-every 1000  # and print the date, money and events
//! ```

mod logger;

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context as _, bail};
use clap::Parser;
use park_assets::GameData;
use park_game::common::{Common, Options};
use park_game::headless::Headless;
use park_game::shell::{PACING, Shell};
use park_game::sound::Sounds;
use park_platform::{Config, Size};

#[derive(Debug, Parser)]
#[command(about, version)]
struct Cli {
    /// The game directory [default: `$SIMPARK_DIR`, then `./SIMPARK`]
    #[arg(long)]
    game_dir: Option<PathBuf>,
    /// A saved park to open straight away (skips the start-up sequence)
    park: Option<PathBuf>,
    /// Where Park > Save writes and Play a Saved Park looks [default: the current directory]
    #[arg(long)]
    save_dir: Option<PathBuf>,
    /// Seed for the sim [default: from the clock]
    #[arg(long)]
    seed: Option<u32>,
    /// No sound output
    #[arg(long)]
    mute: bool,
    /// Initial window size as a multiple of 640 × 480
    #[arg(long, default_value_t = 2)]
    scale: u32,
    #[arg(long)]
    fullscreen: bool,
    /// Headless: run this input script (see `park_game::headless`) instead of opening a window
    #[arg(long)]
    script: Option<PathBuf>,
    /// Headless: where `shot` lines write their PNGs
    #[arg(long, default_value = ".")]
    out: PathBuf,
    /// Headless: print the screen name and the sounds played at the end
    #[arg(long)]
    trace: bool,
    /// Headless: print a trace line (shell time, date, money, sim events, sounds) every MS
    /// milliseconds of shell time; `trace` script lines print one at that point
    #[arg(long, value_name = "MS")]
    trace_every: Option<u64>,
}

fn main() -> anyhow::Result<()> {
    logger::init();
    let cli = Cli::parse();
    let data = Arc::new(GameData::locate(cli.game_dir.as_deref()).context("game data")?);
    let headless = cli.script.is_some();
    let output = if cli.mute || headless { None } else { Sounds::open_output() };
    let options = Options {
        seed: cli.seed.or_else(|| headless.then_some(1)),
        save_dir: cli.save_dir.clone(),
        load: cli.park.clone(),
        view_size: None,
        log_events: headless,
    };
    let shell = Shell::new(Common::new(data, output, options));
    let Some(script) = cli.script else {
        let config = Config {
            title: "SimPark".to_owned(),
            framebuffer: Size::DEFAULT,
            window_scale: cli.scale.max(1),
            fullscreen: cli.fullscreen,
            pacing: PACING,
            ..Config::default()
        };
        return park_platform::run(config, shell).context("game window");
    };
    let text = std::fs::read_to_string(&script).with_context(|| script.display().to_string())?;
    std::fs::create_dir_all(&cli.out).with_context(|| cli.out.display().to_string())?;
    let mut run = Headless::new(shell, Size::DEFAULT);
    run.trace_every = cli.trace_every;
    let result = run.run_script(&text, &cli.out);
    let mut out = std::io::stdout().lock();
    for line in &run.trace {
        writeln!(out, "{line}")?;
    }
    if let Err(e) = result {
        bail!("{}: {e}", script.display());
    }
    if cli.trace {
        writeln!(out, "screen: {}", run.shell.screen.name())?;
        writeln!(out, "sounds: {:?}", run.shell.common.sounds.log())?;
    }
    Ok(())
}

//! Command-line entry point shared by `park-game` and the workspace root `sim-park-port` binary.
//!
//! ```sh
//! park-game [--game-dir DIR] [SAVED_PARK]
//! park-game --script steps.txt --out frames/      # headless, no window
//! park-game --script steps.txt --trace-every 1000  # and print the date, money and events
//! ```

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context as _, bail};
use clap::{Parser, ValueEnum};
use park_assets::GameData;
use park_platform::{Config, ScalingMode, Size};

use crate::common::{Common, Options};
use crate::config::{self, CliOverrides, UserConfig};
use crate::headless::Headless;
use crate::logger;
use crate::shell::{PACING, Shell};
use crate::sound::Sounds;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ScalingArg {
    Integer,
    Fit,
}

#[derive(Debug, Parser)]
#[command(about, version)]
#[expect(clippy::struct_excessive_bools, reason = "independent CLI flags")]
struct Cli {
    /// The game directory [default: `$SIMPARK_DIR`, then `./SIMPARK`]
    #[arg(long)]
    game_dir: Option<PathBuf>,
    /// A saved park to open straight away (skips the start-up sequence)
    park: Option<PathBuf>,
    /// Where Park > Save writes and Play a Saved Park looks [default: the current directory]
    #[arg(long)]
    save_dir: Option<PathBuf>,
    /// Path to persistent configuration file (`config.ini`)
    #[arg(long)]
    config: Option<PathBuf>,
    /// Disable reading and writing the persistent configuration file
    #[arg(long)]
    no_config: bool,
    /// Seed for the sim [default: from the clock]
    #[arg(long)]
    seed: Option<u32>,
    /// No sound output
    #[arg(long)]
    mute: bool,
    /// Initial window size as a multiple of 640 × 480 [default: 2]
    #[arg(long)]
    scale: Option<u32>,
    /// Presentation scaling mode: `integer` (sharp pixels) or `fit` (fill window)
    #[arg(long, value_enum)]
    scaling: Option<ScalingArg>,
    #[arg(long)]
    fullscreen: bool,
    /// Enable touch-friendly overlays and finger gestures (for testing Android UX on desktop)
    #[arg(long)]
    touch: bool,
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

/// Parses command-line arguments and runs SimPark (windowed or headless `--script`).
pub fn run() -> anyhow::Result<()> {
    logger::init();
    let cli = Cli::parse();
    let headless = cli.script.is_some();
    // Headless `--script` defaults to `--no-config` unless `--config <PATH>` was passed.
    let config_path = if cli.no_config || (headless && cli.config.is_none()) {
        None
    } else {
        cli.config.clone().or_else(config::default_path)
    };
    let user_config = config_path.as_deref().map_or_else(UserConfig::default, UserConfig::load);
    let touch_mode = cli.touch || cfg!(target_os = "android");
    let scaling_fit = cli
        .scaling
        .map(|s| matches!(s, ScalingArg::Fit))
        .or_else(|| (touch_mode && !user_config.scaling_fit).then_some(true));
    let effective = user_config.resolve(&CliOverrides {
        game_dir: cli.game_dir.clone(),
        save_dir: cli.save_dir.clone(),
        scale: cli.scale,
        fullscreen: cli.fullscreen,
        scaling_fit,
    });
    let data = Arc::new(GameData::locate(effective.game_dir.as_deref()).context("game data")?);
    let output = if cli.mute || headless { None } else { Sounds::open_output() };
    let options = Options {
        seed: cli.seed.or_else(|| headless.then_some(1)),
        save_dir: effective.save_dir.clone(),
        load: cli.park.clone(),
        view_size: None,
        log_events: headless,
        scale: effective.scale,
        resizable_park_view: effective.resizable_park_view,
        sound_off: effective.sound_off,
        music_off: effective.music_off,
        rizzo_off: effective.rizzo_off,
        config_path,
        config: user_config,
        touch_mode,
    };
    let shell = Shell::new(Common::new(data, output, options));
    let Some(script) = cli.script else {
        let config = Config {
            title: "SimPark".to_owned(),
            framebuffer: Size::DEFAULT,
            window_scale: effective.scale,
            scaling: if effective.scaling_fit { ScalingMode::Fit } else { ScalingMode::Integer },
            fullscreen: effective.fullscreen,
            exit_on_close: false,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_scaling_flag() {
        let default = Cli::try_parse_from(["park-game"]).unwrap();
        assert_eq!(default.scaling, None);

        let integer = Cli::try_parse_from(["park-game", "--scaling", "integer"]).unwrap();
        assert_eq!(integer.scaling, Some(ScalingArg::Integer));

        let fit = Cli::try_parse_from(["park-game", "--scaling", "fit"]).unwrap();
        assert_eq!(fit.scaling, Some(ScalingArg::Fit));

        drop(Cli::try_parse_from(["park-game", "--scaling", "stretch"]).unwrap_err());
    }
}

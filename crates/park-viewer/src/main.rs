//! Browse SimPark's archives: sprite groups and frames, animation, palettes.
//!
//! Interactive by default; `--screenshot <png>` renders one frame headless instead (same
//! drawing code and GPU pipeline, CPU fallback without a GPU). Controls are listed on the
//! help overlay (H) and in `draw::HELP`.

mod catalog;
mod draw;
mod font;
mod layout;
mod logger;
mod structured;
mod viewer;

use std::io::{self, Write as _};
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use clap::Parser;
use park_platform::headless::{self, Backend, OutputSize, Rendered, Screenshot};
use park_platform::{Config, Pacing, Size};

use crate::catalog::Catalog;
use crate::viewer::{Background, Options, TICK_RATE, View, Viewer};

#[derive(Debug, Parser)]
#[command(about, version)]
#[expect(clippy::struct_excessive_bools, reason = "independent command-line switches")]
struct Cli {
    #[arg(long, help = "Game directory [default: $SIMPARK_DIR, then ./SIMPARK]")]
    game_dir: Option<PathBuf>,
    /// Archive to open: main, sounds, pda, rizzo, or a file-name prefix
    #[arg(long)]
    archive: Option<String>,
    /// Group ID to select [default: the first sprite group]
    #[arg(long)]
    group: Option<u32>,
    /// Resource type number of that group, where IDs repeat across types (e.g. 1 for the
    /// animation definition of a sprite group) [default: prefer sprites]
    #[arg(long)]
    kind: Option<u32>,
    /// Frame (sprite groups) or entry (other groups) to show, from 0
    #[arg(long, default_value_t = 0)]
    frame: usize,
    /// Palette: screen (the master palette with the system colours, as the game shows it),
    /// master (as stored), grey, or a number from 0
    #[arg(long)]
    palette: Option<String>,
    /// What the main area shows
    #[arg(long, value_enum, default_value_t = View::Sprite)]
    view: View,
    /// Show the help overlay
    #[arg(long)]
    help_overlay: bool,
    /// Start the animation playing
    #[arg(long)]
    play: bool,
    /// Animation speed in frames per second (1-60)
    #[arg(long, default_value_t = 10)]
    fps: u32,
    /// Sprite zoom (1-8)
    #[arg(long, default_value_t = 2)]
    zoom: u32,
    /// Mark the hotspot and the sprite's bounds
    #[arg(long)]
    hotspot: bool,
    #[arg(long, value_enum, default_value_t = Background::Checker)]
    background: Background,
    /// Hide the group list
    #[arg(long)]
    no_list: bool,
    /// Show raw text/hex instead of parsed structured views
    #[arg(long)]
    raw: bool,
    /// Framebuffer size, `WxH`
    #[arg(long, default_value = "640x480", value_parser = parse_size)]
    size: Size,
    /// Initial window size as a multiple of the framebuffer
    #[arg(long, default_value_t = 2)]
    window_scale: u32,
    /// Render one frame headless to this PNG instead of opening a window
    #[arg(long, value_name = "PNG")]
    screenshot: Option<PathBuf>,
    /// Screenshot: integer scale of the framebuffer
    #[arg(long, default_value_t = 1, conflicts_with = "window")]
    scale: u32,
    /// Screenshot: simulate a window of this size, `WxH` (integer scale, letterboxed)
    #[arg(long, value_parser = parse_size)]
    window: Option<Size>,
    /// Screenshot: animation ticks (1/60 s) to run before drawing (with --play)
    #[arg(long, default_value_t = 0)]
    ticks: u32,
    /// Screenshot: render with the CPU reference instead of the GPU
    #[arg(long, conflicts_with = "gpu")]
    cpu: bool,
    /// Screenshot: require the GPU (fail instead of falling back to the CPU)
    #[arg(long)]
    gpu: bool,
}

fn parse_size(s: &str) -> Result<Size, String> {
    let (w, h) = s.split_once(['x', 'X']).ok_or("expected WxH, e.g. 640x480")?;
    let parse = |v: &str| v.trim().parse::<u32>().map_err(|e| format!("{v:?}: {e}"));
    let size = Size::new(parse(w)?, parse(h)?);
    if size.is_empty() { Err("width and height must be positive".to_owned()) } else { Ok(size) }
}

fn main() -> anyhow::Result<()> {
    logger::init();
    let cli = Cli::parse();
    let catalog = Catalog::open(cli.game_dir.as_deref())?;
    let options = Options {
        archive: cli.archive.clone(),
        group: cli.group,
        kind: cli.kind,
        frame: cli.frame,
        palette: cli.palette.clone(),
        view: cli.view,
        help: cli.help_overlay,
        playing: cli.play,
        fps: cli.fps,
        zoom: cli.zoom,
        hotspot: cli.hotspot,
        background: cli.background,
        list: !cli.no_list,
        raw: cli.raw,
    };
    let mut viewer = Viewer::new(catalog, &options)?;
    let config = Config {
        title: "SimPark viewer".to_owned(),
        framebuffer: cli.size,
        window_scale: cli.window_scale,
        pacing: Pacing::fixed(f64::from(TICK_RATE)),
        ..Config::default()
    };
    let Some(path) = cli.screenshot else {
        return park_platform::run(config, viewer).context("viewer window");
    };
    if cli.scale == 0 {
        bail!("--scale must be at least 1");
    }
    let shot = Screenshot {
        path,
        size: cli.window.map_or(OutputSize::Scale(cli.scale), OutputSize::Window),
        backend: match (cli.cpu, cli.gpu) {
            (true, _) => Backend::Cpu,
            (false, true) => Backend::Gpu,
            (false, false) => Backend::Auto,
        },
    };
    let (rendered, size) = headless::capture(&mut viewer, &config, cli.ticks, &shot)
        .with_context(|| shot.path.display().to_string())?;
    let by = match rendered {
        Rendered::Gpu(adapter) => format!("GPU: {adapter}"),
        Rendered::Cpu => "CPU reference".to_owned(),
    };
    let mut out = io::stdout().lock();
    writeln!(out, "{}x{} -> {} ({by})", size.width, size.height, shot.path.display())?;
    Ok(())
}

//! Inspect and extract SimPark's original data files.

mod encode;
mod extract;
mod ini;
mod list;
mod objects;
mod prk;
mod sheet;
mod smk;
mod source;
mod text;

use std::io::{self, BufWriter, Write as _};
use std::path::PathBuf;

use clap::{Parser, Subcommand};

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
    /// List an archive's groups.
    Ls {
        /// `main`, `sounds`, `pda`, `rizzo`, or a path to an .SPD file
        archive: String,
        /// Only groups of this resource type number
        #[arg(long)]
        kind: Option<u32>,
        /// Also list each entry's size
        #[arg(long)]
        entries: bool,
    },
    /// Extract entries: sprites as PNG (in the screen palette), sounds as WAV, text as UTF-8,
    /// palettes (type 4) as .pal + PNG swatch, anything else raw.
    Extract {
        /// `main`, `sounds`, `pda`, `rizzo`, `all`, or a path to an .SPD file
        archive: String,
        /// Output directory (one subdirectory per archive and group)
        out: PathBuf,
        /// Only groups of this resource type number
        #[arg(long)]
        kind: Option<u32>,
        /// Only the group with this ID
        #[arg(long)]
        group: Option<u32>,
        /// 768-byte palette file for sprites, used as is [default: the screen palette, i.e.
        /// the master palette with the Windows system colours]
        #[arg(long)]
        palette: Option<PathBuf>,
    },
    /// Draw all frames of a sprite group (by flat ID, in any archive) into one PNG.
    Sheet {
        /// Sprite group ID, e.g. 5000
        group: u32,
        /// Output PNG
        out: PathBuf,
        /// 768-byte palette file, used as is [default: the screen palette]
        #[arg(long)]
        palette: Option<PathBuf>,
    },
    /// Pretty-print parsed text resources, or check that they all parse.
    Text {
        /// `main`, `pda`, `rizzo`, `all`, or a path to an .SPD file
        archive: String,
        /// Only this resource type (1, 2, 6, 7, 8 or 9)
        kind: Option<u32>,
        /// Only the group with this ID
        id: Option<u32>,
        /// Parse everything, printing only failures, unknown keys and a summary
        #[arg(long)]
        check: bool,
    },
    /// Convert a .DWD sound file to WAV.
    Wav {
        /// Input .DWD file (e.g. BACKGND.DWD)
        input: PathBuf,
        /// Output .wav file
        out: PathBuf,
    },
    /// Write a Smacker video's frames as PNG (or a BMP named .SMK, written as one image).
    Smk {
        /// Input .SMK file
        input: PathBuf,
        /// Output directory (one `frame_NNNN.png` per frame)
        out: PathBuf,
        /// First frame to write
        #[arg(long)]
        first: Option<u32>,
        /// Last frame to write (inclusive)
        #[arg(long)]
        last: Option<u32>,
    },
    /// Show the object table (SIMPARK.SPD type 3): one row per object type.
    Objects {
        /// Only this type number, with every field
        #[arg(long)]
        id: Option<u16>,
        /// Comma-separated values instead of a table
        #[arg(long)]
        csv: bool,
    },
    /// Dump a saved park (.PRK) as text.
    Prk {
        /// The .PRK file
        file: PathBuf,
        /// Also print the terrain as a character map
        #[arg(long)]
        map: bool,
        /// Print every population history ring
        #[arg(long)]
        histories: bool,
    },
    /// Show the parsed SIMPARK.INI and where its paths resolve.
    Ini {
        /// INI file [default: SIMPARK.INI in the game directory]
        file: Option<PathBuf>,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let mut out = BufWriter::new(io::stdout().lock());
    let result = run(cli, &mut out).and_then(|()| Ok(out.flush()?));
    match result {
        Err(e) if is_broken_pipe(&e) => Ok(()),
        other => other,
    }
}

fn run(cli: Cli, out: &mut impl io::Write) -> anyhow::Result<()> {
    let game_dir = cli.game_dir.as_deref();
    match cli.command {
        Command::Ls { archive, kind, entries } => {
            list::run(out, &source::open(game_dir, &archive)?, kind, entries)
        }
        Command::Extract { archive, out: dir, kind, group, palette } => {
            let filter = extract::Filter { kind, group };
            let palette = source::palette(game_dir, palette.as_deref())?;
            for (name, archive) in source::open_many(game_dir, &archive)? {
                let summary = extract::run(&archive, &dir.join(&name), &filter, &palette)?;
                writeln!(out, "{name}: {summary}")?;
            }
            Ok(())
        }
        Command::Sheet { group, out: path, palette } => {
            let data = source::game_data(game_dir)?;
            let frames = sheet::frames(&data, group)?;
            let palette = match palette {
                Some(file) => source::palette(game_dir, Some(&file))?,
                None => data.palette().clone(),
            };
            sheet::write(&frames, &palette, &path)?;
            writeln!(out, "{} frames -> {}", frames.len(), path.display())?;
            Ok(())
        }
        Command::Text { archive, kind, id, check } => {
            let filter = text::Filter { kind, group: id };
            text::run(out, &source::open_many(game_dir, &archive)?, filter, check)
        }
        Command::Wav { input, out: path } => {
            let file = std::fs::read(&input)?;
            let sound = park_formats::dwd::Dwd::parse(&file)?;
            encode::write_wav(&path, &sound)?;
            writeln!(out, "{:.1} s -> {}", sound.duration(), path.display())?;
            Ok(())
        }
        Command::Smk { input, out: dir, first, last } => {
            smk::run(out, &input, &dir, smk::Range { first, last })
        }
        Command::Objects { id, csv } => {
            let format = if csv { objects::Format::Csv } else { objects::Format::Table };
            objects::run(out, &source::open(game_dir, "main")?, id, format)
        }
        Command::Prk { file, map, histories } => {
            prk::run(out, game_dir, &file, prk::Options { map, histories })
        }
        Command::Ini { file } => ini::run(out, game_dir, file.as_deref()),
    }
}

fn is_broken_pipe(e: &anyhow::Error) -> bool {
    e.downcast_ref::<io::Error>().is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
}

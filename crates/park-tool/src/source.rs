//! Resolving archive arguments, the game data and palettes.

use std::path::Path;

use anyhow::{Context as _, bail};
use park_assets::GameData;
use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::palette::Palette;
use park_formats::spd::Archive;

fn named(arg: &str) -> Option<ArchiveName> {
    Some(match arg.to_ascii_lowercase().as_str() {
        "main" | "simpark" => ArchiveName::Main,
        "sounds" | "soundz" => ArchiveName::Sounds,
        "pda" | "computer" => ArchiveName::Pda,
        "rizzo" => ArchiveName::Rizzo,
        _ => return None,
    })
}

fn label(name: ArchiveName) -> &'static str {
    match name {
        ArchiveName::Main => "simpark",
        ArchiveName::Sounds => "soundz",
        ArchiveName::Pda => "computer",
        ArchiveName::Rizzo => "rizzo",
    }
}

fn open_named(game_dir: Option<&Path>, name: ArchiveName) -> anyhow::Result<Archive> {
    let dir = GameDir::locate(game_dir)?;
    let path = dir
        .archive(name)
        .with_context(|| format!("{} not found in {}", name.path(), dir.root().display()))?;
    Ok(Archive::open(&path)?)
}

/// Opens an archive given by name (`main`, `sounds`, `pda`, `rizzo`) or path.
pub fn open(game_dir: Option<&Path>, arg: &str) -> anyhow::Result<Archive> {
    match named(arg) {
        Some(name) => open_named(game_dir, name),
        None if Path::new(arg).is_file() => Ok(Archive::open(Path::new(arg))?),
        None => bail!("{arg:?} is neither an archive name (main, sounds, pda, rizzo) nor a file"),
    }
}

/// Like [`open`], also accepting `all`; returns (output label, archive) pairs.
pub fn open_many(game_dir: Option<&Path>, arg: &str) -> anyhow::Result<Vec<(String, Archive)>> {
    if arg.eq_ignore_ascii_case("all") {
        return ArchiveName::ALL
            .into_iter()
            .map(|name| Ok((label(name).to_owned(), open_named(game_dir, name)?)))
            .collect();
    }
    let label = named(arg).map_or_else(
        || {
            Path::new(arg)
                .file_stem()
                .map_or_else(|| arg.to_owned(), |s| s.to_string_lossy().to_lowercase())
        },
        |name| label(name).to_owned(),
    );
    Ok(vec![(label, open(game_dir, arg)?)])
}

/// The game data (`park_assets::GameData`) of the game directory.
pub fn game_data(game_dir: Option<&Path>) -> anyhow::Result<GameData> {
    Ok(GameData::locate(game_dir)?)
}

/// The palette for sprites: a 768-byte palette file if given (used as is), else the screen
/// palette the game draws with (the master palette with the Windows system colours).
pub fn palette(game_dir: Option<&Path>, file: Option<&Path>) -> anyhow::Result<Palette> {
    if let Some(file) = file {
        let bytes = std::fs::read(file).with_context(|| file.display().to_string())?;
        return Ok(Palette::parse(&bytes)?);
    }
    Ok(game_data(game_dir)?.palette().clone())
}

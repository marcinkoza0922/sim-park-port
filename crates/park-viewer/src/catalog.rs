//! The player's archives and the palettes found in them.

use std::path::Path;

use anyhow::{Context as _, bail};
use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::palette::{PALETTE_LEN, Palette};
use park_formats::spd::{Archive, Group, ResourceType};
use park_formats::sprite::Sprite;

/// One opened `.SPD` file.
#[derive(Debug)]
pub struct Loaded {
    /// File name as shown in the viewer, e.g. `SIMPARK.SPD`.
    pub name: String,
    pub archive: Archive,
}

/// A palette and where it came from.
#[derive(Debug, Clone)]
pub struct PaletteSource {
    /// `master`, `grey`, or `<archive> <group>/<entry>` for palettes inside sprite groups.
    pub name: String,
    pub palette: Palette,
}

/// One frame of a sprite group: its entry index and the decoded image.
#[derive(Debug, Clone)]
pub struct Frame {
    pub entry: usize,
    pub sprite: Sprite,
}

#[derive(Debug)]
pub struct Catalog {
    pub archives: Vec<Loaded>,
    pub palettes: Vec<PaletteSource>,
}

impl Catalog {
    /// Opens every archive present in the game directory.
    pub fn open(game_dir: Option<&Path>) -> anyhow::Result<Self> {
        let dir = GameDir::locate(game_dir)?;
        let mut archives = Vec::new();
        for name in ArchiveName::ALL {
            let Some(path) = dir.archive(name) else { continue };
            let archive = Archive::open(&path).with_context(|| path.display().to_string())?;
            let file = path
                .file_name()
                .map_or_else(|| name.path().to_owned(), |f| f.to_string_lossy().to_uppercase());
            archives.push(Loaded { name: file, archive });
        }
        if archives.is_empty() {
            bail!("no archives found in {}", dir.root().display());
        }
        Ok(Self::from_archives(archives))
    }

    /// Collects the palettes: the master palette (type 4) first, then every 768-byte entry in
    /// a sprite group, then a grey ramp.
    pub fn from_archives(archives: Vec<Loaded>) -> Self {
        let mut palettes = Vec::new();
        for loaded in &archives {
            for (group, index, bytes) in loaded.archive.entries() {
                let Ok(palette) = Palette::parse(bytes) else { continue };
                let has_master = palettes.iter().any(|p: &PaletteSource| p.name == "master");
                let name = if group.kind == ResourceType::PALETTE && group.id == 0 && !has_master {
                    "master".to_owned()
                } else if group.kind == ResourceType::PALETTE || group.kind == ResourceType::SPRITE
                {
                    format!("{} {}/{index}", short(&loaded.name), group.id)
                } else {
                    continue;
                };
                palettes.push(PaletteSource { name, palette });
            }
        }
        // The master palette is the default (a stable sort keeps the rest in archive order).
        palettes.sort_by_key(|p| p.name != "master");
        let grey = std::array::from_fn(|i| [u8::try_from(i).unwrap_or(u8::MAX); 3]);
        palettes.push(PaletteSource { name: "grey".to_owned(), palette: Palette::new(grey) });
        Self { archives, palettes }
    }

    /// Index of the palette named `name` (case-insensitive), or with that position.
    pub fn find_palette(&self, name: &str) -> Option<usize> {
        self.palettes
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
            .or_else(|| name.parse().ok().filter(|&i| i < self.palettes.len()))
    }

    /// Index of the archive named like `name`: `main`, `sounds`, `pda`, `rizzo`, or a prefix
    /// of the file name.
    pub fn find_archive(&self, name: &str) -> Option<usize> {
        let alias = match name.to_ascii_lowercase().as_str() {
            "main" => "SIMPARK",
            "sounds" => "SOUNDZ",
            "pda" => "COMPUTER",
            other => return self.archive_by_prefix(other),
        };
        self.archive_by_prefix(alias)
    }

    fn archive_by_prefix(&self, prefix: &str) -> Option<usize> {
        let prefix = prefix.to_ascii_uppercase();
        self.archives.iter().position(|a| a.name.starts_with(&prefix))
    }
}

/// `SIMPARK.SPD` -> `SIMPARK`.
pub fn short(file: &str) -> &str {
    file.split_once('.').map_or(file, |(stem, _)| stem)
}

/// The decodable, non-empty sprites of a group, in entry order (palettes and empty slots are
/// skipped; a sprite that fails to decode is reported in the second value).
pub fn frames(archive: &Archive, group: &Group) -> (Vec<Frame>, usize) {
    if group.kind != ResourceType::SPRITE {
        return (Vec::new(), 0);
    }
    let mut failed = 0;
    let frames = group
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.is_empty() && e.size() as usize != PALETTE_LEN)
        .filter_map(|(entry, &e)| {
            let sprite = Sprite::parse(archive.bytes(e)).ok();
            failed += usize::from(sprite.is_none());
            Some(Frame { entry, sprite: sprite? })
        })
        .collect();
    (frames, failed)
}

/// A short label for a resource type, for the group list.
pub fn kind_label(kind: ResourceType) -> String {
    match kind {
        ResourceType::SPRITE => "sprite".to_owned(),
        ResourceType::ANIMATION => "anim".to_owned(),
        ResourceType::CALL_TEXT => "text".to_owned(),
        ResourceType::OBJECT_TABLE => "objects".to_owned(),
        ResourceType::PALETTE => "palette".to_owned(),
        ResourceType::SOUND => "sound".to_owned(),
        ResourceType::ENCYCLOPEDIA => "encyc".to_owned(),
        ResourceType::EMAIL => "email".to_owned(),
        ResourceType::RIZZO_MOUTH => "mouth".to_owned(),
        ResourceType::RIZZO_GESTURE => "gesture".to_owned(),
        ResourceType::RIZZO_VOICE => "voice".to_owned(),
        other => format!("type {}", other.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use park_formats::spd::Builder;

    fn palette_bytes(fill: u8) -> Vec<u8> {
        vec![fill; PALETTE_LEN]
    }

    #[test]
    fn finds_master_and_embedded_palettes() {
        let mut b = Builder::new();
        b.group(ResourceType::SPRITE, 7, vec![None, Some(palette_bytes(3))]);
        b.group(ResourceType::PALETTE, 0, vec![Some(palette_bytes(1))]);
        let archive = Archive::parse(b.build()).unwrap();
        let catalog = Catalog::from_archives(vec![Loaded { name: "SIMPARK.SPD".into(), archive }]);
        let names: Vec<&str> = catalog.palettes.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["master", "SIMPARK 7/1", "grey"]);
        assert_eq!(catalog.palettes[0].palette.color(0), [1, 1, 1]);
        assert_eq!(catalog.find_palette("simpark 7/1"), Some(1));
        assert_eq!(catalog.find_palette("2"), Some(2));
        assert_eq!(catalog.find_palette("9"), None);
        assert_eq!(catalog.find_archive("main"), Some(0));
        assert_eq!(catalog.find_archive("simp"), Some(0));
        assert_eq!(catalog.find_archive("pda"), None);
    }
}

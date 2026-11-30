//! The player's game data (`park_assets::GameData`), its archives as the viewer lists them,
//! and the palettes to view them in.

use std::path::Path;

use anyhow::bail;
use park_assets::GameData;
use park_formats::game_dir::ArchiveName;
use park_formats::palette::Palette;
use park_formats::spd::{Archive, Group, ResourceType};

/// One archive of the game data, as listed in the viewer.
#[derive(Debug)]
pub struct Loaded {
    /// File name as shown in the viewer, e.g. `SIMPARK.SPD`.
    pub name: String,
    pub which: ArchiveName,
}

/// A palette and where it came from.
#[derive(Debug, Clone)]
pub struct PaletteSource {
    /// `screen`, `master`, `grey`, or `<archive> <group>/<entry>` for other type-4 entries.
    pub name: String,
    pub palette: Palette,
}

/// One frame of a sprite group: its entry index and flat sprite ID (group ID + entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub entry: usize,
    pub id: u32,
}

#[derive(Debug)]
pub struct Catalog {
    pub data: GameData,
    /// The archives that hold at least one group, in [`ArchiveName::ALL`] order.
    pub archives: Vec<Loaded>,
    pub palettes: Vec<PaletteSource>,
}

/// Name of the palette the game draws with (master palette plus system colours).
pub const SCREEN: &str = "screen";
/// Name of the master palette as stored in the file (filler in the system-colour entries).
pub const MASTER: &str = "master";

impl Catalog {
    /// Loads the game data from the game directory.
    pub fn open(game_dir: Option<&Path>) -> anyhow::Result<Self> {
        Self::from_data(GameData::locate(game_dir)?)
    }

    /// Lists the archives and collects the palettes: the screen palette first (the default),
    /// then every type-4 entry as stored (the master palette is the only one in the retail
    /// data), then a grey ramp. Only type 4 holds palettes: 768-byte sprites are sprites.
    pub fn from_data(data: GameData) -> anyhow::Result<Self> {
        let archives: Vec<Loaded> = ArchiveName::ALL
            .into_iter()
            .filter(|&which| !data.archive(which).groups().is_empty())
            .map(|which| Loaded { name: file_name(&data, which), which })
            .collect();
        if archives.is_empty() {
            bail!("the game data has no groups");
        }
        let mut palettes =
            vec![PaletteSource { name: SCREEN.to_owned(), palette: data.palette().clone() }];
        for loaded in &archives {
            let archive = data.archive(loaded.which);
            for (group, index, bytes) in archive.entries() {
                if group.kind != ResourceType::PALETTE {
                    continue;
                }
                let Ok(palette) = Palette::parse(bytes) else { continue };
                let is_master = loaded.which == ArchiveName::Main
                    && group.id == park_assets::MASTER_PALETTE_ID
                    && index == 0;
                let name = if is_master {
                    MASTER.to_owned()
                } else {
                    format!("{} {}/{index}", short(&loaded.name), group.id)
                };
                palettes.push(PaletteSource { name, palette });
            }
        }
        let grey = std::array::from_fn(|i| [u8::try_from(i).unwrap_or(u8::MAX); 3]);
        palettes.push(PaletteSource { name: "grey".to_owned(), palette: Palette::new(grey) });
        Ok(Self { data, archives, palettes })
    }

    pub fn archive(&self, loaded: &Loaded) -> &Archive {
        self.data.archive(loaded.which)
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

    /// The decodable, non-empty sprites of a group, in entry order (empty slots are skipped;
    /// a sprite that fails to decode is counted in the second value).
    pub fn frames(&self, group: &Group) -> (Vec<Frame>, usize) {
        if group.kind != ResourceType::SPRITE {
            return (Vec::new(), 0);
        }
        let mut failed = 0;
        let frames = (0..group.entries.len())
            .filter_map(|entry| {
                let id = group.id.checked_add(u32::try_from(entry).ok()?)?;
                if !self.data.has_sprite(id) {
                    return None;
                }
                let decoded = self.data.sprite(id).is_some();
                failed += usize::from(!decoded);
                decoded.then_some(Frame { entry, id })
            })
            .collect();
        (frames, failed)
    }
}

/// The archive's file name in upper case (`SIMPARK.SPD`), as found on disk when known.
fn file_name(data: &GameData, which: ArchiveName) -> String {
    let path = data.dir().and_then(|dir| dir.archive(which));
    let name = path.as_deref().and_then(Path::file_name).map(|f| f.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| {
        Path::new(which.path())
            .file_name()
            .map_or_else(String::new, |f| f.to_string_lossy().into_owned())
    });
    name.to_uppercase()
}

/// `SIMPARK.SPD` -> `SIMPARK`.
pub fn short(file: &str) -> &str {
    file.split_once('.').map_or(file, |(stem, _)| stem)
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
    use park_formats::palette::PALETTE_LEN;
    use park_formats::spd::Builder;

    use super::*;

    fn data(build: impl FnOnce(&mut Builder)) -> GameData {
        let mut b = Builder::new();
        b.group(ResourceType::OBJECT_TABLE, 1, Vec::new());
        build(&mut b);
        let main = Archive::parse(b.build()).unwrap();
        let empty = || Archive::parse(Builder::new().build()).unwrap();
        GameData::from_archives([main, empty(), empty(), empty()]).unwrap()
    }

    #[test]
    fn screen_palette_first_and_only_type_4_entries_are_palettes() {
        let data = data(|b| {
            b.group(ResourceType::SPRITE, 7, vec![None, Some(vec![3; PALETTE_LEN])]);
            b.group(ResourceType::PALETTE, 0, vec![Some(vec![1; PALETTE_LEN])]);
        });
        let catalog = Catalog::from_data(data).unwrap();
        let names: Vec<&str> = catalog.palettes.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["screen", "master", "grey"]);
        assert_eq!(catalog.palettes[0].palette.color(255), [255, 255, 255], "system colour");
        assert_eq!(catalog.palettes[1].palette.color(255), [1, 1, 1], "as stored");
        assert_eq!(catalog.palettes[0].palette.color(100), [1, 1, 1]);
        assert_eq!(catalog.find_palette("MASTER"), Some(1));
        assert_eq!(catalog.find_palette("2"), Some(2));
        assert_eq!(catalog.find_palette("9"), None);
        assert_eq!(catalog.find_archive("main"), Some(0));
        assert_eq!(catalog.find_archive("simp"), Some(0));
        assert_eq!(catalog.find_archive("pda"), None, "empty archives are not listed");
    }
}

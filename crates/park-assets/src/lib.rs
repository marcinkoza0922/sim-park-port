//! The player's SimPark data, loaded once and shared by the game, the renderer and the tools.
//!
//! [`GameData`] opens the four archives, builds the screen palette (the master palette with
//! the Windows system colours in entries 0–9 and 246–255), parses the object table and the
//! animation definitions, and looks up sprites, sounds and other resources by **flat ID**:
//! group ID + entry index, the numbering the game itself uses
//! (`docs/research/behaviour/interface.md`, Sprite IDs).
//!
//! Sprites are decoded on first use and cached; `GameData` is `Sync`, so one instance can be
//! shared behind an `Arc`.

mod cursors;
mod flat;
mod system_colours;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use park_formats::anim_def::{self, AnimDef};
use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::object_table::ObjectTable;
use park_formats::palette::Palette;
use park_formats::spd::{Archive, ResourceType};
use park_formats::sprite::Sprite;

pub use flat::FlatIndex;
pub use park_formats::pe_cursor::CursorImage;
pub use system_colours::{SYSTEM_COLOURS, with_system_colours};

/// Flat ID of the master palette (`SIMPARK.SPD`, type 4).
pub const MASTER_PALETTE_ID: u32 = 0;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} not found in the game directory")]
    MissingArchive(&'static str),
    #[error("{what}: {source}")]
    Format { what: String, source: park_formats::Error },
    #[error("{0}")]
    Missing(String),
}

impl Error {
    fn format(what: impl Into<String>) -> impl FnOnce(park_formats::Error) -> Self {
        let what = what.into();
        move |source| Self::Format { what, source }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// All game data, loaded from one game directory.
#[derive(Debug)]
pub struct GameData {
    /// `None` for data built from in-memory archives.
    dir: Option<GameDir>,
    /// In [`ArchiveName::ALL`] order.
    archives: [Archive; 4],
    index: FlatIndex,
    palette: Palette,
    objects: ObjectTable,
    /// Every animation definition, keyed by flat ID (type 1).
    anim_defs: BTreeMap<u32, AnimDef>,
    /// One slot per sprite flat ID (type 0, all archives), decoded on first use.
    sprites: BTreeMap<u32, OnceLock<Option<Sprite>>>,
    /// Decoded tool cursors from `SIMPARK.EXE`, keyed by `RT_GROUP_CURSOR` ID.
    cursors: BTreeMap<u16, CursorImage>,
}

impl GameData {
    /// Opens and indexes everything. Fails if an archive is missing or the palette, object
    /// table or an animation definition doesn't parse.
    pub fn load(dir: GameDir) -> Result<Self> {
        let archives = ArchiveName::ALL.map(|name| {
            let path = dir.archive(name).ok_or_else(|| Error::MissingArchive(name.path()))?;
            Archive::open(&path).map_err(Error::format(name.path()))
        });
        let [main, sounds, pda, rizzo] = archives;
        let mut data = Self::from_archives([main?, sounds?, pda?, rizzo?])?;
        data.cursors = cursors::load_cursors(&dir);
        data.dir = Some(dir);
        Ok(data)
    }

    /// Builds the data from archives already in memory, in [`ArchiveName::ALL`] order (main,
    /// sounds, PDA, Rizzo). Tests use it with synthetic archives (`spd::Builder`); the main
    /// archive needs a palette (type 4 ID 0) and an object table (type 3 group 1, which may
    /// be empty).
    pub fn from_archives(archives: [Archive; 4]) -> Result<Self> {
        let index = FlatIndex::new(&archives);

        let main = &archives[0];
        let raw = main
            .get(ResourceType::PALETTE, MASTER_PALETTE_ID, 0)
            .ok_or_else(|| Error::Missing("master palette (SIMPARK.SPD type 4 ID 0)".into()))?;
        let palette =
            with_system_colours(&Palette::parse(raw).map_err(Error::format("master palette"))?);
        let objects = ObjectTable::from_archive(main).map_err(Error::format("object table"))?;

        let mut anim_defs = BTreeMap::new();
        for id in index.ids(ResourceType::ANIMATION) {
            let Some(bytes) = index.get(&archives, ResourceType::ANIMATION, id) else { continue };
            let def = AnimDef::parse(bytes)
                .map_err(Error::format(format!("animation definition {id}")))?;
            anim_defs.insert(id, def);
        }
        let sprites =
            index.ids(ResourceType::SPRITE).map(|id| (id, OnceLock::new())).collect();
        Ok(Self {
            dir: None,
            archives,
            index,
            palette,
            objects,
            anim_defs,
            sprites,
            cursors: BTreeMap::new(),
        })
    }

    /// Finds the game directory (`--game-dir`, `$SIMPARK_DIR`, then `./SIMPARK`) and loads it.
    pub fn locate(explicit: Option<&std::path::Path>) -> Result<Self> {
        let dir = GameDir::locate(explicit).map_err(|e| Error::Missing(e.to_string()))?;
        Self::load(dir)
    }

    /// The game directory, `None` for data built by [`Self::from_archives`].
    pub fn dir(&self) -> Option<&GameDir> {
        self.dir.as_ref()
    }

    pub fn archive(&self, name: ArchiveName) -> &Archive {
        let i = ArchiveName::ALL.iter().position(|&n| n == name).unwrap_or(0);
        self.archives.get(i).unwrap_or(&self.archives[0])
    }

    /// The flat-ID index over all four archives.
    pub fn index(&self) -> &FlatIndex {
        &self.index
    }

    /// The screen palette: the master palette with the system colours substituted
    /// (`docs/research/behaviour/park-rendering.md` §1). Colours are RGB.
    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    pub fn objects(&self) -> &ObjectTable {
        &self.objects
    }

    /// The bytes of resource `kind` with flat ID `id`, from whichever archive holds it.
    /// `None` for a missing ID or an empty slot.
    pub fn resource(&self, kind: ResourceType, id: u32) -> Option<&[u8]> {
        self.index.get(&self.archives, kind, id)
    }

    /// Whether sprite `id` exists and is non-empty, without decoding it. This is the
    /// "resource exists" test the game uses for seasonal, dead and card images.
    pub fn has_sprite(&self, id: u32) -> bool {
        self.resource(ResourceType::SPRITE, id).is_some()
    }

    /// Sprite `id`, decoded on first use. `None` if it's missing, empty or corrupt.
    pub fn sprite(&self, id: u32) -> Option<&Sprite> {
        let slot = self.sprites.get(&id)?;
        slot.get_or_init(|| {
            self.resource(ResourceType::SPRITE, id).and_then(|bytes| Sprite::parse(bytes).ok())
        })
        .as_ref()
    }

    /// The animation definition with flat ID `id` (type 1).
    pub fn anim_def(&self, id: u32) -> Option<&AnimDef> {
        self.anim_defs.get(&id)
    }

    /// The animation definition of object type `object_type` (0 = visitor), at
    /// 30000 + 50 · *N*.
    pub fn anim_def_for(&self, object_type: u16) -> Option<&AnimDef> {
        self.anim_def(anim_def::group_id(u32::from(object_type))?)
    }

    /// All animation definitions by flat ID.
    pub fn anim_defs(&self) -> &BTreeMap<u32, AnimDef> {
        &self.anim_defs
    }

    /// Raw DWD bytes of sound `number` (`SOUNDZ.SPD`, type 5).
    pub fn sound(&self, number: u32) -> Option<&[u8]> {
        self.resource(ResourceType::SOUND, number)
    }

    /// Raw DWD bytes of Rizzo voice clip `number` (`RIZZO.SPD`, type 10).
    pub fn rizzo_voice(&self, number: u32) -> Option<&[u8]> {
        self.resource(ResourceType::RIZZO_VOICE, number)
    }

    /// Decoded tool cursor `id` from `SIMPARK.EXE` (`RT_GROUP_CURSOR`), if present.
    pub fn cursor(&self, id: u16) -> Option<&CursorImage> {
        self.cursors.get(&id)
    }

    /// All decoded cursors loaded from `SIMPARK.EXE`, keyed by `RT_GROUP_CURSOR` ID.
    /// Empty when `SIMPARK.EXE` is absent or for in-memory archives.
    pub fn cursors(&self) -> &BTreeMap<u16, CursorImage> {
        &self.cursors
    }
}

#[cfg(test)]
mod tests {
    use park_formats::spd::Builder;

    use super::*;

    fn archive(build: impl FnOnce(&mut Builder)) -> Archive {
        let mut b = Builder::new();
        build(&mut b);
        Archive::parse(b.build()).unwrap()
    }

    #[test]
    fn builds_from_synthetic_archives() {
        let main = archive(|b| {
            let mut palette = vec![0u8; 768];
            palette[3 * 20..3 * 20 + 3].copy_from_slice(&[1, 2, 3]); // stored blue, green, red
            b.group(ResourceType::PALETTE, 0, vec![Some(palette)]);
            b.group(ResourceType::OBJECT_TABLE, 1, Vec::new());
        });
        let empty = || archive(|_| {});
        let data = GameData::from_archives([main, empty(), empty(), empty()]).unwrap();
        assert_eq!(data.palette().color(20), [3, 2, 1]);
        assert_eq!(data.palette().color(255), [255, 255, 255]);
        assert!(data.objects().is_empty());
        assert!(data.dir().is_none());
        assert!(data.sprite(3001).is_none());
        assert!(data.cursors().is_empty());
        assert!(data.cursor(30).is_none());
    }
}

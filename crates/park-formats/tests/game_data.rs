//! Checks the parsers against the player's game files. Skipped when no game directory is found
//! (`$SIMPARK_DIR`, or `SIMPARK/` at the workspace root).

use std::path::Path;

use park_formats::dwd::Dwd;
use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::palette::{PALETTE_LEN, Palette};
use park_formats::spd::{Archive, ResourceType};
use park_formats::sprite::Sprite;
use park_formats::text;

fn game_dir() -> Option<GameDir> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()
}

macro_rules! require_game_dir {
    () => {
        match game_dir() {
            Some(dir) => dir,
            None => {
                eprintln!("skipped: no SimPark files found");
                return;
            }
        }
    };
}

#[expect(clippy::panic, clippy::unwrap_used, reason = "test helper: failing is the point")]
fn open(dir: &GameDir, name: ArchiveName) -> Archive {
    let path = dir.archive(name).unwrap_or_else(|| panic!("{name:?} archive missing"));
    Archive::open(&path).unwrap()
}

#[test]
fn every_entry_of_every_archive_decodes() {
    let dir = require_game_dir!();
    let (mut sprites, mut palettes, mut sounds, mut texts) = (0, 0, 0, 0);
    for name in ArchiveName::ALL {
        let archive = open(&dir, name);
        for (group, index, bytes) in archive.entries() {
            let at = format!("{name:?} {} {} [{index}]", group.kind, group.id);
            match group.kind {
                ResourceType::SPRITE | ResourceType::PALETTE if bytes.len() == PALETTE_LEN => {
                    Palette::parse(bytes).unwrap();
                    palettes += 1;
                }
                ResourceType::SPRITE => {
                    Sprite::parse(bytes).unwrap_or_else(|e| panic!("{at}: {e}"));
                    sprites += 1;
                }
                ResourceType::SOUND | ResourceType::RIZZO_VOICE => {
                    Dwd::parse(bytes).unwrap_or_else(|e| panic!("{at}: {e}"));
                    sounds += 1;
                }
                kind if kind.is_text() => {
                    assert!(!text::decode(bytes).contains('\u{FFFD}'), "{at}: undefined character");
                    texts += 1;
                }
                ResourceType::OBJECT_TABLE => {}
                other => panic!("{at}: unexpected type {other}"),
            }
        }
    }
    eprintln!("{sprites} sprites, {palettes} palettes, {sounds} sounds, {texts} texts");
    assert!(sprites > 0 && palettes > 0 && sounds > 0 && texts > 0);
}

#[test]
fn background_music_decodes() {
    let dir = require_game_dir!();
    let path = dir.resolve("BACKGND.DWD").unwrap();
    let file = std::fs::read(path).unwrap();
    let music = Dwd::parse(&file).unwrap();
    assert!(music.duration() > 1.0);
}

#[test]
fn main_archive_has_the_master_palette() {
    let dir = require_game_dir!();
    let archive = open(&dir, ArchiveName::Main);
    let bytes = archive.get(ResourceType::PALETTE, 0, 0).unwrap();
    Palette::parse(bytes).unwrap();
}

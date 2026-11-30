//! Parses every structured text resource in the player's files and checks the cross-references
//! the spec describes. Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at
//! the workspace root).

use std::collections::BTreeMap;
use std::path::Path;

use park_formats::anim_def::{self, AnimDef, Frames};
use park_formats::call_text::identify::Outcome;
use park_formats::call_text::{self, Resource};
use park_formats::email::Email;
use park_formats::encyclopedia::Page;
use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::rizzo_script::{Script, Track};
use park_formats::spd::{Archive, ResourceType};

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

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn open(dir: &GameDir, name: ArchiveName) -> Archive {
    Archive::open(&dir.archive(name).unwrap()).unwrap()
}

/// Whether a non-empty entry of `kind` has this flat ID (group ID + slot index).
fn has_flat(archive: &Archive, kind: ResourceType, flat: u32) -> bool {
    archive.groups().iter().filter(|g| g.kind == kind && g.id <= flat).any(|g| {
        usize::try_from(flat - g.id)
            .ok()
            .and_then(|i| g.entries.get(i))
            .is_some_and(|e| !e.is_empty())
    })
}

#[test]
fn every_text_resource_parses() {
    let dir = require_game_dir!();
    let mut counts = BTreeMap::new();
    let mut failures = Vec::new();
    for name in ArchiveName::ALL {
        let archive = open(&dir, name);
        for (group, index, bytes) in archive.entries() {
            let result = match group.kind {
                ResourceType::ANIMATION => AnimDef::parse(bytes).map(drop),
                ResourceType::CALL_TEXT => Resource::parse(group.id, bytes).map(drop),
                ResourceType::ENCYCLOPEDIA => Page::parse(bytes).map(drop),
                ResourceType::EMAIL => Email::parse(bytes).map(drop),
                ResourceType::RIZZO_MOUTH => Script::parse(bytes, Track::Mouth).map(drop),
                ResourceType::RIZZO_GESTURE => Script::parse(bytes, Track::Gesture).map(drop),
                _ => continue,
            };
            *counts.entry(group.kind.0).or_insert(0) += 1;
            if let Err(e) = result {
                failures.push(format!("{name:?} {} {} [{index}]: {e}", group.kind, group.id));
            }
        }
    }
    eprintln!("parsed per type: {counts:?}");
    assert_eq!(failures, Vec::<String>::new());
    assert_eq!(counts, BTreeMap::from([(1, 90), (2, 32), (6, 132), (7, 104), (8, 135), (9, 135)]));
}

#[test]
fn animation_frames_name_existing_sprites() {
    let dir = require_game_dir!();
    let main = open(&dir, ArchiveName::Main);
    let (mut missing, mut odd_keys) = (Vec::new(), Vec::new());
    for (group, _, bytes) in main.entries().filter(|(g, ..)| g.kind == ResourceType::ANIMATION) {
        let def = AnimDef::parse(bytes).unwrap();
        assert!(anim_def::object_type(group.id).is_some(), "group {}", group.id);
        odd_keys.extend(def.unknown.iter().map(|k| format!("{} unknown {}", group.id, k.key)));
        odd_keys.extend(
            def.inexact.iter().map(|k| format!("{} {} as {}", group.id, k.written, k.read_as)),
        );
        let lists = [&def.toward, &def.away, &def.loop_frames, &def.turn];
        for frame in lists.into_iter().flatten().flat_map(Frames::iter).filter(|&f| f != 0) {
            if !has_flat(&main, ResourceType::SPRITE, def.base_id + frame) {
                missing.push(format!("{} frame {frame}", group.id));
            }
        }
    }
    assert_eq!(missing, Vec::<String>::new());
    assert_eq!(odd_keys, ["35750 Turner as Turn"]);
}

#[test]
fn identifier_trees_point_at_pictures_and_pages() {
    let dir = require_game_dir!();
    let pda = open(&dir, ArchiveName::Pda);
    let group = pda.group(ResourceType::CALL_TEXT, call_text::IDENTIFY_GROUP).unwrap();
    let mut missing = Vec::new();
    for entry in group.entries.iter().filter(|e| !e.is_empty()) {
        let Resource::Identify(tree) = Resource::parse(group.id, pda.bytes(*entry)).unwrap() else {
            panic!("not a tree");
        };
        for node in &tree.nodes {
            match &node.outcome {
                Outcome::Question { answers, .. } => {
                    for answer in answers {
                        if !has_flat(&pda, ResourceType::SPRITE, answer.picture) {
                            missing.push(format!("picture {}", answer.picture));
                        }
                    }
                }
                Outcome::Species { name, object_type } => {
                    if !has_flat(&pda, ResourceType::ENCYCLOPEDIA, 13000 + object_type) {
                        missing.push(format!("page for {object_type} ({name})"));
                    }
                }
            }
        }
    }
    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn rizzo_scripts_pair_up_with_voice_lines() {
    let dir = require_game_dir!();
    let rizzo = open(&dir, ArchiveName::Rizzo);
    let flat_ids = |kind| {
        rizzo
            .entries()
            .filter(|(g, ..)| g.kind == kind)
            .map(|(g, i, _)| g.id + u32::try_from(i).unwrap())
            .collect::<Vec<_>>()
    };
    let mouth = flat_ids(ResourceType::RIZZO_MOUTH);
    assert_eq!(mouth, flat_ids(ResourceType::RIZZO_GESTURE));
    let silent: Vec<_> =
        mouth.iter().filter(|&&id| !has_flat(&rizzo, ResourceType::RIZZO_VOICE, id)).collect();
    assert_eq!(silent, Vec::<&u32>::new());
}

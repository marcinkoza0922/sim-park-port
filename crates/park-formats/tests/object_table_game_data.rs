//! Checks the object table against the player's `SIMPARK.SPD`, and the cross-references the
//! spec describes. Skipped when no game directory is found (`$SIMPARK_DIR`, or `SIMPARK/` at
//! the workspace root).

use std::path::Path;

use park_formats::game_dir::{ArchiveName, GameDir};
use park_formats::object_table::{
    Body, Category, ObjectId, ObjectTable, SpecialKind, food_group, resource,
};
use park_formats::spd::{Archive, ResourceType};
use park_formats::sprite::Sprite;
use park_formats::text;

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn open(name: ArchiveName) -> Option<Archive> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let dir = GameDir::locate(None).or_else(|_| GameDir::new(workspace_copy)).ok()?;
    Some(Archive::open(&dir.archive(name)?).unwrap())
}

/// The non-empty entry with flat resource ID `id` (group ID + entry index).
fn resource(archive: &Archive, kind: ResourceType, id: u32) -> Option<&[u8]> {
    archive
        .groups()
        .iter()
        .filter(|g| g.kind == kind && g.id <= id)
        .find_map(|g| archive.get(kind, g.id, usize::try_from(id - g.id).ok()?))
        .filter(|bytes| !bytes.is_empty())
}

#[test]
fn object_table_parses_and_cross_references() {
    let Some(main) = open(ArchiveName::Main) else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    let pda = open(ArchiveName::Pda).unwrap();
    let table = ObjectTable::from_archive(&main).unwrap();
    assert_eq!(table.len(), 207);

    for rec in table.records() {
        let n: ObjectId = rec.id;
        let at = format!("{n} {}", rec.name);
        assert!(!matches!(rec.special_kind(), SpecialKind::Other(_)), "{at}");
        for number in rec.body.references() {
            assert!(table.resolve(number).is_some(), "{at}: dangling reference {number}");
        }
        if let Some(natural) = rec.body.natural() {
            assert!(natural.breeding_months < 1 << 12, "{at}");
            assert!(natural.food_groups < food_group::INSECTS, "{at}");
            assert!(matches!(natural.disturbance, 0..=4), "{at}");
        }

        // A card picture: buyable. Natural species with a card have a field-guide page.
        let card = resource(&main, ResourceType::SPRITE, resource::card_sprite(n)).is_some();
        let page = resource(&pda, ResourceType::ENCYCLOPEDIA, resource::encyclopedia_page(n));
        if rec.category != Category::PeopleStuff && rec.special_kind() == SpecialKind::Ordinary {
            assert_eq!(card, rec.price() > 0, "{at}");
            assert_eq!(card, page.is_some(), "{at}");
        }
        if let Some(page) = page {
            let title = text::decode(page);
            let title = title.split('*').next().unwrap().trim();
            // Three titles are spelt out more fully ("Rocky Mountain Juniper", "Spiraea").
            let same_start = title.get(..4) == rec.name.get(..4);
            assert!(title.contains(rec.name.as_str()) || same_start, "{at}: {title}");
        }

        // Structures: footprint matches the still image's width (80 px per tile) and the
        // entrance matches the animation definition's EntryTile.
        if let Body::Structure(s) = rec.body {
            if let Some(bytes) = resource(&main, ResourceType::SPRITE, resource::sprite(n)) {
                let width = Sprite::parse(bytes).unwrap().width;
                assert_eq!(u16::from(s.side()), ((width + 40) / 80).max(1), "{at}");
            }
            let anim = main.get(ResourceType::ANIMATION, resource::animation(n), 0);
            let entry = anim.map(text::decode).and_then(|t| {
                t.lines().find_map(|l| l.strip_prefix("EntryTile").map(|v| v.trim().to_owned()))
            });
            if let Some(entry) = entry {
                assert_eq!(entry, format!("{},{}", s.entrance.0, s.entrance.1), "{at}");
            }
        }
    }

    // Growth chains: sapling -> pole -> mature, offspring of the card type is the sapling.
    let elm = table.get(3).unwrap();
    let sapling = table.resolve(elm.body.natural().unwrap().offspring).unwrap();
    assert_eq!(sapling.name, "Am Elm (sap)");
    let pole = table.resolve(sapling.body.growth().unwrap().next_stage).unwrap();
    assert_eq!(table.resolve(pole.body.growth().unwrap().next_stage), Some(elm));
    // The gift objects of the clock-and-money spec.
    let names: Vec<_> =
        [48, 115, 6, 39, 96, 95].map(|n| table.get(n).unwrap().name.as_str()).into();
    assert_eq!(
        names,
        ["Ponderosa Pine", "Moose", "Quaking Aspen", "Red Maple", "Shooting Star", "Sedge"]
    );
}

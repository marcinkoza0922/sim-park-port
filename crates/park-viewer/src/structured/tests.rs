use park_formats::call_text::{CALL_GROUP, CREDITS_GROUP, IDENTIFY_GROUP};
use park_formats::object_table::{ObjectTable, food_group, rainfall, terrain};

use super::*;

fn lines_text(entry: &FormattedEntry) -> Vec<&str> {
    match &entry.content {
        BodyContent::Lines(lines) => lines.iter().map(|l| l.text.as_str()).collect(),
        BodyContent::Hex { .. } => panic!("expected Lines, got Hex"),
    }
}

fn joined(entry: &FormattedEntry) -> String {
    lines_text(entry).join("\n")
}

fn make_object_record(id: u16, kind: u16, name: &str, body: &[u8]) -> Vec<u8> {
    let mut out = id.to_le_bytes().to_vec();
    out.extend_from_slice(&kind.to_le_bytes());
    out.push(u8::try_from(name.len()).unwrap());
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(body);
    out
}

fn common_bytes(category: u8, terrain_mask: u8, price: u16) -> Vec<u8> {
    let mut out = vec![category, terrain_mask];
    out.extend_from_slice(&price.to_le_bytes());
    out.extend_from_slice(&200u16.to_le_bytes()); // lifespan
    out.extend_from_slice(&[5, 0, 2, 40]); // vigor, unused, appetite, max_health
    out
}

fn natural_bytes(offspring: u32, attracts: u32) -> Vec<u8> {
    let mut out = 0x0007u16.to_le_bytes().to_vec(); // Jan, Feb, Mar
    out.extend_from_slice(&[1, 3]); // alt_breed, brood_size
    out.extend_from_slice(&offspring.to_le_bytes());
    out.extend_from_slice(&(food_group::BERRIES | food_group::SEEDS).to_le_bytes());
    out.extend_from_slice(&[30, rainfall::DRY | rainfall::MODERATE, 2]);
    out.extend_from_slice(&attracts.to_le_bytes());
    out
}

#[test]
fn formats_animation_def_parsed_and_raw() {
    let raw =
        b"Animal\r\nBaseID\t500\r\nSpeed\t4\r\nToward\t1..6\r\nAway\t7..12\r\nTurn\t13,15\r\n";
    let parsed = format_entry(ResourceType::ANIMATION, 30000, raw, false, 60, None);
    assert_eq!(parsed.mode, DisplayMode::Parsed);
    let text = joined(&parsed);
    assert!(text.contains("Animal animation"), "{text}");
    assert!(text.contains("BaseID:      500"), "{text}");
    assert!(text.contains("Object type: 0 (Visitor)"), "{text}");
    assert!(text.contains("Toward       1..6 (6 frames)"), "{text}");
    assert!(text.contains("Turn         13,15 (2 frames)"), "{text}");

    let raw_view = format_entry(ResourceType::ANIMATION, 30000, raw, true, 60, None);
    assert_eq!(raw_view.mode, DisplayMode::Raw);
    assert_eq!(lines_text(&raw_view)[0], "Animal");
    assert_eq!(lines_text(&raw_view)[1], "BaseID    500");
}

#[test]
fn formats_call_text_credits_and_identify_tree() {
    let call =
        format_entry(ResourceType::CALL_TEXT, CALL_GROUP, b"cheep cheep\r\n", false, 50, None);
    assert_eq!(call.mode, DisplayMode::Parsed);
    assert!(joined(&call).contains("Call text\ncheep cheep"));

    let credits = format_entry(
        ResourceType::CALL_TEXT,
        CREDITS_GROUP,
        b"SimPark\r\n\r\n  Designed by Maxis\r\n",
        false,
        50,
        None,
    );
    assert_eq!(credits.mode, DisplayMode::Parsed);
    let text = joined(&credits);
    assert!(text.contains("Credits (3 lines)"), "{text}");
    assert!(text.contains("  Designed by Maxis"), "{text}");

    let tree_src = b"IdentaTree\r\n@\r\nIt is a creature.\r\nHas wings?\r\n100/Yes\r\n101/No\r\n\
        @0\r\nIt has <wings/X/1>.\r\n!Robin/127\r\n@1\r\nIt has <no wings/x/1>.\r\n!Fox/101\r\n";
    let tree = format_entry(ResourceType::CALL_TEXT, IDENTIFY_GROUP, tree_src, false, 60, None);
    assert_eq!(tree.mode, DisplayMode::Parsed);
    let text = joined(&tree);
    assert!(text.contains("Identa-Species tree (3 nodes)"), "{text}");
    assert!(text.contains("@root It is a creature."), "{text}");
    assert!(text.contains("? Has wings?"), "{text}");
    assert!(text.contains("0: Yes (pic 100)"), "{text}");
    assert!(text.contains("= Robin (type 127, page 13127)"), "{text}");
    assert!(text.contains("= Fox (type 101, page 13101)"), "{text}");
}

#[test]
fn formats_object_records_and_toggles_to_hex() {
    let mut tree_body = common_bytes(0x01, terrain::LAND, 25);
    tree_body.extend(natural_bytes(1, 2));
    tree_body.extend_from_slice(&120u32.to_le_bytes()); // growth_age
    tree_body.extend_from_slice(&0u32.to_le_bytes()); // next_stage
    tree_body.push(0);
    let tree_rec = make_object_record(1, 0, "Oak", &tree_body);

    let mut bird_body = common_bytes(0xA0, terrain::LAND | terrain::SHALLOW, 50);
    bird_body.extend(natural_bytes(2, 0));
    bird_body.extend_from_slice(&(food_group::INSECTS | food_group::SEEDS).to_le_bytes());
    let bird_rec = make_object_record(2, 0, "Jay", &bird_body);

    let mut struct_body = common_bytes(0x08, terrain::LAND, 100);
    struct_body.extend_from_slice(&[3, 1, 2, 0xFF, 0]);
    let struct_rec = make_object_record(3, 0, "Tent", &struct_body);

    let table =
        ObjectTable::parse([tree_rec.as_slice(), bird_rec.as_slice(), struct_rec.as_slice()])
            .unwrap();

    let tree = format_entry(ResourceType::OBJECT_TABLE, 1, &tree_rec, false, 60, Some(&table));
    assert_eq!(tree.mode, DisplayMode::Parsed);
    let text = joined(&tree);
    assert!(text.contains("Object #1: Oak"), "{text}");
    assert!(text.contains("Cold limit:  -20 F (raw 30)"), "{text}");
    assert!(text.contains("Breeding:    Jan, Feb, Mar; brood 3 (alternate)"), "{text}");
    assert!(text.contains("Attracts:    #2 (Jay)"), "{text}");
    assert!(text.contains("Growth:      120 wk -> none (mature)"), "{text}");

    let bird = format_entry(ResourceType::OBJECT_TABLE, 1, &bird_rec, false, 60, Some(&table));
    let text = joined(&bird);
    assert!(text.contains("Category:    bird (flies)"), "{text}");
    assert!(text.contains("Diet:        seeds, insects"), "{text}");

    let tent = format_entry(ResourceType::OBJECT_TABLE, 1, &struct_rec, false, 60, Some(&table));
    let text = joined(&tent);
    assert!(text.contains("Footprint:   3x3   Visitor draw: 1"), "{text}");
    assert!(text.contains("Entrance:    dx=2, dy=-1"), "{text}");

    let raw = format_entry(ResourceType::OBJECT_TABLE, 1, &struct_rec, true, 60, Some(&table));
    assert_eq!(raw.mode, DisplayMode::Raw);
    assert!(matches!(raw.content, BodyContent::Hex { total_rows } if total_rows >= 2));
}

#[test]
fn formats_encyclopedia_email_and_rizzo_scripts() {
    let page = b"Quaking Aspen\r\n*\r\nPopulus tremuloides\r\n*\r\nA tall deciduous tree with \
        shimmering leaves that flutter in the slightest breeze.\r\n*\r\nGrows in cool upland \
        soils.\r\n*\r\nI Attract\r\nBeaver\r\nRuffed Grouse\r\n*\r\n";
    let parsed = format_entry(ResourceType::ENCYCLOPEDIA, 13001, page, false, 40, None);
    assert_eq!(parsed.mode, DisplayMode::Parsed);
    let lines = lines_text(&parsed);
    assert_eq!(lines[0], "Quaking Aspen");
    assert_eq!(lines[1], "Populus tremuloides");
    assert!(lines.iter().all(|l| l.chars().count() <= 40), "wrapped to width: {lines:#?}");
    assert!(joined(&parsed).contains("  - Beaver"));

    let email = b"?\r\nRanger Rizzo\r\nPark Check\r\nHow is the park?||Let us take a look!\r\n\r\n";
    let parsed_email = format_entry(ResourceType::EMAIL, 100, email, false, 50, None);
    assert_eq!(parsed_email.mode, DisplayMode::Parsed);
    let text = joined(&parsed_email);
    assert!(text.contains("Email (Question)"), "{text}");
    assert!(text.contains("From:    Ranger Rizzo"), "{text}");
    assert!(text.contains("Subject: Park Check"), "{text}");
    assert!(text.contains("How is the park?\n\nLet us take a look!"), "{text}");

    let mouth =
        format_entry(ResourceType::RIZZO_MOUTH, 100, b"R0,W5,R3,W10,E\r\n", false, 50, None);
    assert_eq!(mouth.mode, DisplayMode::Parsed);
    let text = joined(&mouth);
    assert!(text.contains("Rizzo Mouth script (4 tokens)"), "{text}");
    assert!(text.contains("R: 2   W: 2 (total wait 15)"), "{text}");
    assert!(text.contains("R0, W5, R3, W10, E"), "{text}");

    let gesture = format_entry(ResourceType::RIZZO_GESTURE, 100, b"S1,R2,W4,S0,E", false, 50, None);
    assert_eq!(gesture.mode, DisplayMode::Parsed);
    assert!(joined(&gesture).contains("S: 2"));
}

#[test]
fn malformed_entries_fall_back_to_raw_and_empty_is_labeled() {
    let bad = b"not a valid encyclopedia page\r\nline two";
    let fallback = format_entry(ResourceType::ENCYCLOPEDIA, 13001, bad, false, 60, None);
    assert_eq!(fallback.mode, DisplayMode::Fallback);
    let lines = lines_text(&fallback);
    assert!(lines[0].contains("parse error"), "{lines:?}");
    assert!(lines.contains(&"not a valid encyclopedia page"), "{lines:?}");
    assert!(lines.contains(&"line two"), "{lines:?}");

    let bad_obj = b"\x01\x02";
    let obj_fallback = format_entry(ResourceType::OBJECT_TABLE, 1, bad_obj, false, 60, None);
    assert_eq!(obj_fallback.mode, DisplayMode::Fallback);
    assert!(joined(&obj_fallback).contains("0000 01 02"));

    let empty = format_entry(ResourceType::EMAIL, 100, b"", false, 60, None);
    assert_eq!(lines_text(&empty), ["(empty entry)"]);

    let sound =
        format_entry(ResourceType::SOUND, 20000, &[0xDE, 0xAD, 0xBE, 0xEF], false, 60, None);
    assert_eq!(sound.mode, DisplayMode::Raw);
    assert_eq!(sound.line_count(), 1);
    assert_eq!(hex_row(&[0xDE, 0xAD, 0xBE, 0xEF], 0).as_deref(), Some("0000 de ad be ef"));
    assert_eq!(hex_row(&[0xDE, 0xAD, 0xBE, 0xEF], 1), None);
}

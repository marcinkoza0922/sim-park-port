//! Animation definition seeds (`docs/formats/text-resources.md#animation-definitions-type-1`):
//! both kinds, every keyword, comments, inexact and unknown keys, and the rejections.

use park_formats::anim_def::AnimDef;

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    AnimDef::parse(data).is_ok()
}

pub fn seeds() -> Vec<Seed> {
    let valid = [
        (
            "animal",
            "Animal\r\nBaseID 500\r\nSimple 1\r\nSpeed  3\r\nToward 1..8\r\nAway   9..16\r\n",
        ),
        (
            "animal-turn",
            "Animal\r\nBaseID 600\r\nSpeed 2 \r\nToward 1..4\r\nAway 5..8\r\n;Turn 0,0,11,12\r\n\
             Turn 9,9,11,12,13,13,15,16\r\n\r\n\r\n",
        ),
        (
            "building",
            "Building ; note\r\nBaseID  700\r\nAltBase 700\r\nEntryTile  -1,2\r\nExitTile 1,1\r\n\
             LLinger 7\r\nToward  1..3,3,4..6\r\nAway    7..9\r\nLoop    10,10,11..12\r\n",
        ),
        ("absolute-ids", "Building\r\nBaseID 0\r\nToward 00100..00115 ; tiles\r\nAway 900..902"),
        ("inexact-keys", "Animal\nbaseid 1\nTurner 1,2\nEntryTilX 0,1\nLOOP 0\n"),
        ("unknown-key", "Animal\nBaseID 1\nWobble 3\nFlag\n"),
        ("comments-only-after", "Animal\nBaseID 1\n; one\n;\n; two\n"),
    ];
    let invalid = [
        ("empty", ""),
        ("no-kind", "BaseID 1\n"),
        ("no-base", "Animal\nSpeed 1\n"),
        ("twice", "Animal\nBaseID 1\nBaseID 1\n"),
        ("descending", "Animal\nBaseID 1\nToward 5..1\n"),
        ("bad-tile", "Building\nBaseID 1\nEntryTile 1\n"),
        ("big-number", "Animal\nBaseID 4294967296\n"),
    ];
    valid
        .into_iter()
        .map(|(name, text)| Seed::valid(name, text.as_bytes().to_vec()))
        .chain(
            invalid.into_iter().map(|(name, text)| Seed::invalid(name, text.as_bytes().to_vec())),
        )
        .collect()
}

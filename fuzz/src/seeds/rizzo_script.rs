//! Rizzo script seeds (`docs/formats/text-resources.md#rizzo-scripts-types-8-and-9`): mouth
//! and gesture token streams, and the rejections. The target parses each input as both tracks,
//! so a seed is accepted when either track accepts it.

use park_formats::rizzo_script::{Script, Track};

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    [Track::Mouth, Track::Gesture].into_iter().any(|t| Script::parse(data, t).is_ok())
}

pub fn seeds() -> Vec<Seed> {
    let valid = [
        ("mouth", "R0,W3,R1,W3,R2,W3,E\r\n\r\n"),
        ("mouth-long", "R0,R1,W1,R4,W1,R3,R1,R4,R14,R3,R0,R3,W2,R1,W12,R3,R4,E\r\n"),
        ("gesture", "S0,R1,W25,S0,R1,W16,S4,R1,W4,E\r\n"),
        ("gesture-spaced", " S2 , S2,\r\nR1,W99 ,E"),
        ("end-only", "E"),
    ];
    let invalid = [
        ("empty", ""),
        ("no-end", "R1,W2\r\n"),
        ("after-end", "R1,E,R2"),
        ("empty-token", "R1,,E"),
        ("unknown-letter", "X1,E"),
        ("no-number", "R,E"),
        ("too-big", "W70000,E"),
    ];
    valid
        .into_iter()
        .map(|(name, text)| Seed::valid(name, text.as_bytes().to_vec()))
        .chain(
            invalid.into_iter().map(|(name, text)| Seed::invalid(name, text.as_bytes().to_vec())),
        )
        .collect()
}

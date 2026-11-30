//! Type-2 seeds (`docs/formats/text-resources.md#type-2-call-text-credits-and-identifier-trees`):
//! call text, credits and identifier trees. The target tries every group's parser, so a seed is
//! accepted when any of them accepts it; the credits parser takes any non-blank text, so broken
//! trees still count as accepted and only blank input is rejected.

use park_formats::call_text::{CALL_GROUP, CREDITS_GROUP, IDENTIFY_GROUP, Resource};

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    [CREDITS_GROUP, IDENTIFY_GROUP, CALL_GROUP]
        .into_iter()
        .any(|g| Resource::parse(g, data).is_ok())
}

const TREE: &[u8] = b"\r\nIdentaTree\r\n\r\n@\r\n\tIt is a gadget.\r\n\tDoes it beep?\r\n\
    \t\t901/Beeps \r\n\t\t902/Silent\r\n\r\n@1\r\n\tIt is a <silent/x/1/> gadget.\r\n\
    \t!Hush Box/ 07\r\n\r\n@0\r\n \tIt is a <beeping/X/1> gadget.\r\n\tIs it loud?\r\n\
    \t\t903/Loud\r\n\t\t904/Quiet\r\n\t\t\r\n\r\n@01\r\n\tIt is a <beeping/x/1> <quiet/X/2> one.\r\n\
    \t!Peeper/121\r\n\r\n@00\r\n\tIt is a <beeping/x/1>, <loud/X/2> one.\r\n        !Klaxon/3\r\n";

pub fn seeds() -> Vec<Seed> {
    let valid: [(&str, &[u8]); 8] = [
        ("call", b"tweet   tweet\r\n"),
        ("call-blank-after", b"hoo-hoo, hoo\r\n\r\n"),
        (
            "credits",
            b"\r\n\r\n\r\nA Game\r\n\xa9 Somebody\r\n\r\nMade by:\r\nA. \x91Person\x92 \r\n\r\n",
        ),
        ("tree", TREE),
        ("tree-missing-child", b"\nIdentaTree\n@\nS\n\tQ?\n\t\t1/A\n\t\t2/B\n@0\nS\n!X/1\n"),
        ("tree-bad-mark", b"\nIdentaTree\n@\nS <a/y/1>\n!X/1\n"),
        ("tree-no-root", b"\nIdentaTree\n@0\nS\n!X/1\n"),
        ("tree-bad-path", b"IdentaTree\n@2\nS\n!X/1\n"),
    ];
    let invalid: [(&str, &[u8]); 2] = [("empty", b""), ("blank-lines", b"\r\n \r\n\t\r\n")];
    valid
        .into_iter()
        .map(|(name, data)| Seed::valid(name, data.to_vec()))
        .chain(invalid.into_iter().map(|(name, data)| Seed::invalid(name, data.to_vec())))
        .collect()
}

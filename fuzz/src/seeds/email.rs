//! Email seeds (`docs/formats/text-resources.md#email-type-7`): both markers, `|` line breaks,
//! extra lines, and the rejections.

use park_formats::email::Email;

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    Email::parse(data).is_ok()
}

pub fn seeds() -> Vec<Seed> {
    let valid = [
        ("message", "*\r\nThe Gardener\r\nHedges\r\nThe hedges are trimmed.\r\n\r\n"),
        ("question", "?\r\nA Neighbour\t\r\nParty\r\nMay we use the lawn? It pays $300.\r\n"),
        ("line-breaks", "*\r\nBoss\r\nWell done\r\nGood work.||P.S. More soon.|Bye\r\n\r\n\r\n"),
        ("extra-line", "*\nBoss\nMess\nClean up.\n\n(note: draft)\n"),
    ];
    let invalid = [
        ("empty", ""),
        ("bad-marker", "!\nA\nB\nC\n"),
        ("no-body", "*\nA\nB\n"),
        ("blank-sender", "?\n\nB\nC\n"),
    ];
    valid
        .into_iter()
        .map(|(name, text)| Seed::valid(name, text.as_bytes().to_vec()))
        .chain(
            invalid.into_iter().map(|(name, text)| Seed::invalid(name, text.as_bytes().to_vec())),
        )
        .collect()
}

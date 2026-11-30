//! Encyclopedia seeds (`docs/formats/text-resources.md#encyclopedia-pages-type-6`): the
//! five-section layout with list variants, and the rejections.

use park_formats::encyclopedia::Page;

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    Page::parse(data).is_ok()
}

pub fn seeds() -> Vec<Seed> {
    let valid = [
        (
            "plant",
            "Bluefin Widget\r\n*\r\nWidgetus caeruleus\r\n*\r\nA made-up plant. \r\n*\r\n\
             It grows anywhere.\r\n*\r\nI Attract\r\nGnomes\r\nTrolls\r\nElves\r\n*\r\n\r\n",
        ),
        (
            "animal",
            "Stripe Toad\r\n*\r\nBufo fictus\r\n*\r\nIt hops.\r\n*\r\nIt sings at night.\r\n*\r\n\
             Favorite Food\r\nMoths\r\n*\r\n",
        ),
        ("multi-line", "A\n*\nB\n*\n\nline one\nline two\n\n*\nD\n*\nHeading\n*\n\n\n\n"),
    ];
    let invalid = [
        ("empty", ""),
        ("four-sections", "A\n*\nB\n*\nC\n*\nD\n*\nE\n"),
        ("six-sections", "A\n*\nB\n*\nC\n*\nD\n*\nE\n*\nF\n*\n"),
        ("empty-section", "A\n*\n\n*\nC\n*\nD\n*\nE\n*\n"),
        ("trailing-text", "A\n*\nB\n*\nC\n*\nD\n*\nE\n*\nstray\n"),
    ];
    valid
        .into_iter()
        .map(|(name, text)| Seed::valid(name, text.as_bytes().to_vec()))
        .chain(
            invalid.into_iter().map(|(name, text)| Seed::invalid(name, text.as_bytes().to_vec())),
        )
        .collect()
}

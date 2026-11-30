//! Saved-park seeds (`docs/formats/prk.md`), built with `prk::build::Builder`: every chunk
//! kind, small and full-size maps, water with edge masks, and the rejections.

use park_formats::prk::build::{self, Builder};
use park_formats::prk::{Individual, Park};
use park_formats::prk::container::{self, ChunkId};

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    Park::parse(data).is_ok()
}

fn small() -> Builder {
    Builder { width: 8, height: 8, ..Builder::default() }
}

fn from_chunks(chunks: &[(ChunkId, Vec<u8>)]) -> Vec<u8> {
    let refs: Vec<(ChunkId, &[u8])> = chunks.iter().map(|(id, b)| (*id, b.as_slice())).collect();
    container::write(build::form_size(&refs), &refs)
}

pub fn seeds() -> Vec<Seed> {
    let mut out = vec![
        Seed::valid("empty-park-128", Builder::default().build()),
        Seed::valid("empty-park-8", small().build()),
        Seed::valid("one-tile", Builder { width: 1, height: 1, ..Builder::default() }.build()),
    ];

    // A small park with a pond, a path, a structure, animals, a dead plant, a visitor,
    // species histories, emails and graph slots.
    let mut full = small();
    full.terrain = vec![1; 64];
    for (i, b) in [(27, 0xbau8), (28, 0xfc), (29, 0x7a), (20, 0xda), (36, 0xea)] {
        if let Some(t) = full.terrain.get_mut(i) {
            *t = b;
        }
    }
    for i in [9, 10, 17, 18] {
        if let Some(t) = full.terrain.get_mut(i) {
            *t = 0x31;
        }
    }
    let ind = |state: u8, progress: u8, flags: u8, kind: u16, x: u16, y: u16, health: u16| Individual {
        state,
        progress,
        flags,
        health,
        age: 3,
        ..Individual::new(kind, x, y)
    };
    full.individuals = vec![
        ind(0, 0, 0x10, 1, 1, 1, 40),
        ind(0x30, 24, 0x10, 101, 5, 5, 15),
        ind(0x07, 40, 0x10, 130, 6, 2, 10),
        ind(0x20, 0, 0, 173, 3, 6, 10),
        ind(0x80, 0, 0, 173, 4, 6, 10),
        ind(0, 0, 0x10, 178, 1, 2, 10),
        ind(0, 0, 0x90, 58, 7, 7, 0),
    ];
    full.visitors = vec![Individual { colour_set: 32, ..ind(0x40, 18, 0x10, 0, 2, 4, 85) }];
    full.species = vec![(1, 60, (0..50).collect()), (101, 61, vec![1; 50]), (130, 3, vec![0, 1, 1, 1])];
    full.emails = vec![(16093, b"May. '00".to_vec()), (16004, b"Jan. '03".to_vec())];
    full.graph = [1, 101, 0, 0, 0];
    full.money = 100_000;
    full.step = 213;
    out.push(Seed::valid("full-park", full.build()));

    for (name, b) in [
        ("easy-tropical", Builder { difficulty: 0, climate: 0, vegetation: 1, ..small() }),
        ("hard-mediterranean", Builder { difficulty: 2, climate: 8, vegetation: 3, ..small() }),
        ("negative-money", Builder { money: -1, ..small() }),
        ("long-name", Builder { name: b"Ranger Abcdefghijklmnop".to_vec(), ..small() }),
    ] {
        out.push(Seed::valid(name, b.build()));
    }

    // Rejections.
    let good = small().build();
    out.push(Seed::invalid("empty", Vec::new()));
    out.push(Seed::invalid("header-only", good.get(..12).unwrap_or_default().to_vec()));
    out.push(Seed::invalid("truncated", good.get(..good.len() - 1).unwrap_or_default().to_vec()));
    let mut bad_magic = good.clone();
    if let Some(b) = bad_magic.get_mut(0) {
        *b = b'X';
    }
    out.push(Seed::invalid("bad-magic", bad_magic));
    for (name, b) in [
        ("zero-width", Builder { width: 0, ..small() }),
        ("oversize-map", Builder { width: 129, ..small() }),
        ("bad-climate", Builder { climate: 9, ..small() }),
        ("bad-difficulty", Builder { difficulty: 3, ..small() }),
        ("bad-terrain-kind", Builder { terrain: vec![1, 0], ..small() }),
    ] {
        out.push(Seed::invalid(name, b.build()));
    }
    let chunks = small().chunks();
    let mut missing_stat = chunks.clone();
    missing_stat.remove(2);
    out.push(Seed::invalid("missing-stat", from_chunks(&missing_stat)));
    let mut swapped = chunks.clone();
    swapped.swap(0, 1);
    out.push(Seed::invalid("swapped-chunks", from_chunks(&swapped)));
    let mut unknown = chunks.clone();
    unknown.insert(3, (ChunkId(*b"XTRA"), vec![0; 4]));
    out.push(Seed::invalid("unknown-chunk", from_chunks(&unknown)));
    let mut short_cret = chunks;
    short_cret.insert(3, (ChunkId::CRET, vec![0; 19]));
    out.push(Seed::invalid("short-cret", from_chunks(&short_cret)));
    out
}

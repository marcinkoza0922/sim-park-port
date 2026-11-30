//! `.SPD` archive seeds (`docs/formats/spd.md`): archives built with `spd::Builder` holding
//! every resource type (with valid sprites, palettes and sounds inside, so mutations reach
//! realistic entries), hand-laid-out indexes, and each malformation the parser rejects.

use park_formats::spd::{Archive, Builder, END_MARKER, ResourceType};

use super::{Bytes, Seed, dwd, len32, put_u32, sprite};

pub fn accepts(data: &[u8]) -> bool {
    Archive::parse(data.to_vec()).is_ok()
}

/// One raw index entry: (offset, size, reserved).
type RawEntry = (u32, u32, u32);

/// An archive with an index written exactly as given (no padding after the end marker),
/// followed by `data`. Offsets in entries are absolute.
fn raw(groups: &[(u32, u32, Vec<RawEntry>)], data: &[u8]) -> Vec<u8> {
    let mut b = Bytes::new();
    for (kind, id, entries) in groups {
        b.u32(*kind).u32(*id).u32(len32(entries.len()));
        for &(offset, size, reserved) in entries {
            b.u32(offset).u32(size).u32(reserved);
        }
    }
    b.u32(END_MARKER).raw(data);
    b.into_vec()
}

/// Size of an index with these groups' entry counts, including the end marker.
fn index_len(counts: &[usize]) -> u32 {
    len32(counts.iter().map(|n| 12 + 12 * n).sum::<usize>() + 4)
}

/// Text entries: CRLF line endings, as the spec describes.
fn texts(items: &[&str]) -> Vec<Option<Vec<u8>>> {
    items.iter().map(|s| Some(s.replace('\n', "\r\n").into_bytes())).collect()
}

fn palette() -> Vec<u8> {
    (0..=255u8).flat_map(|i| [i, 255 - i, i / 2]).collect()
}

fn sound() -> Vec<u8> {
    let samples = [0, 10, 20, 10, 0, 246, 236, 246, 0, 5, 0, 251, 0, 1, 0, 255];
    dwd::Header { frames: 16, ..dwd::Header::default() }.file(&samples, &[])
}

/// One group of every resource type, each holding plausible synthetic content.
fn every_type() -> Builder {
    let mut b = Builder::new();
    let sprites = vec![Some(sprite::small()), None, Some(sprite::small()), Some(palette())];
    b.group(ResourceType::SPRITE, 1000, sprites);
    b.group(ResourceType::ANIMATION, 1000, texts(&["Animal\nBaseID 1000\nSpeed 2\nLoop 0 2\n"]));
    b.group(ResourceType::CALL_TEXT, 1, texts(&["tweet-tweet\n", "Credits\nNobody\n"]));
    b.group(ResourceType::OBJECT_TABLE, 0, vec![Some((0..64).collect())]);
    b.group(ResourceType::PALETTE, 0, vec![Some(palette())]);
    b.group(ResourceType::SOUND, 7, vec![Some(sound()), None]);
    b.group(ResourceType::ENCYCLOPEDIA, 2, texts(&["Title*Body text*More\n"]));
    b.group(ResourceType::EMAIL, 3, texts(&["Hello ranger.\n"]));
    b.group(ResourceType::RIZZO_MOUTH, 4, texts(&["R0 W1 R2 E\n"]));
    b.group(ResourceType::RIZZO_GESTURE, 4, texts(&["R W S0 S4 E\n"]));
    b.group(ResourceType::RIZZO_VOICE, 4, vec![Some(sound())]);
    b
}

pub fn seeds() -> Vec<Seed> {
    let mut out = valid();
    out.extend(invalid());
    out
}

fn valid() -> Vec<Seed> {
    let mut out = vec![
        Seed::valid("end-marker-only", END_MARKER.to_le_bytes().to_vec()),
        Seed::valid("builder-empty", Builder::new().build()),
        Seed::valid("every-type", every_type().build()),
    ];

    let mut b = Builder::new();
    b.group(ResourceType::SPRITE, 1, vec![]);
    b.group(ResourceType::SPRITE, 2, vec![None, None, None]);
    b.group(ResourceType::SOUND, 2, vec![None, Some(b"x".to_vec())]);
    out.push(Seed::valid("empty-groups-and-slots", b.build()));

    let mut b = Builder::new();
    let slots = (0..300u32).map(|i| (i % 3 != 0).then(|| i.to_le_bytes().to_vec())).collect();
    b.group(ResourceType::SPRITE, 5000, slots);
    out.push(Seed::valid("many-slots", b.build()));

    let mut b = Builder::new();
    for id in 0..200 {
        b.group(
            ResourceType(id % 11),
            id,
            vec![Some(vec![u8::try_from(id % 256).unwrap_or(0); 3])],
        );
    }
    out.push(Seed::valid("many-groups", b.build()));

    let mut b = Builder::new();
    b.group(ResourceType::SOUND, 0, vec![Some(vec![1])]);
    b.group(ResourceType::SOUND, u32::MAX, vec![Some(vec![2])]);
    b.group(ResourceType::SPRITE, 0, vec![Some(vec![3])]);
    out.push(Seed::valid("id-extremes-and-shared-ids", b.build()));

    // Data stored in reverse index order, right after the end marker (no padding).
    let start = index_len(&[2, 1]);
    out.push(Seed::valid(
        "data-out-of-order",
        raw(
            &[(0, 1, vec![(start + 5, 3, 0), (start + 2, 3, 0)]), (5, 1, vec![(start, 2, 0)])],
            b"ccbbbaaa",
        ),
    ));

    // Two entries pointing at the same bytes, and an empty slot with a non-zero offset.
    let start = index_len(&[3]);
    out.push(Seed::valid(
        "shared-data-and-odd-empty-slot",
        raw(&[(2, 9, vec![(start, 4, 0), (start, 4, 0), (u32::MAX, 0, 0)])], b"abcd"),
    ));

    let mut data = every_type().build();
    data.extend_from_slice(b"trailing bytes after the last entry");
    out.push(Seed::valid("trailing-bytes", data));
    out
}

fn invalid() -> Vec<Seed> {
    let good = every_type().build();
    let mut out = vec![
        Seed::invalid("empty-file", Vec::new()),
        Seed::invalid("truncated-group-header", good.get(..7).unwrap_or_default().to_vec()),
        Seed::invalid("truncated-entry", good.get(..20).unwrap_or_default().to_vec()),
        Seed::invalid("truncated-data", good.get(..good.len() - 1).unwrap_or_default().to_vec()),
    ];

    let mut no_end = Bytes::new();
    no_end.u32(0).u32(1).u32(0);
    out.push(Seed::invalid("index-runs-off-the-end", no_end.into_vec()));

    for (name, kind) in [("type-12", 12), ("type-max", u32::MAX)] {
        let mut data = good.clone();
        put_u32(&mut data, 0, kind);
        out.push(Seed::invalid(name, data));
    }

    let mut data = good.clone();
    put_u32(&mut data, 8, u32::MAX);
    out.push(Seed::invalid("count-max", data));
    let mut data = good.clone();
    put_u32(&mut data, 8, 1000);
    out.push(Seed::invalid("count-too-big", data));

    // First entry of the first group: offset at 12, size at 16, reserved at 20.
    for (name, at, value) in [
        ("reserved-nonzero", 20, 1),
        ("offset-into-index", 12, 4),
        ("offset-past-end", 12, u32::MAX),
        ("size-past-end", 16, u32::MAX),
    ] {
        let mut data = good.clone();
        put_u32(&mut data, at, value);
        out.push(Seed::invalid(name, data));
    }
    let start = index_len(&[1]);
    out.push(Seed::invalid(
        "offset-plus-size-overflows",
        raw(&[(0, 1, vec![(u32::MAX, u32::MAX, 0)])], &[]),
    ));
    out.push(Seed::invalid("entry-one-past-end", raw(&[(0, 1, vec![(start, 5, 0)])], b"abcd")));

    let mut b = Builder::new();
    b.group(ResourceType::SOUND, 1, vec![]);
    b.group(ResourceType::SOUND, 1, vec![Some(vec![1])]);
    out.push(Seed::invalid("duplicate-group", b.build()));
    out
}

//! Object-record seeds (`docs/formats/object-table.md`): one record of each shape, and the
//! rejections.

use park_formats::object_table::ObjectRecord;

use super::Seed;

pub fn accepts(data: &[u8]) -> bool {
    ObjectRecord::parse(data).is_ok()
}

fn record(id: u16, kind: u16, name: &str, body: &[u8]) -> Vec<u8> {
    let mut out = id.to_le_bytes().to_vec();
    out.extend_from_slice(&kind.to_le_bytes());
    out.push(u8::try_from(name.len()).unwrap_or(u8::MAX));
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(body);
    out
}

/// Common block: category, terrain, price, lifespan, vigor, unused, appetite, max health.
fn common(category: u8, terrain: u8, price: u16) -> Vec<u8> {
    let mut out = vec![category, terrain];
    out.extend_from_slice(&price.to_le_bytes());
    out.extend_from_slice(&[0x10, 0x04, 3, 0, 4, 40]);
    out
}

/// Natural block: breeding months, alternate, brood, offspring, food groups, cold, rain,
/// disturbance, attracts.
fn natural(offspring: u32, food: u32, attracts: u32) -> Vec<u8> {
    let mut out = 0x0C30u16.to_le_bytes().to_vec();
    out.extend_from_slice(&[1, 4]);
    out.extend_from_slice(&offspring.to_le_bytes());
    out.extend_from_slice(&food.to_le_bytes());
    out.extend_from_slice(&[20, 6, 2]);
    out.extend_from_slice(&attracts.to_le_bytes());
    out
}

fn tree(next: u32) -> Vec<u8> {
    let mut body = common(0x01, 1, 0);
    body.extend(natural(1, 0x2440, 7));
    body.extend_from_slice(&96u32.to_le_bytes());
    body.extend_from_slice(&next.to_le_bytes());
    body.push(0);
    body
}

fn animal(category: u8) -> Vec<u8> {
    let mut body = common(category, 7, 50);
    body.extend(natural(130, 0x0002, 0));
    body.extend_from_slice(&0x1_8000u32.to_le_bytes());
    body
}

fn structure(extra: bool) -> Vec<u8> {
    let mut body = common(0x08, 1, 100);
    body.extend_from_slice(&[2, 1, 1, 0xFE, 0]);
    if extra {
        body.push(1);
    }
    body
}

pub fn seeds() -> Vec<Seed> {
    let mut shrub = common(0x02, 1, 40);
    shrub.extend(natural(58, 0x11, 0));
    let mut flower = common(0x04, 4, 15);
    flower.extend(natural(91, 0x1000, 0));
    let valid = [
        ("tree-sapling", record(1, 0, "Sapling", &tree(2))),
        ("tree-mature", record(3, 0, "Mature Tree", &tree(0))),
        ("shrub", record(58, 0, "Shrub", &shrub)),
        ("water-flower", record(91, 0, "Water Flower", &flower)),
        ("flying-bird", record(130, 0, "Jay", &animal(0xA0))),
        ("water-form", record(197, 6, "Duck (water)", &animal(0x20))),
        ("mammal", record(101, 0, "", &animal(0x10))),
        ("structure", record(179, 0, "Slide", &structure(false))),
        ("structure-extra-byte", record(178, 0, "Gazebo", &structure(true))),
    ];
    let mut bad_category = structure(false);
    bad_category[0] = 0x18;
    let mut long_tree = tree(0);
    long_tree.push(0);
    let mut no_category = structure(false);
    no_category[0] = 0x80;
    let mut short_animal = animal(0x40);
    short_animal.truncate(30);
    let invalid = [
        ("empty", Vec::new()),
        ("header-only", record(1, 0, "x", &[])),
        ("two-category-bits", record(1, 0, "x", &bad_category)),
        ("only-flies-bit", record(1, 0, "x", &no_category)),
        ("long-tree", record(1, 0, "x", &long_tree)),
        ("short-animal", record(1, 0, "x", &short_animal)),
        ("name-past-end", vec![1, 0, 0, 0, 200, b'x']),
    ];
    valid
        .into_iter()
        .map(|(name, data)| Seed::valid(name, data))
        .chain(invalid.into_iter().map(|(name, data)| Seed::invalid(name, data)))
        .collect()
}

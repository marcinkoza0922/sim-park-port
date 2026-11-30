//! Synthetic game data: every sprite, object type and animation definition the renderer uses,
//! drawn procedurally, so tests, examples and other crates can render parks without the
//! player's files. Nothing here comes from the game data; the layout (IDs, type ranges,
//! footprints) follows the specs.
//!
//! The art is deliberately plain: flat diamonds and blocks in distinct palette indices, with
//! water edges and path joins as a lighter rim on the masked sides, visitors in the nine
//! substitutable indices, and every creature sprite asymmetric so mirroring shows.

mod sprites;
mod table;

use park_assets::GameData;
use park_formats::spd::{Archive, Builder, ResourceType};

pub use sprites::{Canvas, encode as encode_sprite};
pub use table::{DEFS, TYPE_COUNT, shape};

use crate::colours::SUBSTITUTED;
use crate::ids;

/// Palette indices the synthetic art uses.
pub mod index {
    pub const LAND: u8 = 20;
    /// Snow levels 1–3 are `SNOW + level − 1`.
    pub const SNOW: u8 = 21;
    pub const DEEP: u8 = 30;
    pub const SHALLOW: u8 = 31;
    pub const DEEP_RIM: u8 = 32;
    pub const SHALLOW_RIM: u8 = 33;
    pub const PATH: u8 = 40;
    pub const PATH_JOIN: u8 = 39;
    /// Bridge frames 0–2 are `BRIDGE + frame`.
    pub const BRIDGE: u8 = 41;
    /// Markers for trees, shrubs, flowers, facilities are `MARKER + 0…3`.
    pub const MARKER: u8 = 44;
    pub const EDGE: u8 = 48;
    pub const EDGE_LIGHT: u8 = 49;
    pub const GROUND: u8 = 50;
    /// Plant bodies per category (tree, shrub, flower) and look (green, autumn, winter,
    /// dead): `PLANT + 4 · category + look`.
    pub const PLANT: u8 = 60;
    pub const FACILITY: u8 = 72;
    pub const ACCENT: u8 = 73;
    /// Fire frames are `FLAME + frame − 1`.
    pub const FLAME: u8 = 74;
    pub const CHARRED: u8 = 79;
    pub const ALT_ACCENT: u8 = 81;
    /// Creature frames are `base + frame` for these bases.
    pub const MAMMAL: u8 = 85;
    pub const BIRD: u8 = 95;
    pub const REPTILE: u8 = 125;
    pub const FISH: u8 = 130;
    pub const STILL_CREATURE: u8 = 150;
}

/// The synthetic palette, as RGB: plausible colours for the indices in [`index`], a
/// spread of hues elsewhere.
pub fn palette() -> [[u8; 3]; 256] {
    let mut colours = [[0u8; 3]; 256];
    for (i, c) in colours.iter_mut().enumerate() {
        let i = u8::try_from(i).unwrap_or(0);
        *c = [i.wrapping_mul(37), i.wrapping_mul(91).wrapping_add(40), i.wrapping_mul(157)];
    }
    let named: [(u8, [u8; 3]); 14] = [
        (index::LAND, [150, 120, 80]),
        (index::SNOW, [200, 200, 205]),
        (index::SNOW + 1, [225, 225, 230]),
        (index::SNOW + 2, [250, 250, 255]),
        (index::DEEP, [20, 50, 140]),
        (index::SHALLOW, [70, 130, 190]),
        (index::DEEP_RIM, [90, 150, 210]),
        (index::SHALLOW_RIM, [190, 170, 110]),
        (index::PATH, [120, 100, 70]),
        (index::PATH_JOIN, [170, 150, 110]),
        (index::GROUND, [110, 140, 70]),
        (index::PLANT, [30, 140, 40]),
        (index::FACILITY, [180, 60, 60]),
        (index::CHARRED, [40, 35, 30]),
    ];
    for (i, rgb) in named {
        if let Some(slot) = colours.get_mut(usize::from(i)) {
            *slot = rgb;
        }
    }
    colours
}

/// Builds the four archives and loads them.
pub fn game_data() -> park_assets::Result<GameData> {
    let parse = |b: &Builder| {
        Archive::parse(b.build()).map_err(|source| park_assets::Error::Format {
            what: "synthetic archive".into(),
            source,
        })
    };
    let main = parse(&main_archive())?;
    let empty = Builder::new();
    GameData::from_archives([main, parse(&empty)?, parse(&empty)?, parse(&empty)?])
}

fn main_archive() -> Builder {
    let mut b = Builder::new();
    let raw: Vec<u8> = palette().iter().flat_map(|&[r, g, bl]| [bl, g, r]).collect();
    b.group(ResourceType::PALETTE, 0, vec![Some(raw)]);
    let records = (1..=TYPE_COUNT).map(|n| Some(table::record(n))).collect();
    b.group(ResourceType::OBJECT_TABLE, 1, records);
    for def in DEFS {
        let group = park_formats::anim_def::group_id(u32::from(def.object_type)).unwrap_or(0);
        b.group(ResourceType::ANIMATION, group, vec![Some(def.text.as_bytes().to_vec())]);
    }
    let mut sprite = |id: u32, canvases: Vec<Option<Canvas>>| {
        let entries = canvases.into_iter().map(|c| c.map(|c| c.encode())).collect();
        b.group(ResourceType::SPRITE, id, entries);
    };
    terrain_sprites(&mut sprite);
    object_sprites(&mut sprite);
    for def in DEFS.iter().filter(|d| d.frames > 0) {
        let frames = (0..def.frames).map(|i| Some(frame(def.object_type, def.group, i))).collect();
        sprite(def.group, frames);
    }
    b
}

fn terrain_sprites(sprite: &mut impl FnMut(u32, Vec<Option<Canvas>>)) {
    use index as ix;
    sprite(ids::LAND, vec![Some(sprites::tile(ix::LAND, ix::LAND, 0))]);
    sprite(
        ids::SNOW_BASE + 1,
        (0..3).map(|k| Some(sprites::tile(ix::SNOW + k, ix::LAND, 0))).collect(),
    );
    let masks = |fill, rim| (0..16).map(|m| Some(sprites::tile(fill, rim, m))).collect();
    sprite(ids::DEEP, masks(ix::DEEP, ix::DEEP_RIM));
    sprite(ids::SHALLOW, masks(ix::SHALLOW, ix::SHALLOW_RIM));
    sprite(ids::PATH, masks(ix::PATH, ix::PATH_JOIN));
    sprite(
        ids::BRIDGE,
        (0..3).map(|f| Some(sprites::tile(ix::BRIDGE + f, ix::BRIDGE + f, 0))).collect(),
    );
    // Painting covers the whole canvas; clip the result back to the tile diamond.
    let clip = |c: Canvas| {
        let shape = sprites::tile(0, 0, 0);
        let pixels = c.pixels.iter().zip(&shape.pixels).map(|(&p, s)| s.and(p)).collect();
        Canvas { pixels, ..c }
    };
    let marker = |i: u8| {
        clip(
            sprites::tile(ix::MARKER + i, 0, 0)
                .paint(|x, y| ((x + y) % 4 != 0).then_some(ix::LAND)),
        )
    };
    sprite(ids::MARKER, (0..4).map(|i| Some(marker(i))).collect());
    let edge = |light_right: bool| {
        sprites::tile(ix::EDGE, 0, 0).paint(move |x, y| {
            let light = if light_right { x >= 40 } else { x >= 40 && y < 20 };
            light.then_some(ix::EDGE_LIGHT)
        })
    };
    let fill = sprites::tile(ix::EDGE, ix::EDGE, 0);
    sprite(ids::EDGE_FILL, vec![Some(fill), Some(clip(edge(true))), Some(clip(edge(false)))]);
}

fn object_sprites(sprite: &mut impl FnMut(u32, Vec<Option<Canvas>>)) {
    let count = usize::from(TYPE_COUNT) + 1;
    let mut looks: [Vec<Option<Canvas>>; 4] = std::array::from_fn(|_| vec![None; count]);
    for n in 1..=TYPE_COUNT {
        let (category, kind, footprint, _) = shape(n);
        let i = usize::from(n);
        let plant = |cat: u8, look: u8, tall: u16| {
            let colour = index::PLANT + 4 * cat + look;
            sprites::block(1, index::GROUND, colour, colour.wrapping_add(100), tall)
        };
        let (cat, tall) = match category & 0x7F {
            0x01 => (0, 50),
            0x02 => (1, 20),
            0x04 => (2, 6),
            _ => (9, 0),
        };
        let set = |looks: &mut [Vec<Option<Canvas>>; 4], look: usize, canvas: Canvas| {
            if let Some(slot) = looks.get_mut(look).and_then(|l| l.get_mut(i)) {
                *slot = Some(canvas);
            }
        };
        if cat < 9 && n != 193 {
            set(&mut looks, 1, plant(cat, 0, tall));
            // Deciduous trees: autumn and winter; evergreens: dead only; every third shrub
            // winter only; every fourth flower autumn only.
            let (autumn, winter, dead) = match cat {
                0 => (n % 2 == 1, n % 2 == 1, n % 2 == 0),
                1 => (false, n % 3 == 0, false),
                _ => (n % 4 == 0, false, false),
            };
            for (has, look, slot) in [(autumn, 1, 2), (winter, 2, 3), (dead, 3, 0)] {
                if has {
                    set(&mut looks, slot, plant(cat, look, tall));
                }
            }
        } else if kind == 3 || n == 193 {
            set(&mut looks, 1, sprites::tile(index::CHARRED, index::CHARRED, 0));
        } else if category & 0x70 != 0 {
            // Creatures have a still, except the jumping fish (kind 11), as in the data.
            if kind != 11 {
                set(&mut looks, 1, sprites::figure(30, 20, 12, [index::STILL_CREATURE; 9], 0));
            }
        } else {
            set(
                &mut looks,
                1,
                sprites::block(footprint, index::GROUND, index::FACILITY, index::ACCENT, 30),
            );
        }
    }
    let [dead, green, autumn, winter] = looks;
    sprite(ids::DEAD_BASE, dead);
    sprite(ids::STILL_BASE, green);
    sprite(ids::AUTUMN_BASE, autumn);
    sprite(ids::WINTER_BASE, winter);
}

/// Animation frame `i` of a definition's sprite group.
fn frame(object_type: u16, group: u32, i: usize) -> Canvas {
    let f = u8::try_from(i).unwrap_or(0);
    let visitor = SUBSTITUTED;
    let mut odd_skin = visitor;
    if let Some(k) = odd_skin.get_mut(7) {
        *k = 116;
    }
    match object_type {
        0 => sprites::figure(12, 30, 12, if f % 2 == 1 { odd_skin } else { visitor }, f),
        101 => sprites::figure(90, 24, 12, [index::MAMMAL + f; 9], f),
        110 => sprites::figure(70, 20, 14, [index::MAMMAL + f; 9], f),
        130 => sprites::figure(24, 14, 30, [index::BIRD + f; 9], f),
        157 => sprites::figure(60, 10, 14, [index::REPTILE + f; 9], f),
        206 => sprites::figure(10, 16, 24, [index::FISH + f; 9], f),
        190 | 192 => sprites::figure(40, 40, 10, [index::FLAME + f; 9], f),
        // AltBase 38850: the under-layer of the in-use frames.
        177 if group == 38850 && i == 0 => {
            sprites::block(2, index::GROUND, index::FACILITY, index::ALT_ACCENT, 30)
        }
        _ => sprites::figure(14, 30, 30, visitor, f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_covers_the_renderers_ids() {
        let data = game_data().unwrap();
        assert_eq!(data.objects().len(), usize::from(TYPE_COUNT));
        for id in [3001, 3212, 3035, 3055, 3075, 38653, 3303, 3402, 5001, 5205, 30016, 38850] {
            assert!(data.sprite(id).is_some(), "sprite {id}");
        }
        let land = data.sprite(3001).unwrap();
        assert_eq!((land.width, land.height, land.hotspot), (80, 41, (-40, -41)));
        assert!(data.has_sprite(6001) && data.has_sprite(4002) && !data.has_sprite(6002));
        assert!(data.anim_def_for(0).is_some() && data.anim_def_for(177).is_some());
        assert_eq!(data.palette().color(index::LAND), [150, 120, 80]);
    }

    #[test]
    fn sprites_round_trip() {
        let c = Canvas::new(300, 2, (1, -2)).paint(|x, y| (x % 7 != y).then_some(9));
        let s = park_formats::sprite::Sprite::parse(&c.encode()).unwrap();
        for (i, p) in c.pixels.iter().enumerate() {
            let (x, y) = (u16::try_from(i % 300).unwrap(), u16::try_from(i / 300).unwrap());
            assert_eq!(s.pixel(x, y), *p, "({x}, {y})");
        }
    }
}

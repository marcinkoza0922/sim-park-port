//! The overview image for the map window and the setup preview (`park-rendering.md` §12).

use park_formats::object_table::SpecialKind;
use park_sim::{Layers, Level, MAP_SIZE, ObjectType, ParkView, Tile};

use crate::OVERVIEW_SIZE;
use crate::art::ArtTable;
use crate::scene::shown_creature;

/// Overview colours (palette indices).
pub mod colour {
    pub const LAND: u8 = 116;
    pub const SHALLOW: u8 = 186;
    pub const DEEP: u8 = 212;
    pub const TREE: u8 = 163;
    pub const SHRUB: u8 = 167;
    pub const FLOWER: u8 = 227;
    pub const PATH: u8 = 0;
    pub const FIRE: u8 = 143;
    pub const FACILITY: u8 = 67;
    pub const VISITOR: u8 = 255;
    pub const MAMMAL: u8 = 39;
    pub const BIRD: u8 = 41;
    pub const REPTILE: u8 = 221;
}

/// Layers whose creatures can colour a pixel: facilities (visitors) and the animals.
const CREATURE_LAYERS: u8 = 0x08 | 0x10 | 0x20 | 0x40;

/// The colour of one tile: creature, else fixed object, else terrain; only `layers` count.
pub fn tile_colour(art: &ArtTable, view: &ParkView, layers: Layers, tile: Tile) -> u8 {
    if layers.0 & CREATURE_LAYERS != 0 {
        let first = view.creatures_on(tile).iter().find_map(|&id| {
            let creature = view.creature(id)?;
            let category = art.get(creature.object_type).category_byte;
            shown_creature(layers, creature.is_visitor(), category)
                .then_some((creature.is_visitor(), category))
        });
        if let Some((visitor, category)) = first {
            let colour = match category & 0x70 {
                _ if visitor => Some(colour::VISITOR),
                0x10 => Some(colour::MAMMAL),
                0x20 => Some(colour::BIRD),
                0x40 => Some(colour::REPTILE),
                _ => None,
            };
            if let Some(colour) = colour {
                return colour;
            }
        }
    }
    let object = view.object_at(tile).and_then(|id| view.object(id));
    if let Some(object) = object {
        let art = art.get(object.object_type);
        if layers.shows(art.category_byte) {
            let colour = match art.category_byte & 0x0F {
                _ if object.object_type == ObjectType::CHARRED_GROUND => colour::LAND,
                0x01 => colour::TREE,
                0x02 => colour::SHRUB,
                0x04 => colour::FLOWER,
                _ if art.kind == SpecialKind::DirtPath => colour::PATH,
                _ if art.kind == SpecialKind::Fire => colour::FIRE,
                _ => colour::FACILITY,
            };
            return colour;
        }
    }
    match view.level(tile) {
        Level::Land => colour::LAND,
        Level::Shallow => colour::SHALLOW,
        Level::Deep => colour::DEEP,
    }
}

/// The (*W* + *H*)² image: tile (*x*, *y*) paints two pixels on row *x* + *y* from column
/// *W* − 1 + *x* − *y*.
pub fn image(art: &ArtTable, view: &ParkView, layers: Layers, background: u8) -> Vec<u8> {
    let mut out = vec![background; OVERVIEW_SIZE * OVERVIEW_SIZE];
    for tile in Tile::all() {
        let colour = tile_colour(art, view, layers, tile);
        let row = tile.x() + tile.y();
        let col = MAP_SIZE - 1 + tile.x() - tile.y();
        let (Ok(row), Ok(col)) = (usize::try_from(row), usize::try_from(col)) else { continue };
        let at = row * OVERVIEW_SIZE + col;
        if let Some(pair) = out.get_mut(at..at + 2) {
            pair.fill(colour);
        }
    }
    out
}

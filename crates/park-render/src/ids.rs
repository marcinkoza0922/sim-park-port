//! Sprite flat IDs the renderer asks for by number (`park-rendering.md`, Data it reads and
//! Constants), and the small rules that pick one of them.

use park_sim::{Level, MAP_SIZE, Terrain};

/// Bare land, cold level 0.
pub const LAND: u32 = 3001;
/// Snowy land for cold levels 1–3 is `SNOW_BASE + level` (3210–3212).
pub const SNOW_BASE: u32 = 3209;
/// Deep water: `DEEP + edge mask`.
pub const DEEP: u32 = 3020;
/// Shallow water: `SHALLOW + edge mask`.
pub const SHALLOW: u32 = 3040;
/// Path on land: `PATH + connection mask`.
pub const PATH: u32 = 3060;
/// Bridges: `BRIDGE + frame`, frame from [`bridge_frame`].
pub const BRIDGE: u32 = 38651;
/// Hidden-layer markers: `MARKER + category bit index` (trees, shrubs, flowers, facilities).
pub const MARKER: u32 = 3300;
/// Off-map filler and the two border sprites.
pub const EDGE_FILL: u32 = 3400;
pub const EDGE_NW: u32 = 3401;
pub const EDGE_SW: u32 = 3402;

/// Seasonal and other per-type image bases (+ type number *N*).
pub const DEAD_BASE: u32 = 4000;
pub const STILL_BASE: u32 = 5000;
pub const AUTUMN_BASE: u32 = 6000;
pub const WINTER_BASE: u32 = 7000;

/// The terrain sprite of an on-map tile. `None` for land when `land` is false (a fixed object
/// stands there and brings its own ground).
pub fn terrain(terrain: Terrain, cold_level: u8, land: bool) -> Option<u32> {
    let mask = u32::from(terrain.edges & 0x0F);
    match terrain.level {
        Level::Land if !land => None,
        Level::Land => Some(match cold_level {
            0 => LAND,
            k => SNOW_BASE + u32::from(k.min(3)),
        }),
        Level::Shallow => Some(SHALLOW + mask),
        Level::Deep => Some(DEEP + mask),
    }
}

/// The sprite and mirroring for an off-map position (`park-rendering.md` §3, Map edge).
pub fn edge(x: i32, y: i32) -> (u32, bool) {
    let inside = |v: i32| (0..MAP_SIZE).contains(&v);
    match (x, y) {
        (-1, y) if inside(y) => (EDGE_NW, false),
        (x, MAP_SIZE) if inside(x) => (EDGE_SW, false),
        (x, -1) if inside(x) => (EDGE_NW, true),
        (MAP_SIZE, y) if inside(y) => (EDGE_SW, true),
        _ => (EDGE_FILL, false),
    }
}

/// Bridge frame per connection mask: 0 along y (NE–SW), 1 along x (SE–NW), 2 a square deck.
pub fn bridge_frame(mask: u8) -> u32 {
    const FRAMES: [u32; 16] = [2, 0, 1, 2, 0, 0, 2, 2, 1, 2, 1, 2, 2, 2, 2, 2];
    FRAMES.get(usize::from(mask & 0x0F)).copied().unwrap_or(2)
}

/// The path or bridge sprite for a path with connection mask `joins` on terrain `level`.
pub fn path(level: Level, joins: u8) -> u32 {
    if level.is_water() { BRIDGE + bridge_frame(joins) } else { PATH + u32::from(joins & 0x0F) }
}

/// The hidden-layer marker for a fixed object's category byte, if the category has one.
pub fn marker(category_byte: u8) -> Option<u32> {
    match category_byte & 0x0F {
        0x01 => Some(MARKER),
        0x02 => Some(MARKER + 1),
        0x04 => Some(MARKER + 2),
        0x08 => Some(MARKER + 3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(level: Level, edges: u8) -> Terrain {
        Terrain { level, edges, ..Terrain::default() }
    }

    #[test]
    fn terrain_sprites() {
        assert_eq!(terrain(t(Level::Land, 0), 0, true), Some(3001));
        assert_eq!(terrain(t(Level::Land, 0), 1, true), Some(3210));
        assert_eq!(terrain(t(Level::Land, 0), 3, true), Some(3212));
        assert_eq!(terrain(t(Level::Land, 0), 3, false), None);
        assert_eq!(terrain(t(Level::Shallow, 5), 3, false), Some(3045));
        assert_eq!(terrain(t(Level::Deep, 15), 0, true), Some(3035));
    }

    #[test]
    fn edge_sprites() {
        assert_eq!(edge(-1, 0), (3401, false));
        assert_eq!(edge(5, 128), (3402, false));
        assert_eq!(edge(127, -1), (3401, true));
        assert_eq!(edge(128, 64), (3402, true));
        for corner in [(-1, -1), (128, 128), (-1, 128), (128, -1), (-2, 5), (5, 130)] {
            assert_eq!(edge(corner.0, corner.1), (3400, false), "{corner:?}");
        }
    }

    #[test]
    fn bridges_and_paths() {
        for m in [1, 4, 5] {
            assert_eq!(path(Level::Deep, m), 38651);
        }
        for m in [2, 8, 10] {
            assert_eq!(path(Level::Shallow, m), 38652);
        }
        for m in [0, 3, 6, 7, 9, 11, 12, 13, 14, 15] {
            assert_eq!(path(Level::Deep, m), 38653);
        }
        assert_eq!(path(Level::Land, 9), 3069);
        assert_eq!(marker(0x01), Some(3300));
        assert_eq!(marker(0x08), Some(3303));
        assert_eq!(marker(0x10), None);
    }
}

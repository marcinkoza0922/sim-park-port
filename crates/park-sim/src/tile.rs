//! The map grid: tiles, directions and terrain (`park-rendering.md` §2–§3, `objects.md`).

/// Tiles per side. Every park is `MAP_SIZE` × `MAP_SIZE`.
pub const MAP_SIZE: i32 = 128;

/// Number of tiles on the map.
pub const TILE_COUNT: usize = 128 * 128;

/// A tile inside the map: both coordinates are 0…127. Off-map positions (the renderer's map
/// edge, a cursor outside the map) are plain `i32` pairs, never a `Tile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tile {
    // Field order makes the derived ordering row-major: y, then x.
    y: u8,
    x: u8,
}

impl Tile {
    /// The tile at (`x`, `y`), or `None` outside the map.
    pub fn new(x: i32, y: i32) -> Option<Self> {
        let inside = |v: i32| (0..MAP_SIZE).contains(&v);
        if inside(x) && inside(y) {
            Some(Self { x: u8::try_from(x).ok()?, y: u8::try_from(y).ok()? })
        } else {
            None
        }
    }

    pub fn x(self) -> i32 {
        i32::from(self.x)
    }

    pub fn y(self) -> i32 {
        i32::from(self.y)
    }

    /// Row-major position, `y` · 128 + `x`.
    pub fn index(self) -> usize {
        usize::from(self.y) * 128 + usize::from(self.x)
    }

    /// The tile at row-major position `index`.
    pub fn from_index(index: usize) -> Option<Self> {
        let x = i32::try_from(index % 128).ok()?;
        let y = i32::try_from(index / 128).ok()?;
        Self::new(x, y)
    }

    /// The edge neighbour in direction `dir`, if it's on the map.
    pub fn neighbour(self, dir: Dir) -> Option<Self> {
        let (dx, dy) = dir.offset();
        Self::new(self.x() + dx, self.y() + dy)
    }

    /// The tile offset by (`dx`, `dy`), if it's on the map.
    pub fn offset(self, dx: i32, dy: i32) -> Option<Self> {
        Self::new(self.x() + dx, self.y() + dy)
    }

    /// All tiles in row-major order.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..TILE_COUNT).filter_map(Self::from_index)
    }
}

/// The four edge directions, named by where they point on screen. Their bits are the edge,
/// join and connection masks' bits (`park-rendering.md` §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dir {
    /// Toward (x, y − 1), up-right on screen. Bit 1.
    Ne,
    /// Toward (x + 1, y), down-right. Bit 2.
    Se,
    /// Toward (x, y + 1), down-left. Bit 4.
    Sw,
    /// Toward (x − 1, y), up-left. Bit 8.
    Nw,
}

impl Dir {
    pub const ALL: [Self; 4] = [Self::Ne, Self::Se, Self::Sw, Self::Nw];

    pub fn bit(self) -> u8 {
        match self {
            Self::Ne => 1,
            Self::Se => 2,
            Self::Sw => 4,
            Self::Nw => 8,
        }
    }

    /// Tile offset (dx, dy).
    pub fn offset(self) -> (i32, i32) {
        match self {
            Self::Ne => (0, -1),
            Self::Se => (1, 0),
            Self::Sw => (0, 1),
            Self::Nw => (-1, 0),
        }
    }

    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::Ne => Self::Sw,
            Self::Se => Self::Nw,
            Self::Sw => Self::Ne,
            Self::Nw => Self::Se,
        }
    }
}

/// Terrain level of a tile. The map is flat; there is no elevation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Level {
    #[default]
    Land,
    Shallow,
    Deep,
}

impl Level {
    /// The level's bit in an object type's terrain mask
    /// (`park_formats::object_table::terrain`).
    pub fn mask_bit(self) -> u8 {
        match self {
            Self::Land => 1,
            Self::Shallow => 2,
            Self::Deep => 4,
        }
    }

    pub fn is_water(self) -> bool {
        self != Self::Land
    }
}

/// The stored terrain of one tile. Occupied and developed land are derived from the objects
/// on the map, not stored here (see [`crate::ParkView::is_occupied`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Terrain {
    pub level: Level,
    /// Water edge mask ([`Dir`] bits): on deep water, sides whose neighbour isn't deep; on
    /// shallow water, sides whose neighbour is land. Always 0 on land. Stored, not
    /// recomputed when drawing, because of the generator's row-wrap quirk (§3).
    pub edges: u8,
    /// Moist (terrain byte bit 3, R2's "soil bit"; `plants.md` §7): water, low-lying land of
    /// a generated map (height below 110), or water at any time since the map was generated.
    /// Making a tile water sets it; nothing clears it. Saved with the park.
    pub moist: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_stay_on_the_map() {
        assert!(Tile::new(0, 0).is_some());
        assert!(Tile::new(127, 127).is_some());
        assert!(Tile::new(-1, 0).is_none());
        assert!(Tile::new(0, 128).is_none());
        let t = Tile::new(5, 7).unwrap();
        assert_eq!(Tile::from_index(t.index()), Some(t));
        assert_eq!(t.neighbour(Dir::Ne), Tile::new(5, 6));
        assert_eq!(Tile::new(0, 3).unwrap().neighbour(Dir::Nw), None);
        assert_eq!(Tile::all().count(), TILE_COUNT);
        assert!(Tile::new(9, 0) < Tile::new(0, 1), "row-major order");
    }
}

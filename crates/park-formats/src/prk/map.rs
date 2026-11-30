//! The `MAP ` chunk: map size, climate, vegetation state, ranger name, and one terrain byte
//! per tile.

use crate::reader::Reader;
use crate::{Result, text};

const WHAT: &str = "saved park MAP chunk";

/// Bytes before the terrain.
pub const HEADER_LEN: usize = 68;
/// The largest map side the game supports (every park observed is 128 × 128).
pub const MAX_SIDE: u16 = 128;
/// Offset and size of the ranger name field in the header.
pub const NAME_OFFSET: usize = 0x0e;
pub const NAME_LEN: usize = 18;

/// The park's climate region, as chosen on the location screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Climate {
    Tropical,
    Subtropical,
    Maritime,
    ContinentalWarm,
    ContinentalCool,
    SemiArid,
    Arid,
    Mountain,
    Mediterranean,
}

impl Climate {
    /// In stored order (value 0 first).
    pub const ALL: [Self; 9] = [
        Self::Tropical,
        Self::Subtropical,
        Self::Maritime,
        Self::ContinentalWarm,
        Self::ContinentalCool,
        Self::SemiArid,
        Self::Arid,
        Self::Mountain,
        Self::Mediterranean,
    ];

    pub fn from_raw(raw: u8) -> Option<Self> {
        Self::ALL.get(usize::from(raw)).copied()
    }

    pub fn raw(self) -> u8 {
        // ALL is in discriminant order.
        self as u8
    }

    /// The name shown on the location screen.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tropical => "Tropical",
            Self::Subtropical => "Subtropical",
            Self::Maritime => "Maritime",
            Self::ContinentalWarm => "Continental Warm",
            Self::ContinentalCool => "Continental Cool",
            Self::SemiArid => "Semi-Arid",
            Self::Arid => "Arid",
            Self::Mountain => "Mountain",
            Self::Mediterranean => "Mediterranean",
        }
    }
}

/// The terrain level in the low three bits of a terrain byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    Land,
    Shallow,
    Deep,
}

/// One tile's terrain byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Terrain(pub u8);

impl Terrain {
    /// Bit 3: the tile is moist (all water, and land that was water or generated low).
    pub const MOIST: u8 = 0x08;
    /// Bit 4 on land: inside a structure's footprint (occupied).
    pub const OCCUPIED: u8 = 0x10;
    /// Bit 5 on land: under a path or inside a structure's footprint (developed).
    pub const DEVELOPED: u8 = 0x20;

    /// The level, or `None` for a kind value the game never writes (anything but 1, 2, 4).
    pub fn level(self) -> Option<Level> {
        match self.0 & 7 {
            1 => Some(Level::Land),
            2 => Some(Level::Shallow),
            4 => Some(Level::Deep),
            _ => None,
        }
    }

    pub fn moist(self) -> bool {
        self.0 & Self::MOIST != 0
    }

    /// High nibble on water tiles: sides facing a shallower neighbour (1 NE, 2 SE, 4 SW, 8 NW).
    pub fn edge_mask(self) -> Option<u8> {
        matches!(self.level(), Some(Level::Shallow | Level::Deep)).then_some(self.0 >> 4)
    }

    /// Bits 4–5 on land: [`Self::OCCUPIED`] and [`Self::DEVELOPED`].
    pub fn land_flags(self) -> Option<u8> {
        (self.level() == Some(Level::Land)).then_some(self.0 & 0xF0)
    }
}

/// The `MAP ` chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub width: u16,
    pub height: u16,
    /// +4: the climate region (see [`Climate::from_raw`]).
    pub climate: u8,
    /// +5: the vegetation state: 1 green, 3 winter (2 is presumed autumn).
    pub vegetation: u8,
    /// The 68 header bytes as stored, including the fields above and the uninitialised ones.
    pub header: [u8; HEADER_LEN],
    /// One byte per tile, row by row: index `y * width + x`.
    pub terrain: Vec<u8>,
}

impl Map {
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT);
        let head = r.bytes(HEADER_LEN)?;
        let mut header = [0; HEADER_LEN];
        header.copy_from_slice(head);
        let mut h = Reader::new(head, WHAT);
        let width = h.u16()?;
        let height = h.u16()?;
        let climate = h.u8()?;
        let vegetation = h.u8()?;
        let padding = h.u16()?;
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return Err(r.error(format!("map size {width} x {height} outside 1..=128")));
        }
        if Climate::from_raw(climate).is_none() {
            return Err(r.error(format!("climate {climate} outside 0..=8")));
        }
        if padding != 0 {
            return Err(r.error(format!("header bytes 6-7 are {padding:#06x}, expected 0")));
        }
        let tiles = usize::from(width) * usize::from(height);
        let terrain = r.bytes(tiles)?.to_vec();
        if r.remaining() != 0 {
            return Err(r.error(format!("{} bytes after the terrain", r.remaining())));
        }
        if let Some((pos, b)) =
            terrain.iter().enumerate().find(|(_, b)| Terrain(**b).level().is_none())
        {
            return Err(r.error(format!("tile {pos}: terrain kind {} is not 1, 2 or 4", b & 7)));
        }
        Ok(Self { width, height, climate, vegetation, header, terrain })
    }

    pub fn climate(&self) -> Option<Climate> {
        Climate::from_raw(self.climate)
    }

    /// The ranger's name ("Ranger …"): the name field up to its first NUL, Windows-1252.
    pub fn name(&self) -> String {
        let field = self.header.get(NAME_OFFSET..NAME_OFFSET + NAME_LEN).unwrap_or_default();
        let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
        text::decode(field.get(..end).unwrap_or_default())
    }

    /// The terrain byte of tile (x, y), or `None` outside the map.
    pub fn tile(&self, x: u16, y: u16) -> Option<Terrain> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let index = usize::from(y) * usize::from(self.width) + usize::from(x);
        self.terrain.get(index).copied().map(Terrain)
    }

    /// The edge mask the game would store for tile `index` (row-major), from its neighbours'
    /// levels: R2's rule, including the row wrap at the left and right edges. `None` on land.
    pub fn expected_edge_mask(&self, index: usize) -> Option<u8> {
        let level = Terrain(*self.terrain.get(index)?).level()?;
        let width = usize::from(self.width);
        let y = index / width;
        let neighbours = [
            (1, (y > 0).then(|| index - width)),
            (2, index.checked_add(1)),
            (4, (y + 1 < usize::from(self.height)).then(|| index + width)),
            (8, index.checked_sub(1)),
        ];
        let mut mask = 0;
        for (bit, at) in neighbours {
            let Some(other) =
                at.and_then(|i| self.terrain.get(i)).and_then(|&b| Terrain(b).level())
            else {
                continue;
            };
            let set = match level {
                Level::Deep => other != Level::Deep,
                Level::Shallow => other == Level::Land,
                Level::Land => return None,
            };
            if set {
                mask |= bit;
            }
        }
        Some(mask)
    }
}

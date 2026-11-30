//! The `CRET` chunk (one plant, animal, structure or path tile) and the `PERS` chunk (one
//! visitor): the same 20-byte record.

use crate::Result;
use crate::reader::Reader;

const WHAT: &str = "saved park CRET chunk";

/// Size of the chunk body.
pub const LEN: usize = 20;

/// One individual in the park.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Individual {
    /// +0: on paths, the join mask in bits 4–7; on animals, a motion code in bits 4–7 and a
    /// facing in bits 0–3 (one of the two is zero); 0 on plants and structures.
    pub state: u8,
    /// +1: on animals, the progress *v* across the tile (0–48, 24 = centre); else 0.
    pub progress: u8,
    /// +2: always 0 in the saves seen.
    pub unknown2: u8,
    /// +3: [`Self::FLAG_NOT_PATH`] on everything except paths; [`Self::FLAG_DEAD`] on dead
    /// plants.
    pub flags: u8,
    /// +4: on visitors, a number 0–99 believed to be the colour-set number (values up to 97
    /// seen, beyond R2's 0–65); 0 on everything else.
    pub colour_set: u32,
    /// +8: the object type number.
    pub kind: u16,
    /// +10, +12: the tile (for a structure, its anchor: the footprint corner with the
    /// smallest x and the largest y).
    pub x: u16,
    pub y: u16,
    /// +14: age in weeks.
    pub age: u16,
    /// +16: health.
    pub health: u16,
    /// +18: always 0 in the saves seen.
    pub unknown18: u16,
}

impl Individual {
    /// Bit of [`Self::flags`] set on everything but paths.
    pub const FLAG_NOT_PATH: u8 = 0x10;
    /// Bit of [`Self::flags`] set on dead plants (stored after all living individuals).
    pub const FLAG_DEAD: u8 = 0x80;

    pub fn dead(&self) -> bool {
        self.flags & Self::FLAG_DEAD != 0
    }

    /// A living individual of type `kind` at (x, y), every other field zero.
    pub fn new(kind: u16, x: u16, y: u16) -> Self {
        Self {
            state: 0,
            progress: 0,
            unknown2: 0,
            flags: Self::FLAG_NOT_PATH,
            colour_set: 0,
            kind,
            x,
            y,
            age: 0,
            health: 0,
            unknown18: 0,
        }
    }

    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT);
        if body.len() != LEN {
            return Err(r.error(format!("{} bytes, expected {LEN}", body.len())));
        }
        Ok(Self {
            state: r.u8()?,
            progress: r.u8()?,
            unknown2: r.u8()?,
            flags: r.u8()?,
            colour_set: r.u32()?,
            kind: r.u16()?,
            x: r.u16()?,
            y: r.u16()?,
            age: r.u16()?,
            health: r.u16()?,
            unknown18: r.u16()?,
        })
    }

    /// The body as the game writes it.
    pub fn to_bytes(&self) -> [u8; LEN] {
        let mut out = [0; LEN];
        let mut w = Vec::with_capacity(LEN);
        w.extend_from_slice(&[self.state, self.progress, self.unknown2, self.flags]);
        w.extend_from_slice(&self.colour_set.to_le_bytes());
        for v in [self.kind, self.x, self.y, self.age, self.health, self.unknown18] {
            w.extend_from_slice(&v.to_le_bytes());
        }
        out.copy_from_slice(&w);
        out
    }

    /// On a path tile: which neighbours it joins (+1 toward −y, +2 +x, +4 +y, +8 −x).
    pub fn path_joins(&self) -> u8 {
        self.state >> 4
    }

    /// On an animal: the motion code (bits 4–7) and facing (bits 0–3).
    pub fn motion(&self) -> (u8, u8) {
        (self.state >> 4, self.state & 0x0F)
    }
}

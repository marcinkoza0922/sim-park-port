//! The `NSPC` chunk: one species' record, mostly its population history for the population
//! graphs.

use crate::Result;
use crate::reader::{Reader, to_usize};

const WHAT: &str = "saved park NSPC chunk";

/// Size of the chunk body.
pub const LEN: usize = 516;
/// Where the population histories start.
pub const HISTORY_OFFSET: usize = 0x36;
/// Where the history counters start.
pub const COUNTERS_OFFSET: usize = 0x19e;
/// Capacity of each history ring, in samples, as the counters state it.
pub const RING_CAPACITY: [usize; 5] = [50, 40, 25, 40, 25];
/// Weeks between samples of each ring (observed).
pub const RING_PERIOD: [u32; 5] = [1, 5, 10, 50, 100];

/// One population history: a ring of samples and its write position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    /// Number of individuals at each sample, in ring order (not time order).
    pub samples: Vec<u16>,
    /// Samples taken in this park, modulo the capacity; the newest sample is at this slot.
    pub position: u32,
}

/// The `NSPC` chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Species {
    /// +0x00: the object type number.
    pub kind: u32,
    /// +0x10, +0x14: two 32-bit fields that look like single-precision floats (0 for plants
    /// and some animals). Meaning unknown.
    pub unknown10: u32,
    pub unknown14: u32,
    /// +0x22, +0x26: two equal small numbers on animals that arrived or have been in the
    /// park for a while; 0 on plants. Meaning unknown.
    pub unknown22: u16,
    pub unknown26: u16,
    /// +0x28: a bit set; 0x60, 0xd0, 0xe0 seen on plants, 0x88 and 0x8c on animals.
    pub flags: u16,
    /// +0x19e: weeks since the game was launched (not reset by a new park). Each week it
    /// goes up by one, then ring *k* samples if it is a multiple of [`RING_PERIOD`]`[k]`.
    pub weeks: u32,
    /// The five rings: weekly (≈ 1 year) and every 5, 10, 50 and 100 weeks.
    pub histories: [History; 5],
    /// The body as stored.
    pub raw: Vec<u8>,
}

impl Species {
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT);
        if body.len() != LEN {
            return Err(r.error(format!("{} bytes, expected {LEN}", body.len())));
        }
        let kind = r.u32()?;
        r.bytes(12)?;
        let unknown10 = r.u32()?;
        let unknown14 = r.u32()?;
        r.bytes(0x22 - 0x18)?;
        let unknown22 = r.u16()?;
        r.u16()?;
        let unknown26 = r.u16()?;
        let flags = r.u16()?;
        r.bytes(HISTORY_OFFSET - r.pos())?;
        let mut rings = Vec::with_capacity(RING_CAPACITY.len());
        for capacity in RING_CAPACITY {
            let mut samples = Vec::with_capacity(capacity);
            for _ in 0..capacity {
                samples.push(r.u16()?);
            }
            rings.push(samples);
        }
        let weeks = r.u32()?;
        let mut histories = Vec::with_capacity(RING_CAPACITY.len());
        for (samples, capacity) in rings.into_iter().zip(RING_CAPACITY) {
            let stated = to_usize(r.u32()?);
            let position = r.u32()?;
            if stated != capacity {
                return Err(r.error(format!("ring capacity {stated}, expected {capacity}")));
            }
            if to_usize(position) >= capacity {
                return Err(r.error(format!("ring position {position} >= capacity {capacity}")));
            }
            histories.push(History { samples, position });
        }
        let histories: [History; 5] = histories
            .try_into()
            .map_err(|v: Vec<History>| r.error(format!("{} histories", v.len())))?;
        Ok(Self {
            kind,
            unknown10,
            unknown14,
            unknown22,
            unknown26,
            flags,
            weeks,
            histories,
            raw: body.to_vec(),
        })
    }

    /// The weekly history in time order, oldest first, ending with the newest sample: the
    /// last `min(weeks, 50)` weekly samples. In a park started after the first of a session
    /// the oldest of these may predate the park; they read 0.
    pub fn weekly(&self) -> Vec<u16> {
        let ring = &self.histories[0];
        let len = ring.samples.len();
        let newest = to_usize(ring.position) % len;
        let count = to_usize(self.weeks).min(len);
        (0..count)
            .filter_map(|i| ring.samples.get((newest + len + 1 + i - count) % len).copied())
            .collect()
    }
}

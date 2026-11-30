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

/// The causes of the cause tallies, in the order the record stores them (`animals.md` §13;
/// R13, `animals.md` question 2).
pub const CAUSES: [&str; 6] =
    ["climate", "disturbance", "water", "starvation", "predation", "old age"];

/// The `NSPC` chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Species {
    /// +0x00: the object type number.
    pub kind: u32,
    /// +0x04 … +0x18: the running cause values, single-precision bits, in [`CAUSES`] order
    /// (old age is always 0). The running total is not saved.
    pub running: [u32; 6],
    /// +0x1C … +0x26: the current, not yet folded week's losses per cause (climate,
    /// disturbance, water, starvation, predation) and their total.
    pub week: [u16; 6],
    /// +0x28: a copy of the type's flag byte; a load reads back only bit 0, the "identified"
    /// mark. Seen: 0x60, 0xd0, 0xe0 on plants, 0x88 and 0x8c on animals.
    pub flags: u8,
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
        let mut running = [0u32; 6];
        for v in &mut running {
            *v = r.u32()?;
        }
        let mut week = [0u16; 6];
        for v in &mut week {
            *v = r.u16()?;
        }
        let flags = r.u8()?;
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
            running,
            week,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prk::build::Builder;

    #[test]
    fn cause_tallies_sit_after_the_type() {
        let mut body = Builder::species_body(59, 10, &[3; 10]);
        // Starvation 19.5 and predation 2 running; this week 5 starvation, total 5; flags.
        body[0x10..0x14].copy_from_slice(&19.5f32.to_bits().to_le_bytes());
        body[0x14..0x18].copy_from_slice(&2.0f32.to_bits().to_le_bytes());
        body[0x22..0x24].copy_from_slice(&5u16.to_le_bytes());
        body[0x26..0x28].copy_from_slice(&5u16.to_le_bytes());
        body[0x28] = 0x8d;
        let s = Species::parse(&body).unwrap();
        assert_eq!(s.kind, 59);
        let running = s.running.map(f32::from_bits);
        assert_eq!(running, [0.0, 0.0, 0.0, 19.5, 2.0, 0.0]);
        assert_eq!(s.week, [0, 0, 0, 5, 0, 5]);
        assert_eq!(s.flags, 0x8d);
        assert_eq!(s.weekly().len(), 10);
    }
}

//! Builds synthetic saved parks byte by byte, for tests and fuzz seeds. Nothing here comes
//! from a real save: the uninitialised bytes the game leaves in `INFO` and the `MAP ` header
//! are zero.

use super::container::{self, ChunkId};
use super::{INFO_LEN, INFO_TAG, map, species, stat};

/// A synthetic park: every field the spec names, the rest zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Builder {
    pub width: u16,
    pub height: u16,
    pub climate: u8,
    pub vegetation: u8,
    pub name: Vec<u8>,
    /// Row-major terrain bytes; resized to width × height (filled with land) when built.
    pub terrain: Vec<u8>,
    pub budget: [u32; 7],
    pub money: i32,
    pub rng_state: u32,
    pub step: u32,
    pub week_phase: u16,
    pub temperature: u16,
    pub difficulty: u8,
    /// `CRET` bodies.
    pub individuals: Vec<[u8; 20]>,
    /// `PERS` bodies.
    pub visitors: Vec<[u8; 20]>,
    /// `NSPC` records: type number, weeks recorded, and the weekly samples to write from
    /// ring slot 0.
    pub species: Vec<(u32, u32, Vec<u16>)>,
    /// `EML ` records: message ID and date text.
    pub emails: Vec<(u32, Vec<u8>)>,
    pub graph: [u32; 5],
}

impl Default for Builder {
    fn default() -> Self {
        Self {
            width: 128,
            height: 128,
            climate: 3,
            vegetation: 1,
            name: b"Ranger Test".to_vec(),
            terrain: Vec::new(),
            budget: [0, 0, 10_000, 0, 0, 0, 0],
            money: 10_000,
            rng_state: 0x1234_5678,
            step: 17,
            week_phase: 7,
            temperature: 103,
            difficulty: 1,
            individuals: Vec::new(),
            visitors: Vec::new(),
            species: Vec::new(),
            emails: Vec::new(),
            graph: [0; 5],
        }
    }
}

/// A `CRET` body.
pub fn individual(state: u8, progress: u8, flags: u8, kind: u16, x: u16, y: u16, age: u16, health: u16) -> [u8; 20] {
    let mut out = [0; 20];
    out[0] = state;
    out[1] = progress;
    out[3] = flags;
    for (i, v) in [kind, x, y, age, health].into_iter().enumerate() {
        let at = 8 + 2 * i;
        if let Some(slot) = out.get_mut(at..at + 2) {
            slot.copy_from_slice(&v.to_le_bytes());
        }
    }
    out
}

impl Builder {
    pub fn info(&self) -> Vec<u8> {
        let mut out = vec![0; INFO_LEN];
        put(&mut out, 0, &INFO_TAG.to_disk());
        put(&mut out, 4, &1u32.to_le_bytes());
        out
    }

    pub fn map(&self) -> Vec<u8> {
        let mut out = vec![0; map::HEADER_LEN];
        put(&mut out, 0, &self.width.to_le_bytes());
        put(&mut out, 2, &self.height.to_le_bytes());
        put(&mut out, 4, &[self.climate, self.vegetation]);
        let name: Vec<u8> = self.name.iter().copied().take(map::NAME_LEN - 1).collect();
        put(&mut out, map::NAME_OFFSET, &name);
        let tiles = usize::from(self.width) * usize::from(self.height);
        let mut terrain = self.terrain.clone();
        terrain.resize(tiles, 1);
        out.extend_from_slice(&terrain);
        out
    }

    pub fn stat(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(stat::LEN);
        for v in self.budget {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.money.to_le_bytes());
        out.extend_from_slice(&self.rng_state.to_le_bytes());
        out.extend_from_slice(&self.step.to_le_bytes());
        out.extend_from_slice(&self.week_phase.to_le_bytes());
        out.extend_from_slice(&self.temperature.to_le_bytes());
        out.push(self.difficulty);
        out.resize(stat::LEN, 0);
        out
    }

    pub fn species_body(kind: u32, weeks: u32, weekly: &[u16]) -> Vec<u8> {
        let mut out = vec![0; species::LEN];
        put(&mut out, 0, &kind.to_le_bytes());
        for (i, v) in weekly.iter().take(species::RING_CAPACITY[0]).enumerate() {
            put(&mut out, species::HISTORY_OFFSET + 2 * i, &v.to_le_bytes());
        }
        let mut at = species::COUNTERS_OFFSET;
        put(&mut out, at, &weeks.to_le_bytes());
        for (capacity, period) in species::RING_CAPACITY.into_iter().zip(species::RING_PERIOD) {
            let cap = u32::try_from(capacity).unwrap_or(u32::MAX);
            put(&mut out, at + 4, &cap.to_le_bytes());
            put(&mut out, at + 8, &((weeks / period) % cap.max(1)).to_le_bytes());
            at += 8;
        }
        out
    }

    pub fn email_body(message: u32, date: &[u8]) -> Vec<u8> {
        let mut out = vec![0; super::email::EMAIL_LEN];
        put(&mut out, 0, &message.to_le_bytes());
        let date: Vec<u8> = date.iter().copied().take(super::email::DATE_LEN - 1).collect();
        put(&mut out, super::email::DATE_OFFSET, &date);
        out
    }

    /// The chunks in file order.
    pub fn chunks(&self) -> Vec<(ChunkId, Vec<u8>)> {
        let mut chunks = vec![
            (ChunkId::INFO, self.info()),
            (ChunkId::MAP, self.map()),
            (ChunkId::STAT, self.stat()),
        ];
        chunks.extend(self.individuals.iter().map(|b| (ChunkId::CRET, b.to_vec())));
        chunks.extend(self.visitors.iter().map(|b| (ChunkId::PERS, b.to_vec())));
        chunks.extend(
            self.species.iter().map(|(k, w, s)| (ChunkId::NSPC, Self::species_body(*k, *w, s))),
        );
        chunks.extend(self.emails.iter().map(|(m, d)| (ChunkId::EML, Self::email_body(*m, d))));
        let graph: Vec<u8> = self.graph.iter().flat_map(|v| v.to_le_bytes()).collect();
        chunks.push((ChunkId::GRAF, graph));
        chunks
    }

    /// The file. The form size is the game's rule (see the spec).
    pub fn build(&self) -> Vec<u8> {
        let chunks = self.chunks();
        let refs: Vec<(ChunkId, &[u8])> = chunks.iter().map(|(id, b)| (*id, b.as_slice())).collect();
        container::write(form_size(&refs), &refs)
    }
}

/// The form size the game writes for these chunks: the sum of the body sizes.
pub fn form_size(chunks: &[(ChunkId, &[u8])]) -> u32 {
    let total: usize = chunks.iter().map(|(_, b)| b.len()).sum();
    u32::try_from(total).unwrap_or(u32::MAX)
}

fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    if let Some(slot) = out.get_mut(at..at + bytes.len()) {
        slot.copy_from_slice(bytes);
    }
}

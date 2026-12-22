//! Saved parks (`*.PRK`). Spec: `docs/formats/prk.md`.
//!
//! A chunk file (`MIFF` form `PARK`): `INFO`, `MAP ` (terrain, climate, name), `STAT` (money,
//! calendar, random generator), one `CRET` per individual, one `PERS` per visitor, one
//! `NSPC` per species with a
//! population history, one `EML ` per email, and `GRAF` (the population graph slots). Every
//! chunk's bytes are kept, so fields not understood yet are not lost.

pub mod build;
pub mod container;
pub mod creature;
pub mod email;
pub mod map;
pub mod species;
pub mod stat;

use std::path::Path;

pub use container::{Chunk, ChunkId, Container};
pub use creature::Individual;
pub use email::{Email, Graph, RizzoRecord};
pub use map::{Climate, Level, Map, Terrain};
pub use species::{History, Species};
pub use stat::{Budget, Difficulty, Stat};

use crate::reader::Reader;
use crate::{Error, Result};

const WHAT: &str = "saved park";

/// Size of the `INFO` body.
pub const INFO_LEN: usize = 116;
/// The tag that starts the `INFO` body (stored as ` NIW_`… reversed like a chunk ID).
pub const INFO_TAG: ChunkId = ChunkId(*b"_WIN");

/// The `INFO` chunk: a platform tag and a version, then bytes the game doesn't initialise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    /// +4: always 1.
    pub version: u32,
    pub raw: Vec<u8>,
}

impl Info {
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, "saved park INFO chunk");
        if body.len() != INFO_LEN {
            return Err(r.error(format!("{} bytes, expected {INFO_LEN}", body.len())));
        }
        let tag = ChunkId::from_disk(r.u32()?.to_le_bytes());
        if tag != INFO_TAG {
            return Err(r.error(format!("tag {tag}, expected {INFO_TAG}")));
        }
        Ok(Self { version: r.u32()?, raw: body.to_vec() })
    }
}

/// A chunk as stored, owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawChunk {
    pub id: ChunkId,
    pub body: Vec<u8>,
}

/// A parsed saved park.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Park {
    /// The `MIFF` size field: the sum of the chunk body sizes.
    pub form_size: u32,
    pub info: Info,
    pub map: Map,
    pub stat: Stat,
    /// One per `CRET` chunk, in file order (ascending type number).
    pub individuals: Vec<Individual>,
    /// One per `PERS` chunk (visitors, type number 0), in file order.
    pub visitors: Vec<Individual>,
    /// One per `RIZZ` chunk, in file order.
    pub rizzo_records: Vec<RizzoRecord>,
    /// One per `NSPC` chunk, in file order (ascending type number).
    pub species: Vec<Species>,
    /// One per `EML ` or legacy `MAIL` chunk, in file order.
    pub emails: Vec<Email>,
    pub graph: Graph,
    /// Every chunk as stored, in file order.
    pub chunks: Vec<RawChunk>,
}

/// The order chunk kinds appear in. `CRET`, `PERS`, `RIZZ`, `NSPC` and `EML ` (or legacy
/// `MAIL` in the same slot) may repeat or be absent; the others occur exactly once.
const ORDER: [ChunkId; 9] = [
    ChunkId::INFO,
    ChunkId::MAP,
    ChunkId::STAT,
    ChunkId::CRET,
    ChunkId::PERS,
    ChunkId::RIZZ,
    ChunkId::NSPC,
    ChunkId::EML,
    ChunkId::GRAF,
];

fn rank_of(id: ChunkId) -> Option<usize> {
    if id == ChunkId::MAIL {
        return Some(7);
    }
    ORDER.iter().position(|&k| k == id)
}

fn repeats(id: ChunkId) -> bool {
    matches!(
        id,
        ChunkId::CRET
            | ChunkId::PERS
            | ChunkId::RIZZ
            | ChunkId::NSPC
            | ChunkId::EML
            | ChunkId::MAIL
    )
}

impl Park {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let container = Container::parse(data)?;
        check_order(&container)?;
        let one = |id: ChunkId| {
            container
                .bodies(id)
                .next()
                .ok_or_else(|| Error::invalid(WHAT, format!("no {id} chunk")))
        };
        let info = Info::parse(one(ChunkId::INFO)?)?;
        let map = Map::parse(one(ChunkId::MAP)?)?;
        let stat = Stat::parse(one(ChunkId::STAT)?)?;
        let graph = Graph::parse(one(ChunkId::GRAF)?)?;
        let individuals =
            container.bodies(ChunkId::CRET).map(Individual::parse).collect::<Result<Vec<_>>>()?;
        let visitors =
            container.bodies(ChunkId::PERS).map(Individual::parse).collect::<Result<Vec<_>>>()?;
        let rizzo_records =
            container.bodies(ChunkId::RIZZ).map(RizzoRecord::parse).collect::<Result<Vec<_>>>()?;
        let species =
            container.bodies(ChunkId::NSPC).map(Species::parse).collect::<Result<Vec<_>>>()?;
        let emails = container
            .chunks
            .iter()
            .filter_map(|c| match c.id {
                ChunkId::EML => Some(Email::parse(c.body)),
                ChunkId::MAIL => Some(Email::parse_legacy(c.body)),
                _ => None,
            })
            .collect::<Result<Vec<_>>>()?;
        let chunks =
            container.chunks.iter().map(|c| RawChunk { id: c.id, body: c.body.to_vec() }).collect();
        Ok(Self {
            form_size: container.form_size,
            info,
            map,
            stat,
            individuals,
            visitors,
            rizzo_records,
            species,
            emails,
            graph,
            chunks,
        })
    }

    pub fn open(path: &Path) -> Result<Self> {
        let data =
            std::fs::read(path).map_err(|source| Error::Io { path: path.to_owned(), source })?;
        Self::parse(&data)
    }

    /// The file as the chunks would be written back (the stored bytes, unchanged).
    pub fn to_bytes(&self) -> Vec<u8> {
        let chunks: Vec<(ChunkId, &[u8])> =
            self.chunks.iter().map(|c| (c.id, c.body.as_slice())).collect();
        container::write(self.form_size, &chunks)
    }
}

/// Chunks must follow [`ORDER`], each kind once unless it [`repeats`].
fn check_order(container: &Container<'_>) -> Result<()> {
    let mut next = 0;
    for chunk in &container.chunks {
        let Some(rank) = rank_of(chunk.id) else {
            return Err(Error::invalid(
                WHAT,
                format!("unknown chunk {} at offset {}", chunk.id, chunk.offset),
            ));
        };
        if rank < next {
            return Err(Error::invalid(
                WHAT,
                format!("chunk {} at offset {} is out of order", chunk.id, chunk.offset),
            ));
        }
        for id in ORDER.iter().take(rank).skip(next) {
            if !repeats(*id) {
                return Err(Error::invalid(WHAT, format!("no {id} chunk before {}", chunk.id)));
            }
        }
        next = if repeats(chunk.id) { rank } else { rank + 1 };
    }
    if let Some(missing) = ORDER.iter().skip(next).find(|id| !repeats(**id)) {
        return Err(Error::invalid(WHAT, format!("no {missing} chunk")));
    }
    Ok(())
}

#[cfg(test)]
mod tests;

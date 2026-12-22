//! The chunk container: a `MIFF` header naming the form `PARK`, then a flat list of chunks.

use crate::reader::{Reader, to_usize};
use crate::{Error, Result};

const WHAT: &str = "saved park";

/// A four-character chunk ID, in reading order (`*b"MAP "`).
///
/// The file stores each ID as a little-endian `u32` of the multi-character constant, so the
/// bytes on disk are reversed: `MAP ` is written ` PAM`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkId(pub [u8; 4]);

impl ChunkId {
    pub const MIFF: Self = Self(*b"MIFF");
    pub const PARK: Self = Self(*b"PARK");
    pub const INFO: Self = Self(*b"INFO");
    pub const MAP: Self = Self(*b"MAP ");
    pub const STAT: Self = Self(*b"STAT");
    pub const CRET: Self = Self(*b"CRET");
    pub const PERS: Self = Self(*b"PERS");
    pub const RIZZ: Self = Self(*b"RIZZ");
    pub const NSPC: Self = Self(*b"NSPC");
    pub const EML: Self = Self(*b"EML ");
    pub const MAIL: Self = Self(*b"MAIL");
    pub const GRAF: Self = Self(*b"GRAF");

    /// The ID from its four bytes as stored on disk.
    pub fn from_disk(bytes: [u8; 4]) -> Self {
        let [a, b, c, d] = bytes;
        Self([d, c, b, a])
    }

    /// The four bytes as stored on disk.
    pub fn to_disk(self) -> [u8; 4] {
        let [a, b, c, d] = self.0;
        [d, c, b, a]
    }
}

impl std::fmt::Display for ChunkId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for &b in &self.0 {
            if b.is_ascii_graphic() || b == b' ' {
                write!(f, "{}", char::from(b))?;
            } else {
                write!(f, "\\x{b:02x}")?;
            }
        }
        Ok(())
    }
}

impl std::fmt::Debug for ChunkId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ChunkId({self})")
    }
}

/// One chunk: its ID, where it starts in the file, and its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk<'a> {
    pub id: ChunkId,
    /// File offset of the chunk header.
    pub offset: usize,
    pub body: &'a [u8],
}

/// The file split into chunks, without interpreting any body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container<'a> {
    /// The size field of the `MIFF` header. The game writes the sum of the chunk body sizes
    /// (no chunk headers, no form type), so it is smaller than the file.
    pub form_size: u32,
    pub chunks: Vec<Chunk<'a>>,
}

/// Size of the file header: `MIFF`, the form size, `PARK`.
pub const HEADER_LEN: usize = 12;
/// Size of a chunk header: ID and body size.
pub const CHUNK_HEADER_LEN: usize = 8;

impl<'a> Container<'a> {
    /// Splits a file into chunks. Chunks run back to back until the end of the file; the
    /// form size is not used to find the end.
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let mut r = Reader::new(data, WHAT);
        let magic = ChunkId::from_disk(r.u32()?.to_le_bytes());
        if magic != ChunkId::MIFF {
            return Err(r.error(format!("not a saved park: header {magic}, expected MIFF")));
        }
        let form_size = r.u32()?;
        let form = ChunkId::from_disk(r.u32()?.to_le_bytes());
        if form != ChunkId::PARK {
            return Err(r.error(format!("form type {form}, expected PARK")));
        }
        let mut chunks = Vec::new();
        while r.remaining() > 0 {
            let offset = r.pos();
            let id = ChunkId::from_disk(r.u32()?.to_le_bytes());
            let size = to_usize(r.u32()?);
            let body = r.bytes(size).map_err(|e| match e {
                Error::Truncated { needed, .. } => Error::invalid(
                    WHAT,
                    format!("chunk {id} at offset {offset}: body runs {needed} bytes past the end"),
                ),
                other => other,
            })?;
            chunks.push(Chunk { id, offset, body });
        }
        Ok(Self { form_size, chunks })
    }

    /// The bodies of every chunk with this ID, in file order.
    pub fn bodies(&self, id: ChunkId) -> impl Iterator<Item = &'a [u8]> + '_ {
        self.chunks.iter().filter(move |c| c.id == id).map(|c| c.body)
    }
}

/// Writes a container: header, then each chunk. Used by tests, fuzz seeds and tools.
pub fn write(form_size: u32, chunks: &[(ChunkId, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&ChunkId::MIFF.to_disk());
    out.extend_from_slice(&form_size.to_le_bytes());
    out.extend_from_slice(&ChunkId::PARK.to_disk());
    for (id, body) in chunks {
        out.extend_from_slice(&id.to_disk());
        let len = u32::try_from(body.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(body);
    }
    out
}

//! The `EML ` / legacy `MAIL` chunks (received emails), `RIZZ` chunks (Rizzo line usage),
//! and the `GRAF` chunk (the population graph slots).

use crate::reader::Reader;
use crate::{Result, text};

const WHAT_EMAIL: &str = "saved park EML chunk";
const WHAT_MAIL: &str = "saved park MAIL chunk";
const WHAT_RIZZ: &str = "saved park RIZZ chunk";
const WHAT_GRAPH: &str = "saved park GRAF chunk";

/// Size of an `EML ` body.
pub const EMAIL_LEN: usize = 48;
/// Size of a legacy `MAIL` body (same first 16 bytes as `EML `, without the date text).
pub const LEGACY_MAIL_LEN: usize = 16;
/// Size of a `RIZZ` body.
pub const RIZZ_LEN: usize = 8;
/// Offset and size of the date text in an `EML ` body.
pub const DATE_OFFSET: usize = 0x10;
pub const DATE_LEN: usize = 32;
/// Size of a `GRAF` body.
pub const GRAPH_LEN: usize = 20;

/// One email in the PDA's list (`EML ` or legacy 16-byte `MAIL`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    /// +0x00: the message's resource ID in `COMPUTER.SPD` type 7 (16000 + entry index).
    pub message: u32,
    /// +0x04: 1 once the message has been opened ("Read" tick), else 0;
    /// +0x08: deleted flag (always 0 in game-written saves);
    /// +0x0c: 1 once a question message was answered Yes, else 0.
    pub fields: [u32; 3],
    /// +0x10: the date shown in the list, e.g. `May. '00` (Windows-1252, NUL-terminated),
    /// or empty for legacy 16-byte `MAIL` chunks.
    pub date: String,
    /// The body as stored.
    pub raw: Vec<u8>,
}

impl Email {
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT_EMAIL);
        if body.len() != EMAIL_LEN {
            return Err(r.error(format!("{} bytes, expected {EMAIL_LEN}", body.len())));
        }
        let message = r.u32()?;
        let fields = [r.u32()?, r.u32()?, r.u32()?];
        let field = r.bytes(DATE_LEN)?;
        let Some(end) = field.iter().position(|&b| b == 0) else {
            return Err(r.error("date text has no terminating NUL"));
        };
        let date = text::decode(field.get(..end).unwrap_or_default());
        Ok(Self { message, fields, date, raw: body.to_vec() })
    }

    /// Parses a legacy 16-byte `MAIL` chunk (same leading words as `EML `, no date string).
    pub fn parse_legacy(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT_MAIL);
        if body.len() != LEGACY_MAIL_LEN {
            return Err(r.error(format!("{} bytes, expected {LEGACY_MAIL_LEN}", body.len())));
        }
        let message = r.u32()?;
        let fields = [r.u32()?, r.u32()?, r.u32()?];
        Ok(Self { message, fields, date: String::new(), raw: body.to_vec() })
    }

    pub fn read(&self) -> bool {
        self.fields[0] != 0
    }

    pub fn accepted(&self) -> bool {
        self.fields[2] != 0
    }

    /// The entry index in email group 16000, if the ID is in that group's range.
    pub fn entry(&self) -> Option<u32> {
        self.message.checked_sub(16000).filter(|&e| e < 1000)
    }
}

/// One `RIZZ` chunk: a Rizzo line ID and four usage flag bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RizzoRecord {
    pub line_id: u32,
    pub flags: [u8; 4],
    pub raw: [u8; RIZZ_LEN],
}

impl RizzoRecord {
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT_RIZZ);
        if body.len() != RIZZ_LEN {
            return Err(r.error(format!("{} bytes, expected {RIZZ_LEN}", body.len())));
        }
        let line_id = r.u32()?;
        let flags = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let mut raw = [0; RIZZ_LEN];
        raw.copy_from_slice(body);
        Ok(Self { line_id, flags, raw })
    }
}

/// The `GRAF` chunk: the species chosen in the five slots of the population graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Graph {
    /// Object type number per slot ("Species 1" … "Species 5"); 0 = none.
    pub slots: [u32; 5],
}

impl Graph {
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut r = Reader::new(body, WHAT_GRAPH);
        if body.len() != GRAPH_LEN {
            return Err(r.error(format!("{} bytes, expected {GRAPH_LEN}", body.len())));
        }
        Ok(Self { slots: [r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?] })
    }
}

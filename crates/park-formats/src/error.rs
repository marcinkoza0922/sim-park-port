use std::io;
use std::path::PathBuf;

/// A parse or I/O failure, naming the structure being read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{what}: unexpected end of data at offset {offset} ({needed} more bytes needed)")]
    Truncated { what: &'static str, offset: usize, needed: usize },
    #[error("{what}: {reason}")]
    Invalid { what: &'static str, reason: String },
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    pub(crate) fn invalid(what: &'static str, reason: impl Into<String>) -> Self {
        Self::Invalid { what, reason: reason.into() }
    }
}

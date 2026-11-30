//! Readers for SimPark's original data formats.
//!
//! Every parser works on untrusted bytes: malformed input yields an [`Error`], never a panic.
//! The byte-level specs are in `docs/formats/`.

pub mod bmp;
pub mod dwd;
mod error;
pub mod game_dir;
pub mod palette;
mod reader;
pub mod spd;
pub mod sprite;
pub mod text;

pub use error::{Error, Result};

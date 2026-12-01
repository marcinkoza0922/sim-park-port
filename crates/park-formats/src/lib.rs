//! Readers for SimPark's original data formats.
//!
//! Every parser works on untrusted bytes: malformed input yields an [`Error`], never a panic.
//! The byte-level specs are in `docs/formats/`.

pub mod anim_def;
pub mod bmp;
pub mod call_text;
pub mod dwd;
pub mod email;
pub mod encyclopedia;
mod error;
pub mod game_dir;
pub mod ini;
pub mod object_table;
pub mod palette;
pub mod pe_cursor;
pub mod prk;
mod reader;
pub mod rizzo_script;
pub mod spd;
pub mod sprite;
pub mod text;

pub use error::{Error, Result};

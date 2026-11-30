//! Drives the original SimPark under Wine for observation: sets up a reference install, starts
//! and stops it (headless inside gamescope by default), sends clicks and keys in 640×480 game
//! coordinates, captures the screen, and reads the date and money from it.
//!
//! Used by observation tasks only; nothing here reads or analyses the original code. See
//! `docs/research/observations/README.md`.

pub mod audio;
pub mod capture;
pub mod display;
pub mod font;
pub mod image;
pub mod input;
pub mod paths;
pub mod readout;
pub mod sample;
pub mod segment;
pub mod session;
pub mod setup;
pub mod wine;

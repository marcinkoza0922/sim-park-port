//! Drives the original SimPark under Wine for observation: sets up a reference install, starts
//! and stops it (headless inside gamescope by default), sends clicks and keys in 640×480 game
//! coordinates, captures the screen (once, in bursts or as a long sampled run), reads the
//! date and money from it, records the game's sound, and keeps that sound off the desktop.
//!
//! Used by observation tasks only; nothing here reads or analyses the original code. See
//! `docs/research/observations/README.md`.

pub mod audio;
pub mod burst;
pub mod capture;
pub mod display;
pub mod focus;
pub mod font;
pub mod guard;
pub mod image;
pub mod input;
pub mod menu;
pub mod origin;
pub mod paths;
pub mod readout;
pub mod record;
pub mod region;
pub mod sample;
pub mod segment;
pub mod session;
pub mod setup;
pub mod streams;
pub mod wine;

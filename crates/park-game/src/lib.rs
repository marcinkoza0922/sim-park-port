//! The SimPark game shell: the start-up sequence, the launch screens and the park view on
//! `park-platform`, driving `park-sim` and drawing with `park-render`.
//!
//! Screens form a state machine ([`screen::Screen`]); the [`shell::Shell`] implements the
//! platform's `Game` trait around it. [`headless`] runs the same shell from a script of inputs
//! and writes frames to PNG, for tests and for comparing with the original. Design notes:
//! `docs/design/game-shell.md`.

pub mod certificate;
pub mod cli;
pub mod common;
pub mod config;
pub mod export;
pub mod headless;
pub mod input;
pub mod launch;
mod logger;
pub mod park;
pub mod pda;
pub mod rizzo;
pub mod save;
pub mod screen;
pub mod settings_ui;
pub mod shell;
pub mod sound;
pub mod text;
pub mod touch;
pub mod touch_ui;
pub mod ui;
pub mod video;

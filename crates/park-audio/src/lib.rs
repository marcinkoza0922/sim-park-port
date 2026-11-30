//! Audio runtime for the port: a deterministic fixed-point mixer for the game's 8-bit sounds,
//! streamed background music, and output (offline always, cpal behind the `cpal` feature).
//!
//! Design: `docs/design/audio.md`. In short:
//!
//! - [`channel`] makes a pair: the game thread keeps the [`Audio`] handle and sends commands
//!   through it; the [`Mixer`] goes to whatever produces output (the cpal callback, or an
//!   [`Offline`] renderer) and turns those commands into samples.
//! - The two sides talk only through lock-free single-producer single-consumer queues. The
//!   mixer never locks, allocates or frees: sounds it is done with travel back to the game
//!   thread, which drops them in [`Audio::update`].
//! - Mixing is integer arithmetic throughout, so the output for a given sequence of commands and
//!   render calls is the same on every platform, sample for sample.

mod bank;
mod command;
mod handle;
mod mixer;
mod music;
mod offline;
#[cfg(feature = "cpal")]
mod output_cpal;
mod ramp;
mod resample;
mod sound;
mod stats;
mod volume;
pub mod wav;

pub use bank::SoundBank;
pub use command::{EndReason, Looping, PlayParams, Priority, VoiceEnd, VoiceId};
pub use handle::{Audio, Config, channel};
pub use mixer::Mixer;
pub use music::{DwdStream, MusicSource};
pub use offline::Offline;
#[cfg(feature = "cpal")]
pub use output_cpal::{CpalOutput, OutputError};
pub use resample::Interpolation;
pub use sound::{Sound, SoundError};
pub use stats::Stats;
pub use volume::{Bus, Volume};

/// The rate every sound in the retail data uses (`docs/formats/dwd.md`).
pub const GAME_RATE: u32 = 22_050;

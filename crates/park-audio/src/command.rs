//! What the game thread tells the mixer, and what the mixer sends back.

use crate::sound::Sound;
use crate::volume::{Bus, Volume};

/// Names one playing sound. Assigned by the game thread, unique per [`crate::Audio`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceId(pub u64);

/// Whether and where a voice loops. Positions are source frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Looping {
    /// Play once and end.
    #[default]
    Once,
    /// Repeat the whole sound until stopped.
    Forever,
    /// Play from the start; on reaching `end`, jump back to `start`, until stopped. Clamped to
    /// the sound; an empty range plays once.
    Range { start: u32, end: u32 },
}

/// Decides which voice gives way when every voice is busy (see [`PlayParams::priority`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Priority(pub u8);

impl Priority {
    pub const LOW: Self = Self(64);
    pub const NORMAL: Self = Self(128);
    pub const HIGH: Self = Self(192);
}

impl Default for Priority {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// How to play a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PlayParams {
    pub volume: Volume,
    pub bus: Bus,
    pub looping: Looping,
    /// When all voices are busy, the new sound takes the place of a voice that is already
    /// fading out, else of the lowest-priority voice whose priority is not above its own
    /// (the oldest such voice on a tie). If every voice outranks it, the new sound is dropped.
    pub priority: Priority,
    /// Fade in from silence over this many milliseconds (0 starts at full volume).
    pub fade_in_ms: u32,
}

impl PlayParams {
    #[must_use]
    pub fn looping(mut self, looping: Looping) -> Self {
        self.looping = looping;
        self
    }

    #[must_use]
    pub fn volume(mut self, volume: Volume) -> Self {
        self.volume = volume;
        self
    }

    #[must_use]
    pub fn bus(mut self, bus: Bus) -> Self {
        self.bus = bus;
        self
    }

    #[must_use]
    pub fn priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    #[must_use]
    pub fn fade_in_ms(mut self, ms: u32) -> Self {
        self.fade_in_ms = ms;
        self
    }
}

/// Why a voice stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndReason {
    /// It played to its end.
    Finished,
    /// The game stopped it (after its fade-out, if any).
    Stopped,
    /// A newer sound took its voice.
    Stolen,
    /// It never started: every voice was busy with higher-priority sounds.
    Rejected,
}

/// A voice that has ended, reported by [`crate::Audio::update`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VoiceEnd {
    pub id: VoiceId,
    pub reason: EndReason,
}

/// A music track on its way to the mixer: the consuming end of its stream and its rate.
#[derive(Debug)]
pub(crate) struct Track {
    pub(crate) samples: rtrb::Consumer<i16>,
    pub(crate) rate: u32,
}

/// Game thread to mixer.
#[derive(Debug)]
pub(crate) enum Command {
    Play {
        id: VoiceId,
        sound: Sound,
        params: PlayParams,
    },
    Stop {
        id: VoiceId,
        fade_ms: u32,
    },
    SetVolume {
        id: VoiceId,
        volume: Volume,
        fade_ms: u32,
    },
    StopAll {
        bus: Option<Bus>,
        fade_ms: u32,
    },
    SetBusVolume {
        bus: Bus,
        volume: Volume,
        fade_ms: u32,
    },
    SetMasterVolume {
        volume: Volume,
        fade_ms: u32,
    },
    /// Starts a track, crossfading from the current one over `fade_ms`.
    PlayMusic {
        track: Track,
        fade_ms: u32,
    },
    StopMusic {
        fade_ms: u32,
    },
}

/// Mixer to game thread. Every heap object the mixer received comes back in one of these, so
/// the audio thread never frees memory.
#[derive(Debug)]
pub(crate) enum Event {
    Ended { end: VoiceEnd, sound: Sound },
    MusicEnded(Track),
}

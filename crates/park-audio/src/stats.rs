//! Counters shared between the mixer and the game thread, for debugging and QA overlays.

use std::sync::atomic::{AtomicU64, Ordering};

/// Lock-free counters. Read them with [`crate::Audio::stats`]; relaxed ordering, so values are
/// approximate while audio is running.
#[derive(Debug, Default)]
pub struct Stats {
    frames: AtomicU64,
    music_underruns: AtomicU64,
    stolen: AtomicU64,
    rejected: AtomicU64,
    audio_thread_frees: AtomicU64,
    output_errors: AtomicU64,
}

impl Stats {
    /// Output frames rendered so far.
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }

    /// Music samples the mixer needed but the stream hadn't supplied yet (played as silence).
    pub fn music_underruns(&self) -> u64 {
        self.music_underruns.load(Ordering::Relaxed)
    }

    /// Voices that gave way to a newer sound.
    pub fn stolen(&self) -> u64 {
        self.stolen.load(Ordering::Relaxed)
    }

    /// Sounds dropped because every voice outranked them.
    pub fn rejected(&self) -> u64 {
        self.rejected.load(Ordering::Relaxed)
    }

    /// Objects the mixer had to drop itself because the return queue was full (should stay 0;
    /// each one may have freed memory on the audio thread).
    pub fn audio_thread_frees(&self) -> u64 {
        self.audio_thread_frees.load(Ordering::Relaxed)
    }

    /// Errors reported by the output device.
    pub fn output_errors(&self) -> u64 {
        self.output_errors.load(Ordering::Relaxed)
    }

    pub(crate) fn add_frames(&self, n: u64) {
        self.frames.fetch_add(n, Ordering::Relaxed);
    }

    pub(crate) fn add_music_underruns(&self, n: u64) {
        self.music_underruns.fetch_add(n, Ordering::Relaxed);
    }

    pub(crate) fn add_stolen(&self) {
        self.stolen.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn add_rejected(&self) {
        self.rejected.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn add_audio_thread_free(&self) {
        self.audio_thread_frees.fetch_add(1, Ordering::Relaxed);
    }

    #[cfg_attr(not(feature = "cpal"), expect(dead_code, reason = "used by the cpal output"))]
    pub(crate) fn add_output_error(&self) {
        self.output_errors.fetch_add(1, Ordering::Relaxed);
    }
}

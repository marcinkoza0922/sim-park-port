//! The voice channel (`rizzo.md` §9–§10): Rizzo's clips, the peek calls, the exit sounds and
//! the visitors' remarks share it, and starting a clip stops the one playing. While a
//! microphone report is queued or playing, every other request is ignored. The report's
//! clips follow each other: every 50 ms the channel checks whether it is idle and starts the
//! next. Lengths come from the clips themselves, so the timing is the same without a sound
//! device.

use std::collections::VecDeque;

use crate::sound::{Sounds, VoiceClip};

/// How often the sound service looks at the channel.
pub const SERVICE_MS: u64 = 50;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VoiceChannel {
    /// The clip playing and when it ends (shell time).
    playing: Option<(VoiceClip, u64)>,
    /// The report's clips still to start.
    queue: VecDeque<u32>,
    /// A report is queued or playing.
    report: bool,
    next_service: u64,
}

impl VoiceChannel {
    /// Starts `clip` now, cutting the clip playing; ignored (false) during a report.
    pub fn say(&mut self, clip: VoiceClip, now: u64, sounds: &mut Sounds) -> bool {
        if self.report {
            return false;
        }
        let ms = sounds.play_voice(clip);
        self.playing = Some((clip, now + ms));
        true
    }

    /// Queues a microphone report, replacing a queue still waiting; a clip already playing
    /// finishes first.
    pub fn report(&mut self, clips: &[u32], now: u64, sounds: &mut Sounds) {
        self.queue = clips.iter().copied().collect();
        self.report = !self.queue.is_empty();
        self.next_service = self.next_service.max(now);
        self.update(now, sounds);
    }

    /// Whether a report is queued or playing.
    pub fn reporting(&self) -> bool {
        self.report
    }

    /// The clip playing now, if any.
    pub fn playing(&self, now: u64) -> Option<VoiceClip> {
        self.playing.filter(|&(_, end)| now < end).map(|(c, _)| c)
    }

    /// Whether a non-report voice clip is still playing (`rizzo.md` §8, R14: post-step voice
    /// wait blocks only on Rizzo's own clip, not when Sound is Off or a report holds the channel).
    pub fn rizzo_busy(&self, now: u64) -> bool {
        !self.report && self.playing(now).is_some()
    }

    /// The sound service: every 50 ms, an idle channel starts the report's next clip.
    pub fn update(&mut self, now: u64, sounds: &mut Sounds) {
        if now < self.next_service {
            return;
        }
        self.next_service = now + SERVICE_MS;
        if self.playing(now).is_some() {
            return;
        }
        self.playing = None;
        match self.queue.pop_front() {
            Some(n) => {
                let clip = VoiceClip::Rizzo(n);
                let ms = sounds.play_voice(clip);
                self.playing = Some((clip, now + ms));
            }
            None => self.report = false,
        }
    }
}

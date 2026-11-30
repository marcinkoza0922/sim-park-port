//! Rendering without a device: for tests, headless runs and WAV export.

use crate::handle::{Audio, Config, channel};
use crate::mixer::Mixer;

/// Frames rendered between music top-ups. Small enough that the music buffer (at least a
/// few hundred milliseconds) never runs dry, so offline output never has underruns.
const CHUNK: usize = 1024;

/// A handle and mixer on one thread. Commands sent through [`Self::audio`] take effect at the
/// next render, so a given sequence of commands and renders always gives the same samples.
#[derive(Debug)]
pub struct Offline {
    audio: Audio,
    mixer: Mixer,
    channels: usize,
}

impl Offline {
    /// Renders `channels` interleaved channels (the mono mix copied to each).
    pub fn new(config: &Config, channels: usize) -> Self {
        let (audio, mixer) = channel(config);
        Self { audio, mixer, channels: channels.max(1) }
    }

    pub fn audio(&mut self) -> &mut Audio {
        &mut self.audio
    }

    pub fn rate(&self) -> u32 {
        self.mixer.rate()
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Fills `out` (interleaved), topping up the music as it goes.
    pub fn render_into(&mut self, out: &mut [i16]) {
        for chunk in out.chunks_mut(CHUNK * self.channels) {
            self.audio.service();
            self.mixer.render_i16(chunk, self.channels);
        }
        self.audio.service();
    }

    /// Renders `frames` frames.
    pub fn render(&mut self, frames: usize) -> Vec<i16> {
        let mut out = vec![0; frames * self.channels];
        self.render_into(&mut out);
        out
    }

    /// Renders until no voice or music is left, or `max_frames` frames, whichever is first.
    /// Looping sounds keep going until stopped, so they always run to `max_frames`.
    pub fn render_until_idle(&mut self, max_frames: usize) -> Vec<i16> {
        let mut out = Vec::new();
        let mut chunk = vec![0; CHUNK * self.channels];
        self.audio.service();
        while out.len() < max_frames * self.channels
            && (self.audio.playing() > 0 || self.audio.music_playing())
        {
            let frames = CHUNK.min(max_frames - out.len() / self.channels);
            let Some(buf) = chunk.get_mut(..frames * self.channels) else { break };
            self.render_into(buf);
            out.extend_from_slice(buf);
        }
        out
    }
}

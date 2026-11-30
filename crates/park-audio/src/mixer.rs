//! The audio-thread side: applies commands and renders the mix.
//!
//! Everything here is real-time safe: no locks, no allocation, no freeing (objects the mixer
//! is done with go back to the game thread through the event queue).

mod music;
#[cfg(test)]
mod tests;
mod voice;

use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;

use rtrb::{Consumer, Producer};

use crate::command::{Command, EndReason, Event, PlayParams, VoiceEnd, VoiceId};
use crate::ramp::{Ramp, ms_to_frames};
use crate::resample::Interpolation;
use crate::sound::Sound;
use crate::stats::Stats;
use crate::volume::{Bus, Volume};
use music::MusicSlot;
use voice::Voice;

/// Frames mixed at a time; output buffers of any size are rendered in blocks of this.
const BLOCK: usize = 256;

/// Renders the mix. Made by [`crate::channel`]; hand it to the output (it is `Send`).
pub struct Mixer {
    rate: u32,
    interpolation: Interpolation,
    commands: Consumer<Command>,
    outbox: Outbox,
    voices: Vec<Option<Voice>>,
    next_seq: u64,
    buses: [Ramp; 2],
    master: Ramp,
    /// The current track, and one fading out after being replaced or stopped.
    music: [Option<MusicSlot>; 2],
    acc: Vec<i64>,
    bus_gain: [Vec<u32>; 2],
    mixed: Vec<i16>,
}

impl fmt::Debug for Mixer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mixer")
            .field("rate", &self.rate)
            .field("voices", &self.voices.iter().flatten().count())
            .field("max_voices", &self.voices.len())
            .field("music", &self.music.iter().flatten().count())
            .finish_non_exhaustive()
    }
}

impl Mixer {
    pub(crate) fn new(
        rate: u32,
        max_voices: usize,
        interpolation: Interpolation,
        commands: Consumer<Command>,
        events: Producer<Event>,
        stats: Arc<Stats>,
    ) -> Self {
        // Room for everything that can be in flight at once, should the game thread fall
        // behind on draining events.
        let backlog = VecDeque::with_capacity(max_voices + 8);
        Self {
            rate: rate.max(1),
            interpolation,
            commands,
            outbox: Outbox { events, backlog, stats },
            voices: std::iter::repeat_with(|| None).take(max_voices).collect(),
            next_seq: 0,
            buses: [Ramp::at(Volume::UNITY_Q16); 2],
            master: Ramp::at(Volume::UNITY_Q16),
            music: [None, None],
            acc: vec![0; BLOCK],
            bus_gain: [vec![0; BLOCK], vec![0; BLOCK]],
            mixed: vec![0; BLOCK],
        }
    }

    /// The output rate in Hz.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Applies pending commands, then fills `out` with interleaved frames of `channels`
    /// samples (the mono mix copied to each), converting each sample with `convert`.
    /// A trailing partial frame is filled with silence.
    pub fn render<T: Copy>(&mut self, out: &mut [T], channels: usize, convert: impl Fn(i16) -> T) {
        self.apply_commands();
        let channels = channels.max(1);
        let mut frames_done = 0;
        let mut blocks = out.chunks_exact_mut(BLOCK * channels);
        for block in &mut blocks {
            self.mix_block(BLOCK);
            write_frames(block, channels, &self.mixed, &convert);
            frames_done += BLOCK;
        }
        let rest = blocks.into_remainder();
        let frames = rest.len() / channels;
        if frames > 0 {
            self.mix_block(frames);
            frames_done += frames;
        }
        write_frames(rest, channels, &self.mixed, &convert);
        self.outbox.flush();
        self.outbox.stats.add_frames(u64::try_from(frames_done).unwrap_or(u64::MAX));
    }

    /// [`Self::render`] to 16-bit samples.
    pub fn render_i16(&mut self, out: &mut [i16], channels: usize) {
        self.render(out, channels, |s| s);
    }

    /// [`Self::render`] to floating point in -1.0..1.0.
    pub fn render_f32(&mut self, out: &mut [f32], channels: usize) {
        self.render(out, channels, |s| f32::from(s) / 32768.0);
    }

    fn apply_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            self.apply(command);
        }
    }

    fn apply(&mut self, command: Command) {
        let rate = self.rate;
        let frames = move |ms| ms_to_frames(ms, rate);
        match command {
            Command::Play { id, sound, params } => self.start(id, sound, &params),
            Command::Stop { id, fade_ms } => {
                if let Some(slot) = self.voices.iter_mut().find(|v| is_voice(v.as_ref(), id)) {
                    stop(slot, frames(fade_ms), &mut self.outbox);
                }
            }
            Command::SetVolume { id, volume, fade_ms } => {
                if let Some(voice) = self.voices.iter_mut().flatten().find(|v| v.id == id) {
                    voice.set_volume(volume, frames(fade_ms));
                }
            }
            Command::StopAll { bus, fade_ms } => {
                let fade = frames(fade_ms);
                for slot in &mut self.voices {
                    if slot.as_ref().is_some_and(|v| bus.is_none_or(|b| v.bus == b)) {
                        stop(slot, fade, &mut self.outbox);
                    }
                }
            }
            Command::SetBusVolume { bus, volume, fade_ms } => {
                if let Some(ramp) = self.buses.get_mut(bus.index()) {
                    ramp.set(volume.q16(), frames(fade_ms));
                }
            }
            Command::SetMasterVolume { volume, fade_ms } => {
                self.master.set(volume.q16(), frames(fade_ms));
            }
            Command::PlayMusic { track, fade_ms } => {
                let fade = frames(fade_ms);
                self.retire_music(fade);
                let slot = MusicSlot::new(track, self.rate, self.interpolation, fade);
                self.music[0] = Some(slot);
            }
            Command::StopMusic { fade_ms } => self.retire_music(frames(fade_ms)),
        }
    }

    /// Moves the current track out, fading over `fade` frames (or ending it at once), and ends
    /// any track that was already fading out.
    fn retire_music(&mut self, fade: u32) {
        let [current, outgoing] = &mut self.music;
        if let Some(old) = outgoing.take() {
            self.outbox.send(Event::MusicEnded(old.track));
        }
        if let Some(mut slot) = current.take() {
            if fade == 0 {
                self.outbox.send(Event::MusicEnded(slot.track));
            } else {
                slot.fade_out(fade);
                *outgoing = Some(slot);
            }
        }
    }

    fn start(&mut self, id: VoiceId, sound: Sound, params: &PlayParams) {
        let free = self.voices.iter().position(Option::is_none);
        let index = free.or_else(|| {
            // Steal: a fading voice first, then the lowest priority not above the new
            // sound's, oldest first.
            let victim = self
                .voices
                .iter()
                .enumerate()
                .filter_map(|(i, v)| v.as_ref().map(|v| (i, v)))
                .filter(|(_, v)| v.is_stopping() || v.priority <= params.priority)
                .min_by_key(|(_, v)| (!v.is_stopping(), v.priority, v.seq))
                .map(|(i, _)| i)?;
            let old = self.voices.get_mut(victim)?.take()?;
            self.outbox.stats.add_stolen();
            self.outbox.end(old, EndReason::Stolen);
            Some(victim)
        });
        let Some(slot) = index.and_then(|i| self.voices.get_mut(i)) else {
            self.outbox.stats.add_rejected();
            let end = VoiceEnd { id, reason: EndReason::Rejected };
            self.outbox.send(Event::Ended { end, sound });
            return;
        };
        let fade_in = ms_to_frames(params.fade_in_ms, self.rate);
        let seq = self.next_seq;
        self.next_seq += 1;
        *slot = Some(Voice::new(id, sound, params, seq, self.rate, self.interpolation, fade_in));
    }

    /// Mixes `frames` (at most `BLOCK`) frames into `self.mixed`.
    fn mix_block(&mut self, frames: usize) {
        let Self { acc, bus_gain, mixed, voices, music, buses, master, outbox, .. } = self;
        let (Some(acc), Some(mixed)) = (acc.get_mut(..frames), mixed.get_mut(..frames)) else {
            return;
        };
        acc.fill(0);
        for (gains, ramp) in bus_gain.iter_mut().zip(buses.iter_mut()) {
            gains.iter_mut().take(frames).for_each(|g| *g = ramp.next());
        }
        let [effects_gain, music_gain] = bus_gain;
        for slot in voices.iter_mut() {
            let Some(voice) = slot else { continue };
            let gains = match voice.bus {
                Bus::Effects => &*effects_gain,
                Bus::Music => &*music_gain,
            };
            if let Some(reason) = voice.mix(acc, gains)
                && let Some(voice) = slot.take()
            {
                outbox.end(voice, reason);
            }
        }
        for slot in music.iter_mut() {
            let Some(track) = slot else { continue };
            let result = track.mix(acc, music_gain);
            if result.underruns > 0 {
                outbox.stats.add_music_underruns(result.underruns);
            }
            if result.ended
                && let Some(track) = slot.take()
            {
                outbox.send(Event::MusicEnded(track.track));
            }
        }
        for (out, &sum) in mixed.iter_mut().zip(acc.iter()) {
            let scaled = (sum * i64::from(master.next())) >> 16;
            let clipped = scaled.clamp(i64::from(i16::MIN), i64::from(i16::MAX));
            *out = i16::try_from(clipped).unwrap_or_default();
        }
    }
}

fn is_voice(voice: Option<&Voice>, id: VoiceId) -> bool {
    voice.is_some_and(|v| v.id == id)
}

/// Stops the voice in `slot`: at once if `fade` is 0, else after fading out.
fn stop(slot: &mut Option<Voice>, fade: u32, outbox: &mut Outbox) {
    if fade == 0 {
        if let Some(voice) = slot.take() {
            outbox.end(voice, EndReason::Stopped);
        }
    } else if let Some(voice) = slot {
        voice.fade_out(fade);
    }
}

fn write_frames<T: Copy>(
    out: &mut [T],
    channels: usize,
    mixed: &[i16],
    convert: impl Fn(i16) -> T,
) {
    let mut frames = out.chunks_exact_mut(channels);
    for (frame, &sample) in (&mut frames).zip(mixed) {
        frame.fill(convert(sample));
    }
    frames.into_remainder().fill(convert(0));
}

/// The return path to the game thread, with a fixed-capacity overflow.
struct Outbox {
    events: Producer<Event>,
    backlog: VecDeque<Event>,
    stats: Arc<Stats>,
}

impl Outbox {
    fn end(&mut self, voice: Voice, reason: EndReason) {
        let end = VoiceEnd { id: voice.id, reason };
        self.send(Event::Ended { end, sound: voice.sound });
    }

    fn send(&mut self, event: Event) {
        self.flush();
        let event = if self.backlog.is_empty() {
            match self.events.push(event) {
                Ok(()) => return,
                Err(rtrb::PushError::Full(event)) => event,
            }
        } else {
            event
        };
        if self.backlog.len() < self.backlog.capacity() {
            self.backlog.push_back(event);
        } else {
            // Last resort: dropping it here may free memory on the audio thread.
            self.stats.add_audio_thread_free();
            drop(event);
        }
    }

    fn flush(&mut self) {
        while !self.events.is_full()
            && let Some(event) = self.backlog.pop_front()
        {
            if let Err(rtrb::PushError::Full(event)) = self.events.push(event) {
                self.backlog.push_front(event);
                return;
            }
        }
    }
}

//! One playing sound in the mixer.

use crate::command::{EndReason, Looping, PlayParams, Priority, VoiceId};
use crate::ramp::Ramp;
use crate::resample::{Interpolation, Resampler};
use crate::sound::Sound;
use crate::volume::{Bus, Volume};

#[derive(Debug)]
pub(crate) struct Voice {
    pub(crate) id: VoiceId,
    pub(crate) sound: Sound,
    pub(crate) bus: Bus,
    pub(crate) priority: Priority,
    /// Start order, for stealing the oldest voice.
    pub(crate) seq: u64,
    /// Next source frame to read.
    cursor: usize,
    /// `[start, end)` to repeat, in source frames.
    loop_range: Option<(usize, usize)>,
    resampler: Resampler,
    gain: Ramp,
    stopping: bool,
}

impl Voice {
    pub(crate) fn new(
        id: VoiceId,
        sound: Sound,
        params: &PlayParams,
        seq: u64,
        output_rate: u32,
        interpolation: Interpolation,
        fade_in_frames: u32,
    ) -> Self {
        let len = sound.frames();
        let clamp = |frame: u32| usize::try_from(frame).unwrap_or(usize::MAX).min(len);
        let loop_range = match params.looping {
            Looping::Once => None,
            Looping::Forever => Some((0, len)),
            Looping::Range { start, end } => Some((clamp(start), clamp(end))),
        }
        .filter(|(start, end)| start < end);
        let mut gain = Ramp::at(if fade_in_frames > 0 { 0 } else { params.volume.q16() });
        gain.set(params.volume.q16(), fade_in_frames);
        Self {
            id,
            resampler: Resampler::new(sound.rate(), output_rate, interpolation),
            sound,
            bus: params.bus,
            priority: params.priority,
            seq,
            cursor: 0,
            loop_range,
            gain,
            stopping: false,
        }
    }

    pub(crate) fn is_stopping(&self) -> bool {
        self.stopping
    }

    /// Fades to silence over `frames` (at least one) and then ends.
    pub(crate) fn fade_out(&mut self, frames: u32) {
        self.stopping = true;
        self.gain.set(0, frames.max(1));
    }

    /// Changes the volume; ignored while fading out.
    pub(crate) fn set_volume(&mut self, volume: Volume, frames: u32) {
        if !self.stopping {
            self.gain.set(volume.q16(), frames);
        }
    }

    /// Adds this voice to `acc`, one sample per frame, scaled by its own gain and the bus gain
    /// of each frame (both 16.16). Returns why it ended, if it did.
    pub(crate) fn mix(&mut self, acc: &mut [i64], bus_gain: &[u32]) -> Option<EndReason> {
        let Self { sound, cursor, loop_range, resampler, gain, stopping, .. } = self;
        let samples = sound.samples();
        for (out, &bus) in acc.iter_mut().zip(bus_gain) {
            let pull = || {
                if let Some((start, end)) = *loop_range
                    && *cursor >= end
                {
                    *cursor = start;
                }
                let sample = samples.get(*cursor).copied();
                *cursor += 1;
                sample
            };
            let Some(sample) = resampler.next(pull) else {
                return Some(EndReason::Finished);
            };
            let g = (i64::from(gain.next()) * i64::from(bus)) >> 16;
            *out += (sample * g) >> 16;
            if *stopping && gain.is_settled() {
                return Some(EndReason::Stopped);
            }
        }
        None
    }
}

//! A music track being played from its stream.

use crate::command::Track;
use crate::ramp::Ramp;
use crate::resample::{Interpolation, Resampler};
use crate::volume::Volume;

#[derive(Debug)]
pub(crate) struct MusicSlot {
    pub(crate) track: Track,
    resampler: Resampler,
    gain: Ramp,
    stopping: bool,
}

/// What a block of music mixing found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MusicMix {
    pub(crate) ended: bool,
    pub(crate) underruns: u64,
}

impl MusicSlot {
    pub(crate) fn new(
        track: Track,
        output_rate: u32,
        interpolation: Interpolation,
        fade_in: u32,
    ) -> Self {
        let mut gain = Ramp::at(if fade_in > 0 { 0 } else { Volume::UNITY_Q16 });
        gain.set(Volume::UNITY_Q16, fade_in);
        Self {
            resampler: Resampler::new(track.rate, output_rate, interpolation),
            track,
            gain,
            stopping: false,
        }
    }

    pub(crate) fn fade_out(&mut self, frames: u32) {
        self.stopping = true;
        self.gain.set(0, frames.max(1));
    }

    /// Adds the track to `acc`. A stream that has nothing ready yet plays silence (an
    /// underrun); a stream whose producer has gone and that is drained has ended.
    pub(crate) fn mix(&mut self, acc: &mut [i64], bus_gain: &[u32]) -> MusicMix {
        let Self { track, resampler, gain, stopping } = self;
        let mut underruns = 0;
        for (out, &bus) in acc.iter_mut().zip(bus_gain) {
            let pull = || match track.samples.pop() {
                Ok(sample) => Some(sample),
                // The producer may have pushed its last samples just before leaving.
                Err(_) if track.samples.is_abandoned() => track.samples.pop().ok(),
                Err(_) => {
                    underruns += 1;
                    Some(0)
                }
            };
            let Some(sample) = resampler.next(pull) else {
                return MusicMix { ended: true, underruns };
            };
            let g = (i64::from(gain.next()) * i64::from(bus)) >> 16;
            *out += (sample * g) >> 16;
            if *stopping && gain.is_settled() {
                return MusicMix { ended: true, underruns };
            }
        }
        MusicMix { ended: false, underruns }
    }
}

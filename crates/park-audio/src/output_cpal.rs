//! Real output through cpal (feature `cpal`): ALSA on Linux, `CoreAudio` on macOS, WASAPI on
//! Windows, `AAudio` on Android. cpal hides the platform; nothing here is OS-specific.

use std::fmt;
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::handle::{Audio, Config, channel};
use crate::mixer::Mixer;
use crate::stats::Stats;

#[derive(Debug, thiserror::Error)]
pub enum OutputError {
    #[error("no audio output device")]
    NoDevice,
    #[error("unsupported device sample format {0}")]
    Format(SampleFormat),
    #[error(transparent)]
    Cpal(#[from] cpal::Error),
}

/// A running output stream on the default device. Dropping it stops the sound.
pub struct CpalOutput {
    stream: cpal::Stream,
    rate: u32,
    channels: u16,
    format: SampleFormat,
}

impl fmt::Debug for CpalOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CpalOutput")
            .field("rate", &self.rate)
            .field("channels", &self.channels)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl CpalOutput {
    /// Opens the default output device at its preferred rate and format and starts playing.
    /// `config.output_rate` is replaced by the device's rate.
    pub fn open_default(config: Config) -> Result<(Audio, Self), OutputError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or(OutputError::NoDevice)?;
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let stream_config: StreamConfig = supported.into();
        let (audio, mixer) = channel(&Config { output_rate: stream_config.sample_rate, ..config });
        let stats = audio.stats_arc();
        let stream = match format {
            SampleFormat::I8 => build::<i8>(&device, &stream_config, mixer, stats),
            SampleFormat::I16 => build::<i16>(&device, &stream_config, mixer, stats),
            SampleFormat::I32 => build::<i32>(&device, &stream_config, mixer, stats),
            SampleFormat::U8 => build::<u8>(&device, &stream_config, mixer, stats),
            SampleFormat::U16 => build::<u16>(&device, &stream_config, mixer, stats),
            SampleFormat::U32 => build::<u32>(&device, &stream_config, mixer, stats),
            SampleFormat::F32 => build::<f32>(&device, &stream_config, mixer, stats),
            SampleFormat::F64 => build::<f64>(&device, &stream_config, mixer, stats),
            other => return Err(OutputError::Format(other)),
        }?;
        stream.play()?;
        let output = Self {
            stream,
            rate: stream_config.sample_rate,
            channels: stream_config.channels,
            format,
        };
        Ok((audio, output))
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    /// Pauses the device (e.g. when an Android activity goes to the background).
    pub fn pause(&self) -> Result<(), OutputError> {
        Ok(self.stream.pause()?)
    }

    pub fn resume(&self) -> Result<(), OutputError> {
        Ok(self.stream.play()?)
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    mut mixer: Mixer,
    stats: Arc<Stats>,
) -> Result<cpal::Stream, OutputError>
where
    T: SizedSample + FromSample<i16>,
{
    let channels = usize::from(config.channels);
    // The callback only renders: no locks, no allocation (see `Mixer`).
    let data = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        mixer.render(out, channels, T::from_sample);
    };
    let error = move |_: cpal::Error| stats.add_output_error();
    Ok(device.build_output_stream(*config, data, error, None)?)
}

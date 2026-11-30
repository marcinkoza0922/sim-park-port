//! The game-thread side: the [`Audio`] handle and [`channel`], which pairs it with a mixer.

use std::collections::{BTreeSet, VecDeque};
use std::fmt;
use std::io;
use std::sync::Arc;

use rtrb::RingBuffer;

use crate::command::{Command, Event, PlayParams, Track, VoiceEnd, VoiceId};
use crate::mixer::Mixer;
use crate::music::MusicSource;
use crate::resample::Interpolation;
use crate::sound::Sound;
use crate::stats::Stats;
use crate::volume::{Bus, Volume};

/// Mixer settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// Output rate in Hz (the device's rate).
    pub output_rate: u32,
    /// Sounds that can play at once, music not counted. See [`PlayParams::priority`] for what
    /// happens when they are all busy.
    pub max_voices: usize,
    pub interpolation: Interpolation,
    /// Commands that can wait for the mixer. More are kept on the game thread and sent later,
    /// in order, so none are lost.
    pub command_capacity: usize,
    /// Music decoded ahead of the mixer, in milliseconds of the track. [`Audio::update`] tops
    /// it up; the game thread can stall this long before the music drops out.
    pub music_buffer_ms: u32,
}

impl Config {
    pub fn new(output_rate: u32) -> Self {
        Self {
            output_rate,
            max_voices: 16,
            interpolation: Interpolation::Linear,
            command_capacity: 256,
            music_buffer_ms: 2000,
        }
    }
}

/// Makes a connected handle and mixer.
pub fn channel(config: &Config) -> (Audio, Mixer) {
    let (commands, command_rx) = RingBuffer::new(config.command_capacity.max(1));
    // Every event answers a command or a voice, so this never fills while the game thread
    // drains it (which every send does).
    let (event_tx, events) = RingBuffer::new(config.command_capacity + config.max_voices + 8);
    let stats = Arc::new(Stats::default());
    let mixer = Mixer::new(
        config.output_rate,
        config.max_voices,
        config.interpolation,
        command_rx,
        event_tx,
        Arc::clone(&stats),
    );
    let audio = Audio {
        config: *config,
        commands,
        backlog: VecDeque::new(),
        events,
        next_id: 0,
        playing: BTreeSet::new(),
        ended: Vec::new(),
        music: None,
        music_tracks: 0,
        music_error: None,
        stats,
    };
    (audio, mixer)
}

/// Controls playback from the game thread. Every call returns at once; the mixer acts on it at
/// the start of its next render.
pub struct Audio {
    config: Config,
    commands: rtrb::Producer<Command>,
    backlog: VecDeque<Command>,
    events: rtrb::Consumer<Event>,
    next_id: u64,
    playing: BTreeSet<VoiceId>,
    ended: Vec<VoiceEnd>,
    music: Option<Feeder>,
    /// Tracks sent to the mixer and not yet returned.
    music_tracks: usize,
    music_error: Option<io::Error>,
    stats: Arc<Stats>,
}

impl fmt::Debug for Audio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("config", &self.config)
            .field("playing", &self.playing.len())
            .field("backlog", &self.backlog.len())
            .field("music_tracks", &self.music_tracks)
            .finish_non_exhaustive()
    }
}

impl Audio {
    /// Starts `sound`. The id names it in later calls and in [`Self::update`]'s results.
    pub fn play(&mut self, sound: &Sound, params: PlayParams) -> VoiceId {
        let id = VoiceId(self.next_id);
        self.next_id += 1;
        self.playing.insert(id);
        self.send(Command::Play { id, sound: sound.clone(), params });
        id
    }

    /// Stops a voice, fading out over `fade_ms` (0 stops at once). Unknown or ended ids are
    /// ignored.
    pub fn stop(&mut self, id: VoiceId, fade_ms: u32) {
        self.send(Command::Stop { id, fade_ms });
    }

    pub fn set_volume(&mut self, id: VoiceId, volume: Volume, fade_ms: u32) {
        self.send(Command::SetVolume { id, volume, fade_ms });
    }

    /// Stops every voice, or every voice on `bus`. The music stream isn't a voice: see
    /// [`Self::stop_music`].
    pub fn stop_all(&mut self, bus: Option<Bus>, fade_ms: u32) {
        self.send(Command::StopAll { bus, fade_ms });
    }

    pub fn set_bus_volume(&mut self, bus: Bus, volume: Volume, fade_ms: u32) {
        self.send(Command::SetBusVolume { bus, volume, fade_ms });
    }

    pub fn set_master_volume(&mut self, volume: Volume, fade_ms: u32) {
        self.send(Command::SetMasterVolume { volume, fade_ms });
    }

    /// Streams `source` on the music bus, crossfading from the current track over `fade_ms`
    /// (0 cuts). The buffer is filled before this returns; [`Self::update`] keeps it full.
    pub fn play_music(&mut self, source: Box<dyn MusicSource>, fade_ms: u32) -> io::Result<()> {
        let rate = source.rate().max(1);
        let capacity = u64::from(rate) * u64::from(self.config.music_buffer_ms.max(1)) / 1000;
        let (producer, samples) =
            RingBuffer::new(usize::try_from(capacity).unwrap_or(usize::MAX).max(1));
        let mut feeder = Feeder { source, samples: producer, scratch: vec![0; 4096] };
        let open = feeder.pump()?;
        self.music = open.then_some(feeder);
        self.music_tracks += 1;
        self.send(Command::PlayMusic { track: Track { samples, rate }, fade_ms });
        Ok(())
    }

    /// Stops the music, fading out over `fade_ms`.
    pub fn stop_music(&mut self, fade_ms: u32) {
        self.music = None;
        self.send(Command::StopMusic { fade_ms });
    }

    /// Call once per frame: sends any commands still waiting, tops up the music buffer, and
    /// returns the voices that ended since the last call.
    pub fn update(&mut self) -> Vec<VoiceEnd> {
        self.service();
        std::mem::take(&mut self.ended)
    }

    /// Whether a voice may still be sounding (it hasn't been reported as ended).
    pub fn is_playing(&self, id: VoiceId) -> bool {
        self.playing.contains(&id)
    }

    /// Voices started and not yet reported as ended.
    pub fn playing(&self) -> usize {
        self.playing.len()
    }

    /// Whether a music track is still in the mixer (including one fading out).
    pub fn music_playing(&self) -> bool {
        self.music_tracks > 0
    }

    /// The error that stopped the music stream, if reading it failed.
    pub fn take_music_error(&mut self) -> Option<io::Error> {
        self.music_error.take()
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    #[cfg_attr(not(feature = "cpal"), expect(dead_code, reason = "used by the cpal output"))]
    pub(crate) fn stats_arc(&self) -> Arc<Stats> {
        Arc::clone(&self.stats)
    }

    /// [`Self::update`] without taking the ended list.
    pub(crate) fn service(&mut self) {
        self.flush();
        if let Some(feeder) = &mut self.music {
            match feeder.pump() {
                Ok(true) => {}
                // End of a track that doesn't loop: dropping the producer tells the mixer.
                Ok(false) => self.music = None,
                Err(error) => {
                    self.music = None;
                    self.music_error = Some(error);
                }
            }
        }
        self.drain_events();
    }

    fn send(&mut self, command: Command) {
        self.drain_events();
        self.flush();
        if !self.backlog.is_empty() {
            self.backlog.push_back(command);
        } else if let Err(rtrb::PushError::Full(command)) = self.commands.push(command) {
            self.backlog.push_back(command);
        }
    }

    fn flush(&mut self) {
        while let Some(command) = self.backlog.pop_front() {
            if let Err(rtrb::PushError::Full(command)) = self.commands.push(command) {
                self.backlog.push_front(command);
                return;
            }
        }
    }

    /// Receives events, dropping the sounds and tracks they return (here, not on the audio
    /// thread).
    fn drain_events(&mut self) {
        while let Ok(event) = self.events.pop() {
            match event {
                Event::Ended { end, sound } => {
                    self.playing.remove(&end.id);
                    self.ended.push(end);
                    drop(sound);
                }
                Event::MusicEnded(track) => {
                    self.music_tracks = self.music_tracks.saturating_sub(1);
                    drop(track);
                }
            }
        }
    }
}

/// Moves samples from a music source into the mixer's stream.
struct Feeder {
    source: Box<dyn MusicSource>,
    samples: rtrb::Producer<i16>,
    scratch: Vec<i16>,
}

impl Feeder {
    /// Fills the stream. `Ok(false)` once the source has ended.
    fn pump(&mut self) -> io::Result<bool> {
        loop {
            let free = self.samples.slots().min(self.scratch.len());
            let Some(buf) = self.scratch.get_mut(..free).filter(|b| !b.is_empty()) else {
                return Ok(true);
            };
            let n = self.source.read(buf)?;
            if n == 0 {
                return Ok(false);
            }
            for &sample in buf.iter().take(n) {
                if self.samples.push(sample).is_err() {
                    break;
                }
            }
        }
    }
}

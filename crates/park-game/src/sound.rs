//! Interface sounds and music through `park-audio` (`interface.md`, Sounds; `objects.md`,
//! Sounds).
//!
//! Every request is logged by sound number whether or not an output device exists, so tests
//! and headless runs can check which sound an action chose. Requests made while the sound
//! system is shut down (the main menu) or while "Sound Off" is set are dropped, as in the
//! original, and not logged.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::Arc;

use park_assets::GameData;
use park_audio::{Audio, Bus, DwdStream, Looping, PlayParams, Priority, Sound, VoiceId, Volume};

/// Sound numbers (`SOUNDZ.SPD` type 5, group ID + entry index).
pub mod id {
    /// Loop while the compass or the park map viewport is dragged.
    pub const SCROLL_LOOP: u32 = 20001;
    pub const TOOL: u32 = 20010;
    pub const MAP_LAYER: u32 = 20011;
    pub const CARD_PAGE: u32 = 20013;
    pub const CARD_SELECT: u32 = 20014;
    pub const EYE: u32 = 20015;
    pub const PDA: u32 = 20022;
    pub const PLANT_PLACED: u32 = 20023;
    pub const ANIMAL_PLACED: u32 = 20024;
    pub const STRUCTURE_PLACED: u32 = 20025;
    pub const NET_CATCH: u32 = 20026;
    pub const BULLDOZE: u32 = 20027;
    pub const PDA_TAB: u32 = 20029;
    pub const NEXT: u32 = 20043;
    pub const BACK: u32 = 20044;
    /// An empty slot in the retail data (the MERRYMERRY cheat plays it).
    pub const EMPTY: u32 = 20061;
    pub const REFUSED: u32 = 20065;
    pub const MENU_CHOICE: u32 = 20068;
    pub const MENU_EXIT: u32 = 20069;
    pub const NAME_KEY: u32 = 20072;
    pub const REGION: u32 = 20073;
    pub const NEW_MAP: u32 = 20074;
    pub const NEW_MAIL: u32 = 20084;
    /// The disasters' start sounds (`hazards.md`).
    pub const FIRE: u32 = 4000;
    pub const GARBAGE_DUMP: u32 = 4001;
    pub const ALIENS: u32 = 4002;
    /// Microphone on Kudzu (kind 4), the CATSNDOGS cheat, and the Kudzu disaster.
    pub const KUDZU: u32 = 4003;
    /// Loops on top of the music while any fire burns (`hazards.md` §2).
    pub const FIRE_LOOP: u32 = 2005;
}

/// What Rizzo's voice channel plays (3G): a voice clip (`RIZZO.SPD` type 10) or a visitor's
/// remark (`RIZZO.SPD` type 5, numbered like the sounds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceClip {
    Rizzo(u32),
    Remark(u32),
}

/// Lifecycle handle for the live audio output stream (pausing/resuming on Android suspend).
pub trait OutputDevice: fmt::Debug {
    fn pause(&self);
    fn resume(&self);
}

#[cfg(feature = "sound")]
impl OutputDevice for park_audio::CpalOutput {
    fn pause(&self) {
        if let Err(e) = Self::pause(self) {
            log::warn!("pausing audio output: {e}");
        }
    }

    fn resume(&self) {
        if let Err(e) = Self::resume(self) {
            log::warn!("resuming audio output: {e}");
        }
    }
}

/// The output side: an audio handle plus whatever keeps the device open.
pub struct Output {
    pub audio: Audio,
    /// Dropping this stops the device (the cpal stream); paused while the app is suspended.
    pub device: Option<Box<dyn OutputDevice>>,
}

impl fmt::Debug for Output {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Output").field("audio", &self.audio).finish_non_exhaustive()
    }
}

/// Interface sound state and playback.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent switches, as in the original's menu"
)]
pub struct Sounds {
    data: Arc<GameData>,
    cache: BTreeMap<u32, Option<Sound>>,
    output: Option<Output>,
    music_path: Option<PathBuf>,
    /// False while the sound system is shut down (main menu).
    system_on: bool,
    /// Options > Sound Off clears it.
    effects_on: bool,
    /// Options > Background Sounds Off clears it.
    music_on: bool,
    /// Sound-effects bus volume percentage (0..=100).
    effects_volume: u8,
    /// Background-music bus volume percentage (0..=100).
    music_volume: u8,
    /// The music should be playing (the park view is open).
    music_wanted: bool,
    music_playing: bool,
    /// How many times the music was started from the beginning (tests, traces).
    music_starts: u32,
    loop_voice: Option<(u32, VoiceId)>,
    /// A fire burns in the park (`hazards.md` §2): the fire loop is wanted.
    fire_wanted: bool,
    /// The fire loop is playing (or would be, without an output device).
    fire_playing: bool,
    fire_voice: Option<VoiceId>,
    /// True while the output stream is paused (Android activity suspended).
    output_paused: bool,
    /// Every sound that was started, in order (sound numbers).
    log: Vec<u32>,
    /// 3G: Rizzo's voice clips (their numbers overlap the sounds'), the one on the voice
    /// channel, and every voice clip started, in order.
    voices: BTreeMap<VoiceClip, Option<Sound>>,
    voice: Option<VoiceId>,
    voice_log: Vec<VoiceClip>,
}

impl Sounds {
    pub fn new(data: Arc<GameData>, output: Option<Output>) -> Self {
        let music_path = data.dir().and_then(|d| d.resolve("BACKGND.DWD"));
        Self {
            data,
            cache: BTreeMap::new(),
            output,
            music_path,
            system_on: true,
            effects_on: true,
            music_on: true,
            effects_volume: 100,
            music_volume: 100,
            music_wanted: false,
            music_playing: false,
            music_starts: 0,
            loop_voice: None,
            fire_wanted: false,
            fire_playing: false,
            fire_voice: None,
            output_paused: false,
            log: Vec::new(),
            voices: BTreeMap::new(),
            voice: None,
            voice_log: Vec::new(),
        }
    }

    /// Opens the default output device (feature `sound`); `None` if there is none.
    pub fn open_output() -> Option<Output> {
        #[cfg(feature = "sound")]
        {
            match park_audio::CpalOutput::open_default(park_audio::Config::new(48_000)) {
                Ok((audio, out)) => {
                    return Some(Output { audio, device: Some(Box::new(out)) });
                }
                Err(e) => log::warn!("no sound: {e}"),
            }
        }
        None
    }

    /// Sounds started so far, oldest first.
    pub fn log(&self) -> &[u32] {
        &self.log
    }

    pub fn effects_on(&self) -> bool {
        self.effects_on
    }

    pub fn music_on(&self) -> bool {
        self.music_on
    }

    pub fn effects_volume(&self) -> u8 {
        self.effects_volume
    }

    pub fn music_volume(&self) -> u8 {
        self.music_volume
    }

    /// Sets the sound-effects bus volume as a percentage in `0..=100` (clamped).
    pub fn set_effects_volume(&mut self, percent: u8) {
        let pct = percent.min(100);
        self.effects_volume = pct;
        if let Some(out) = &mut self.output {
            out.audio.set_bus_volume(Bus::Effects, Volume::from_percent(pct), 0);
        }
    }

    /// Sets the background-music bus volume as a percentage in `0..=100` (clamped).
    pub fn set_music_volume(&mut self, percent: u8) {
        let pct = percent.min(100);
        self.music_volume = pct;
        if let Some(out) = &mut self.output {
            out.audio.set_bus_volume(Bus::Music, Volume::from_percent(pct), 0);
        }
    }

    /// Whether the music is playing now (or would be, without an output device).
    pub fn music_playing(&self) -> bool {
        self.music_playing
    }

    /// How many times the music has been started from the beginning.
    pub fn music_starts(&self) -> u32 {
        self.music_starts
    }

    fn sound(&mut self, number: u32) -> Option<Sound> {
        let data = &self.data;
        self.cache
            .entry(number)
            .or_insert_with(|| data.sound(number).and_then(|b| Sound::parse_dwd(b).ok()))
            .clone()
    }

    fn audible(&self) -> bool {
        self.system_on && self.effects_on
    }

    /// Plays sound `number` once.
    pub fn play(&mut self, number: u32) {
        if !self.audible() {
            return;
        }
        self.log.push(number);
        let Some(sound) = self.sound(number) else { return };
        if let Some(out) = &mut self.output {
            out.audio.play(&sound, PlayParams::default());
        }
    }

    /// 3G: a voice clip's length in milliseconds (0 if it is missing).
    pub fn voice_ms(&mut self, clip: VoiceClip) -> u64 {
        self.voice_sound(clip).map_or(0, |s| {
            let frames = u64::try_from(s.frames()).unwrap_or(0);
            frames * 1000 / u64::from(s.rate().max(1))
        })
    }

    fn voice_sound(&mut self, clip: VoiceClip) -> Option<Sound> {
        let data = &self.data;
        self.voices
            .entry(clip)
            .or_insert_with(|| {
                let bytes = match clip {
                    VoiceClip::Rizzo(n) => data.rizzo_voice(n),
                    VoiceClip::Remark(n) => data.sound(n),
                };
                bytes.and_then(|b| Sound::parse_dwd(b).ok())
            })
            .clone()
    }

    /// 3G: starts `clip` on the voice channel, stopping the clip playing there. Returns its
    /// length in milliseconds; 0, and nothing logged, while sounds are off.
    pub fn play_voice(&mut self, clip: VoiceClip) -> u64 {
        self.stop_voice();
        if !self.audible() {
            return 0;
        }
        self.voice_log.push(clip);
        let Some(sound) = self.voice_sound(clip) else { return 0 };
        if let Some(out) = &mut self.output {
            self.voice = Some(out.audio.play(&sound, PlayParams::default()));
        }
        let frames = u64::try_from(sound.frames()).unwrap_or(0);
        frames * 1000 / u64::from(sound.rate().max(1))
    }

    /// 3G: stops the voice channel's clip.
    pub fn stop_voice(&mut self) {
        if let (Some(voice), Some(out)) = (self.voice.take(), &mut self.output) {
            out.audio.stop(voice, 0);
        }
    }

    /// 3G: voice clips started so far, oldest first.
    pub fn voice_log(&self) -> &[VoiceClip] {
        &self.voice_log
    }

    /// Starts a held loop (the scroll sound), replacing any other.
    pub fn start_loop(&mut self, number: u32) {
        self.stop_loop();
        if !self.audible() {
            return;
        }
        self.log.push(number);
        let Some(sound) = self.sound(number) else { return };
        if let Some(out) = &mut self.output {
            let params = PlayParams::default().looping(Looping::Forever).priority(Priority::HIGH);
            let voice = out.audio.play(&sound, params);
            self.loop_voice = Some((number, voice));
        }
    }

    pub fn stop_loop(&mut self) {
        if let (Some((_, voice)), Some(out)) = (self.loop_voice.take(), &mut self.output) {
            out.audio.stop(voice, 0);
        }
    }

    /// Shuts the sound system down (main menu) or starts it again.
    pub fn set_system(&mut self, on: bool) {
        self.system_on = on;
        if !on {
            self.stop_loop();
            if let Some(out) = &mut self.output {
                out.audio.stop_all(None, 0);
            }
        }
        self.sync_music();
    }

    pub fn set_effects(&mut self, on: bool) {
        self.effects_on = on;
        if !on {
            self.stop_loop();
            self.fire_voice = None;
            self.fire_playing = false;
            if let Some(out) = &mut self.output {
                out.audio.stop_all(Some(Bus::Effects), 0);
            }
        }
        self.sync_fire();
    }

    pub fn set_music(&mut self, on: bool) {
        self.music_on = on;
        self.sync_music();
    }

    /// Whether any fire burns (`hazards.md` §2, Fire ambience): while one does, and the
    /// background sounds are on, sound 2005 loops on top of the music; it stops with the last
    /// fire. The park view calls this every frame.
    pub fn set_fire(&mut self, burning: bool) {
        self.fire_wanted = burning;
        self.sync_fire();
    }

    /// Whether the fire loop is playing now (or would be, without an output device).
    pub fn fire_playing(&self) -> bool {
        self.fire_playing
    }

    fn sync_fire(&mut self) {
        let should = self.fire_wanted && self.audible() && self.music_on && self.music_wanted;
        if should == self.fire_playing {
            return;
        }
        self.fire_playing = should;
        if !should {
            if let (Some(voice), Some(out)) = (self.fire_voice.take(), &mut self.output) {
                out.audio.stop(voice, 0);
            }
            return;
        }
        self.log.push(id::FIRE_LOOP);
        let Some(sound) = self.sound(id::FIRE_LOOP) else { return };
        if let Some(out) = &mut self.output {
            let params = PlayParams::default().looping(Looping::Forever);
            self.fire_voice = Some(out.audio.play(&sound, params));
        }
    }

    /// Whether the current screen wants the background music: only the park view does
    /// (`interface.md` question 26). Wanting it again after not wanting it starts it from the
    /// beginning.
    pub fn want_music(&mut self, wanted: bool) {
        self.music_wanted = wanted;
        self.sync_music();
    }

    fn sync_music(&mut self) {
        self.sync_fire();
        let should = self.system_on && self.music_on && self.music_wanted;
        if should == self.music_playing {
            return;
        }
        self.music_playing = should;
        if should {
            self.music_starts += 1;
        }
        let Some(out) = &mut self.output else { return };
        if !should {
            out.audio.stop_music(300);
            return;
        }
        let Some(path) = &self.music_path else { return };
        let stream = File::open(path).and_then(|f| DwdStream::new(BufReader::new(f)));
        match stream {
            Ok(s) => {
                if let Err(e) = out.audio.play_music(Box::new(s.looping(true)), 300) {
                    log::warn!("music: {e}");
                }
            }
            Err(e) => log::warn!("music {}: {e}", path.display()),
        }
    }

    /// Pauses the live audio output stream (e.g. when Android suspends the activity).
    pub fn pause_output(&mut self) {
        if self.output_paused {
            return;
        }
        self.output_paused = true;
        if let Some(dev) = self.output.as_ref().and_then(|o| o.device.as_deref()) {
            dev.pause();
        }
    }

    /// Resumes the live audio output stream after [`Self::pause_output`].
    pub fn resume_output(&mut self) {
        if !self.output_paused {
            return;
        }
        self.output_paused = false;
        if let Some(dev) = self.output.as_ref().and_then(|o| o.device.as_deref()) {
            dev.resume();
        }
    }

    /// Whether the audio output stream is currently paused.
    pub fn output_paused(&self) -> bool {
        self.output_paused
    }

    /// Once per frame: lets the audio side top up the music and return finished sounds.
    pub fn update(&mut self) {
        if let Some(out) = &mut self.output {
            out.audio.update();
        }
    }
}

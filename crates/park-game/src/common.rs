//! State shared by every screen: game data, fonts, sounds, the sim, the renderer, the setup
//! choices and the shell clock.

use std::path::PathBuf;
use std::sync::Arc;

use park_assets::GameData;
use park_formats::ini::Ini;
use park_platform::{Framebuffer, Insets, Size};
use park_render::ParkRenderer;
use park_sim::{Climate, Command, Difficulty, Event, Sim, Tables};

use crate::config::{DEFAULT_SCALE, UserConfig};
use crate::sound::{Output, Sounds};
use crate::text::Fonts;
use crate::ui;

/// The setup choices carried through the launch screens (`interface.md`, Main menu: the
/// new-game defaults).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    pub name: String,
    pub difficulty: Difficulty,
    pub climate: Climate,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            name: "Ranger ".to_owned(),
            difficulty: Difficulty::Easy,
            climate: Climate::SemiArid,
        }
    }
}

/// Start-up options (from the command line and config file).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "independent startup option flags")]
pub struct Options {
    /// Seed for the sim's generator; `None` takes one from the clock, as the original does.
    pub seed: Option<u32>,
    /// Where Park > Save writes and Play a Saved Park reads.
    pub save_dir: Option<PathBuf>,
    /// A saved park to open straight away (the original's command-line file argument).
    pub load: Option<PathBuf>,
    /// Fixed park view size in pixels; `None` scales to the window when `resizable_park_view`.
    pub view_size: Option<Size>,
    /// Keep every sim event with its shell time in [`Common::event_log`] (headless traces).
    pub log_events: bool,
    /// Preferred integer scale for the window and resizable park view.
    pub scale: u32,
    /// Allow the park view to grow beyond 640 × 480 with the window (roadmap D6).
    pub resizable_park_view: bool,
    /// Start with Sound Off enabled.
    pub sound_off: bool,
    /// Start with Background Sounds Off enabled.
    pub music_off: bool,
    /// Start with Rizzo Off enabled.
    pub rizzo_off: bool,
    /// Where updated settings are saved when menu toggles change (`None` disables persistence).
    pub config_path: Option<PathBuf>,
    /// Base user configuration persisted on menu toggle changes.
    pub config: UserConfig,
    /// Enable touch-friendly overlays and finger gestures (default `true` on Android, or via
    /// `--touch` on desktop; also enabled automatically on the first touch event).
    pub touch_mode: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seed: None,
            save_dir: None,
            load: None,
            view_size: None,
            log_events: false,
            scale: DEFAULT_SCALE,
            resizable_park_view: true,
            sound_off: false,
            music_off: false,
            rizzo_off: false,
            config_path: None,
            config: UserConfig::default(),
            touch_mode: cfg!(target_os = "android"),
        }
    }
}

#[derive(Debug)]
#[expect(clippy::struct_excessive_bools, reason = "independent shell lifecycle and UI flags")]
pub struct Common {
    pub data: Arc<GameData>,
    pub ini: Option<Ini>,
    pub fonts: Fonts,
    pub sounds: Sounds,
    pub sim: Sim,
    pub renderer: ParkRenderer,
    pub setup: Setup,
    pub options: Options,
    /// Shell time in milliseconds, advanced by each update.
    pub now: u64,
    /// The last pointer position in framebuffer pixels.
    pub pointer: (i32, i32),
    /// The framebuffer size the screens lay themselves out for.
    pub size: Size,
    /// The game's palette (master palette with system colours).
    pub palette: [[u8; 3]; 256],
    pub quit: bool,
    /// Pending window-minimize request from Park > Minimize, consumed by [`crate::shell::Shell`].
    pub minimize: bool,
    /// Whether the native-DPI Settings overlay (`Options > Settings...`) is open.
    pub settings_open: bool,
    /// Touch-friendly UI & gesture mode (Android, `--touch`, or after receiving a touch event).
    pub touch_mode: bool,
    /// Display density scale factor from `park-platform` (`Window::scale_factor`).
    pub scale_factor: f32,
    /// Physical-pixel display safe-area insets from `park-platform`.
    pub safe_insets: Insets,
    /// Pending soft-keyboard show/hide request forwarded to `Context::set_soft_keyboard`.
    pub want_soft_keyboard: Option<bool>,
    /// Pending live scaling-mode change (`Some(true)` = Fit, `Some(false)` = Integer) for the
    /// platform layer (`Context::set_scaling_mode`).
    pub want_scaling_fit: Option<bool>,
    /// Pending live fullscreen toggle for the platform layer (`Context::set_fullscreen`).
    pub want_fullscreen: Option<bool>,
    /// Every command sent to the sim, in order (traces, tests, replays).
    pub commands: Vec<Command>,
    /// Every sim event with the shell time it happened at, when [`Options::log_events`] is
    /// set (headless traces).
    pub event_log: Option<Vec<(u64, Event)>>,
    /// Set when a tool, card or PDA tab was chosen: the tooltip hides until the pointer
    /// reaches another control.
    pub dismiss_tip: bool,
    /// Set on touch card selection so the shell briefly displays the card's name/price caption.
    pub show_timed_tip: bool,
    /// The window is the active application (it has the focus and isn't suspended). The
    /// park view's frames stop while it isn't (`clock-and-money.md`, Background and modal
    /// dialogs).
    pub active: bool,
    /// What the PDA keeps for the session (the page shown last, its generator, …).
    pub pda: crate::pda::Session,
    /// The mailbox size the new-mail flag saw at its last check: kept for the program run,
    /// not reset between parks (`events.md` §5).
    pub mail_seen: usize,
}

impl Common {
    /// Sends a command to the sim, keeping it in [`Self::commands`].
    pub fn apply(&mut self, command: Command) -> Vec<Event> {
        self.commands.push(command.clone());
        let events = self.sim.apply(command);
        self.log(&events);
        events
    }

    /// Advances the sim one tick.
    pub fn tick(&mut self) -> Vec<Event> {
        let events = self.sim.tick();
        self.log(&events);
        events
    }

    fn log(&mut self, events: &[Event]) {
        if let Some(log) = &mut self.event_log {
            log.extend(events.iter().map(|e| (self.now, e.clone())));
        }
    }

    pub fn new(data: Arc<GameData>, output: Option<Output>, options: Options) -> Self {
        let ini =
            data.dir().and_then(|d| d.resolve("SIMPARK.INI")).and_then(|p| Ini::open(&p).ok());
        let seed = options.seed.unwrap_or_else(clock_seed);
        let log_events = options.log_events;
        let mut sim = Sim::new(Tables::from_game_data(&data), seed);
        if options.rizzo_off {
            sim.apply(Command::SetRizzo(false));
        }
        let mut sounds = Sounds::new(Arc::clone(&data), output);
        if options.sound_off {
            sounds.set_effects(false);
        }
        if options.music_off {
            sounds.set_music(false);
        }
        sounds.set_effects_volume(options.config.effects_volume);
        sounds.set_music_volume(options.config.music_volume);
        let palette = *data.palette().colors();
        let touch_mode = options.touch_mode;
        Self {
            fonts: Fonts::new(),
            sounds,
            renderer: ParkRenderer::new(Arc::clone(&data)),
            sim,
            ini,
            setup: Setup::default(),
            options,
            now: 0,
            pointer: (-1, -1),
            size: Size::DEFAULT,
            palette,
            quit: false,
            minimize: false,
            settings_open: false,
            touch_mode,
            scale_factor: 1.0,
            safe_insets: Insets::default(),
            want_soft_keyboard: None,
            want_scaling_fit: None,
            want_fullscreen: None,
            commands: Vec::new(),
            event_log: log_events.then(Vec::new),
            dismiss_tip: false,
            show_timed_tip: false,
            active: true,
            pda: crate::pda::Session::new(seed.rotate_left(16)),
            mail_seen: 0,
            data,
        }
    }

    /// Draws interface sprite `id` at (`x`, `y`).
    pub fn sprite(&self, fb: &mut Framebuffer, id: u32, x: i32, y: i32) {
        ui::sprite(fb, &self.data, id, x, y);
    }

    /// Where the video files are: `[smacker] path` from the INI, else `DATA`.
    pub fn video_path(&self, file: &str) -> Option<PathBuf> {
        let dir = self.data.dir()?;
        let base = self.ini.as_ref().and_then(Ini::video_dir).unwrap_or("DATA");
        dir.resolve(&format!("{base}\\{file}")).or_else(|| dir.resolve(&format!("DATA\\{file}")))
    }

    /// The framebuffer rectangle.
    pub fn screen(&self) -> ui::Rect {
        ui::Rect::new(
            0,
            0,
            i32::try_from(self.size.width).unwrap_or(640),
            i32::try_from(self.size.height).unwrap_or(480),
        )
    }

    /// The directory saves go to: `--save-dir`, else the current directory.
    pub fn save_dir(&self) -> PathBuf {
        self.options.save_dir.clone().unwrap_or_else(|| PathBuf::from("."))
    }

    /// Persists [`Options::config`] when config persistence is enabled.
    pub fn save_config(&self) {
        if let Some(path) = &self.options.config_path
            && let Err(e) = self.options.config.save(path)
        {
            log::warn!("saving config {}: {e}", path.display());
        }
    }
}

/// A seed from the wall clock (the original seeds from the system's uptime counter).
fn clock_seed() -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    // Only the low bits matter for a seed.
    #[expect(clippy::cast_possible_truncation, reason = "keeping the low 32 bits is the point")]
    let seed = nanos as u32;
    seed
}

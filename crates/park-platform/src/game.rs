//! The interface between the game and the platform, and the platform's configuration.

use crate::framebuffer::{Framebuffer, Palette, Size};
use crate::input::Event;
use crate::pacing::Pacing;
use crate::scaling::ScalingMode;

/// A custom RGBA8 pointer cursor image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorImage {
    pub width: u16,
    pub height: u16,
    pub hotspot_x: u16,
    pub hotspot_y: u16,
    /// Row-major RGBA8 pixels, top row first (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

/// Pointer cursor requested by the game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Cursor {
    /// The platform's default arrow pointer.
    #[default]
    Default,
    /// A custom cursor image, cached by `id` in the window runner so setting the same ID
    /// across frames does not recreate the platform cursor handle.
    Custom { id: u16, image: CursorImage },
}

/// What a game implements. The platform calls [`Game::event`] as input and lifecycle events
/// arrive (between frames), and for each displayed frame [`Game::update`] zero or more times
/// (see [`Pacing`]), then [`Game::draw`] once.
pub trait Game {
    /// Advances one logical tick.
    fn update(&mut self, ctx: &mut Context);

    /// Reacts to input or a lifecycle change.
    fn event(&mut self, event: &Event, ctx: &mut Context) {
        let _ = (event, ctx);
    }

    /// Draws the next frame. Both buffers keep their contents between frames, so the game
    /// only needs to redraw what changed; the palette is uploaded every frame, so changing
    /// entries is how colour cycling and fades work. `framebuffer` may be resized here.
    fn draw(&mut self, framebuffer: &mut Framebuffer, palette: &mut Palette);

    /// Optional native-DPI `egui` overlay drawn above the 8-bit framebuffer.
    #[cfg(feature = "egui")]
    fn overlay(&mut self, ui: &egui::Context, ctx: &mut Context) {
        let _ = (ui, ctx);
    }
}

/// Display safe-area insets in physical pixels (camera cutouts, status/nav bars on mobile).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Insets {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

/// The game's handle on the platform during a callback.
#[expect(clippy::struct_excessive_bools, reason = "independent window control flags")]
#[derive(Debug, Clone)]
pub struct Context {
    pacing: Pacing,
    quit: bool,
    minimize: bool,
    cursor: Cursor,
    scaling_mode: ScalingMode,
    scaling_mode_changed: bool,
    fullscreen: bool,
    fullscreen_changed: bool,
    window_size: Option<Size>,
    scale_factor: f32,
    safe_insets: Insets,
    soft_keyboard: Option<bool>,
}

impl Context {
    pub fn new(pacing: Pacing) -> Self {
        Self {
            pacing,
            quit: false,
            minimize: false,
            cursor: Cursor::Default,
            scaling_mode: ScalingMode::default(),
            scaling_mode_changed: false,
            fullscreen: false,
            fullscreen_changed: false,
            window_size: None,
            scale_factor: 1.0,
            safe_insets: Insets::default(),
            soft_keyboard: None,
        }
    }

    /// Creates a [`Context`] initialised from `config` (pacing, scaling mode, fullscreen).
    pub fn from_config(config: &Config) -> Self {
        Self {
            pacing: config.pacing,
            scaling_mode: config.scaling,
            fullscreen: config.fullscreen,
            ..Self::new(config.pacing)
        }
    }

    /// Asks the platform to exit after this frame.
    pub fn quit(&mut self) {
        self.quit = true;
    }

    pub fn quit_requested(&self) -> bool {
        self.quit
    }

    /// Asks the platform to minimize the window.
    pub fn minimize(&mut self) {
        self.minimize = true;
    }

    /// Whether [`Self::minimize`] has been requested and not yet consumed.
    pub fn minimize_requested(&self) -> bool {
        self.minimize
    }

    /// Consumes and returns any pending minimize request.
    pub fn take_minimize(&mut self) -> bool {
        std::mem::take(&mut self.minimize)
    }

    /// Sets the pointer cursor to display over the window.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.cursor = cursor;
    }

    /// The pointer cursor currently requested by the game.
    pub fn cursor(&self) -> &Cursor {
        &self.cursor
    }

    /// The active presentation scaling mode.
    pub fn scaling_mode(&self) -> ScalingMode {
        self.scaling_mode
    }

    /// Switches presentation scaling mode at run time.
    pub fn set_scaling_mode(&mut self, mode: ScalingMode) {
        if self.scaling_mode != mode {
            self.scaling_mode = mode;
            self.scaling_mode_changed = true;
        }
    }

    pub(crate) fn take_scaling_mode_changed(&mut self) -> bool {
        std::mem::take(&mut self.scaling_mode_changed)
    }

    /// Whether borderless fullscreen is currently requested.
    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Toggles borderless fullscreen at run time.
    pub fn set_fullscreen(&mut self, on: bool) {
        if self.fullscreen != on {
            self.fullscreen = on;
            self.fullscreen_changed = true;
        }
    }

    #[cfg(test)]
    pub(crate) fn take_fullscreen_changed(&mut self) -> bool {
        std::mem::take(&mut self.fullscreen_changed)
    }

    pub fn pacing(&self) -> Pacing {
        self.pacing
    }

    /// Changes how often [`Game::update`] runs, from the next frame on (game speed).
    pub fn set_pacing(&mut self, pacing: Pacing) {
        self.pacing = pacing;
    }

    /// The presentation target's size in physical pixels: the window's inner size, or the
    /// image size when headless. `None` while there is no surface (suspended).
    pub fn window_size(&self) -> Option<Size> {
        self.window_size
    }

    pub(crate) fn set_window_size(&mut self, size: Option<Size>) {
        self.window_size = size;
    }

    /// Physical pixels per density-independent logical pixel (`Window::scale_factor`).
    pub fn scale_factor(&self) -> f32 {
        self.scale_factor
    }

    pub fn set_scale_factor(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.scale_factor = factor;
        }
    }

    /// Display safe-area insets in physical pixels (zero on desktop).
    pub fn safe_insets(&self) -> Insets {
        self.safe_insets
    }

    pub fn set_safe_insets(&mut self, insets: Insets) {
        self.safe_insets = insets;
    }

    /// Requests the platform to show (`true`) or hide (`false`) the on-screen soft keyboard.
    pub fn set_soft_keyboard(&mut self, visible: bool) {
        self.soft_keyboard = Some(visible);
    }

    /// Consumes and returns any pending soft-keyboard visibility request.
    pub fn take_soft_keyboard(&mut self) -> Option<bool> {
        self.soft_keyboard.take()
    }
}

/// How the platform sets itself up.
#[expect(clippy::struct_excessive_bools, reason = "independent window and presentation options")]
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Window title.
    pub title: String,
    /// Initial framebuffer size (the game may resize it in [`Game::draw`]).
    pub framebuffer: Size,
    /// Initial window size as a multiple of the framebuffer (ignored where the OS decides the
    /// window size, such as Android).
    pub window_scale: u32,
    /// How the framebuffer scales into the window (defaults to [`ScalingMode::Integer`]).
    pub scaling: ScalingMode,
    pub resizable: bool,
    /// Start in borderless fullscreen.
    pub fullscreen: bool,
    /// Exit immediately when the window's close button is pressed (after delivering
    /// [`Event::CloseRequested`]). Set to `false` to let the game veto closing (e.g. to show
    /// a save prompt) and exit via [`Context::quit`] instead.
    pub exit_on_close: bool,
    pub pacing: Pacing,
    /// Bound on catch-up ticks after a stall.
    pub max_ticks_per_frame: u32,
    /// Wait for the display's vertical blank (no tearing, display-rate frames).
    pub vsync: bool,
    /// Colour of the letterbox border.
    pub border: [u8; 3],
}

impl Default for Config {
    fn default() -> Self {
        Self {
            title: "SimPark".to_owned(),
            framebuffer: Size::DEFAULT,
            window_scale: 2,
            scaling: ScalingMode::default(),
            resizable: true,
            fullscreen: false,
            exit_on_close: true,
            pacing: Pacing::default(),
            max_ticks_per_frame: 8,
            vsync: true,
            border: [0, 0, 0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_tracks_cursor_and_minimize() {
        let mut ctx = Context::new(Pacing::default());
        assert_eq!(ctx.cursor(), &Cursor::Default);
        assert!(!ctx.minimize_requested());
        assert!(!ctx.take_minimize());

        let img =
            CursorImage { width: 2, height: 2, hotspot_x: 0, hotspot_y: 1, rgba: vec![255; 16] };
        ctx.set_cursor(Cursor::Custom { id: 30, image: img.clone() });
        assert_eq!(ctx.cursor(), &Cursor::Custom { id: 30, image: img });
        ctx.set_cursor(Cursor::Default);
        assert_eq!(ctx.cursor(), &Cursor::Default);

        ctx.minimize();
        assert!(ctx.minimize_requested());
        assert!(ctx.take_minimize());
        assert!(!ctx.minimize_requested());
        assert!(!ctx.take_minimize());
    }

    #[test]
    fn context_tracks_scaling_mode_and_fullscreen() {
        let mut ctx = Context::new(Pacing::default());
        assert_eq!(ctx.scaling_mode(), ScalingMode::Integer);
        assert!(!ctx.fullscreen());
        assert!(!ctx.take_scaling_mode_changed());
        assert!(!ctx.take_fullscreen_changed());

        // Setting the same value is a no-op for change tracking.
        ctx.set_scaling_mode(ScalingMode::Integer);
        ctx.set_fullscreen(false);
        assert!(!ctx.take_scaling_mode_changed());
        assert!(!ctx.take_fullscreen_changed());

        // Toggling marks changed until consumed.
        ctx.set_scaling_mode(ScalingMode::Fit);
        assert_eq!(ctx.scaling_mode(), ScalingMode::Fit);
        assert!(ctx.take_scaling_mode_changed());
        assert!(!ctx.take_scaling_mode_changed());

        ctx.set_fullscreen(true);
        assert!(ctx.fullscreen());
        assert!(ctx.take_fullscreen_changed());
        assert!(!ctx.take_fullscreen_changed());

        ctx.set_fullscreen(false);
        assert!(!ctx.fullscreen());
        assert!(ctx.take_fullscreen_changed());

        // Initialised from Config without spurious initial change flags.
        let cfg = Config { scaling: ScalingMode::Fit, fullscreen: true, ..Config::default() };
        let mut from_cfg = Context::from_config(&cfg);
        assert_eq!(from_cfg.scaling_mode(), ScalingMode::Fit);
        assert!(from_cfg.fullscreen());
        assert!(!from_cfg.take_scaling_mode_changed());
        assert!(!from_cfg.take_fullscreen_changed());
    }

    #[test]
    fn config_defaults_to_exit_on_close_and_integer_scaling() {
        let cfg = Config::default();
        assert!(cfg.exit_on_close);
        assert_eq!(cfg.scaling, ScalingMode::Integer);
        assert!(!cfg.fullscreen);
    }

    #[test]
    fn context_tracks_scale_factor_insets_and_soft_keyboard() {
        let mut ctx = Context::new(Pacing::default());
        assert!((ctx.scale_factor() - 1.0).abs() < f32::EPSILON);
        assert_eq!(ctx.safe_insets(), Insets::default());
        assert_eq!(ctx.take_soft_keyboard(), None);

        ctx.set_scale_factor(2.75);
        assert!((ctx.scale_factor() - 2.75).abs() < f32::EPSILON);
        ctx.set_scale_factor(-1.0);
        ctx.set_scale_factor(f32::NAN);
        assert!((ctx.scale_factor() - 2.75).abs() < f32::EPSILON, "invalid scale ignored");

        let insets = Insets { left: 48, top: 24, right: 48, bottom: 16 };
        ctx.set_safe_insets(insets);
        assert_eq!(ctx.safe_insets(), insets);

        ctx.set_soft_keyboard(true);
        assert_eq!(ctx.take_soft_keyboard(), Some(true));
        assert_eq!(ctx.take_soft_keyboard(), None);
        ctx.set_soft_keyboard(false);
        assert_eq!(ctx.take_soft_keyboard(), Some(false));
    }
}

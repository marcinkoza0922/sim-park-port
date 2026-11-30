//! The interface between the game and the platform, and the platform's configuration.

use crate::framebuffer::{Framebuffer, Palette, Size};
use crate::input::Event;
use crate::pacing::Pacing;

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
}

/// The game's handle on the platform during a callback.
#[derive(Debug, Clone)]
pub struct Context {
    pacing: Pacing,
    quit: bool,
    window_size: Option<Size>,
}

impl Context {
    pub fn new(pacing: Pacing) -> Self {
        Self { pacing, quit: false, window_size: None }
    }

    /// Asks the platform to exit after this frame.
    pub fn quit(&mut self) {
        self.quit = true;
    }

    pub fn quit_requested(&self) -> bool {
        self.quit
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
}

/// How the platform sets itself up.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Window title.
    pub title: String,
    /// Initial framebuffer size (the game may resize it in [`Game::draw`]).
    pub framebuffer: Size,
    /// Initial window size as a multiple of the framebuffer (ignored where the OS decides the
    /// window size, such as Android).
    pub window_scale: u32,
    pub resizable: bool,
    /// Start in borderless fullscreen.
    pub fullscreen: bool,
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
            resizable: true,
            fullscreen: false,
            pacing: Pacing::default(),
            max_ticks_per_frame: 8,
            vsync: true,
            border: [0, 0, 0],
        }
    }
}

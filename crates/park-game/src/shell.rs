//! The game shell: the screen state machine on `park-platform`'s [`Game`] trait, the shell
//! clock, tooltips and sounds.

use park_platform::{Context, Event, Framebuffer, Game, Pacing, Palette};

use crate::common::Common;
use crate::input::{self, Input};
use crate::launch::startup::Startup;
use crate::screen::{Next, Screen};
use crate::ui::tooltip::Tooltip;

/// One shell update is 25 ms: fine enough for the 125 ms scroll steps and sim tick and for
/// video frames.
pub const UPDATE_MS: u64 = 25;
pub const PACING: Pacing = Pacing::fixed(40.0);

#[derive(Debug)]
pub struct Shell {
    pub common: Common,
    pub screen: Screen,
    pub tooltip: Tooltip,
}

impl Shell {
    /// Starts at the logo, or with a saved park when one was given on the command line (the
    /// original skips the start-up sequence then).
    pub fn new(mut common: Common) -> Self {
        let screen = if common.options.load.is_some() {
            Screen::enter(Next::LoadPark, &mut common)
        } else {
            None
        };
        let screen = screen.unwrap_or_else(|| Screen::Startup(Box::new(Startup::new(&common))));
        Self { common, screen, tooltip: Tooltip::default() }
    }

    pub fn quit_requested(&self) -> bool {
        self.common.quit
    }

    /// Feeds one input to the current screen.
    pub fn input(&mut self, input: Input) {
        let c = &mut self.common;
        match input {
            Input::Move(x, y) | Input::Press(x, y) | Input::Release(x, y) => c.pointer = (x, y),
            Input::Char(_) => {}
        }
        let next = self.screen.input(input, c);
        self.go(next);
        if matches!(input, Input::Move(..) | Input::Press(..)) {
            let (x, y) = self.common.pointer;
            self.tooltip.hover(self.screen.tip(x, y, &self.common));
        }
        if std::mem::take(&mut self.common.dismiss_tip) {
            self.tooltip.dismiss();
        }
    }

    /// One 25 ms step.
    pub fn step(&mut self) {
        self.common.now += UPDATE_MS;
        let next = self.screen.update(&mut self.common);
        self.go(next);
        self.common.sounds.update();
    }

    /// The window became active or inactive (focus, or suspended on Android).
    pub fn set_active(&mut self, active: bool) {
        self.common.active = active;
    }

    fn go(&mut self, next: Option<Next>) {
        let Some(next) = next else { return };
        self.common.sounds.stop_loop();
        if matches!(self.screen, Screen::Park(_)) {
            // Leaving the park view stops the music; the next park view starts it from the
            // beginning (Park > Open restarts it).
            self.common.sounds.want_music(false);
        }
        match Screen::enter(next, &mut self.common) {
            Some(screen) => {
                self.screen = screen;
                self.tooltip.clear();
                let (x, y) = self.common.pointer;
                self.tooltip.hover(self.screen.tip(x, y, &self.common));
                self.tooltip.dismiss();
            }
            None => self.common.quit = true,
        }
    }

    pub fn render(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        self.common.size = fb.size();
        self.screen.draw(fb, palette, &mut self.common);
        self.tooltip.draw(fb, &self.common.fonts);
    }

    /// The window's close button: in the park view this asks first (the platform can't
    /// cancel the close yet, see the design notes).
    pub fn close_requested(&mut self) {
        if let Screen::Park(p) = &mut self.screen {
            p.ask_exit(&self.common);
        }
    }
}

impl Game for Shell {
    fn update(&mut self, ctx: &mut Context) {
        self.step();
        if self.common.quit {
            ctx.quit();
        }
    }

    fn event(&mut self, event: &Event, ctx: &mut Context) {
        match event {
            Event::CloseRequested => self.close_requested(),
            Event::Focus(focused) => self.set_active(*focused),
            Event::Suspended => self.set_active(false),
            Event::Resumed => self.set_active(true),
            _ => {}
        }
        for i in input::convert(event) {
            self.input(i);
        }
        if self.common.quit {
            ctx.quit();
        }
    }

    fn draw(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        self.render(fb, palette);
    }
}

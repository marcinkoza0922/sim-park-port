//! The game shell: the screen state machine on `park-platform`'s [`Game`] trait, the shell
//! clock, tooltips and sounds.

use park_platform::{
    Context, Cursor, CursorImage, Event, Framebuffer, Game, Pacing, Palette, ScalingMode, Size,
};

use crate::common::Common;
use crate::input::{self, Input};
use crate::launch::startup::Startup;
use crate::screen::{Next, Screen};
use crate::ui::tooltip::Tooltip;

/// One shell update is 25 ms: fine enough for the 125 ms scroll steps and sim tick and for
/// video frames.
pub const UPDATE_MS: u64 = 25;
pub const PACING: Pacing = Pacing::fixed(40.0);
/// Upper bound on logical park-view resolution (roadmap D6).
pub const MAX_PARK_VIEW: Size = Size::new(1920, 1200);

/// Chooses the logical park-view size for a window of `window` physical pixels at
/// `preferred_scale` (clamped to `640..=1920` × `480..=1200`). Uses an integer scale `s` such
/// that `w / s >= 640 && h / s >= 480`, preferring `preferred_scale` when it fits.
pub fn park_view_size(window: Size, preferred_scale: u32) -> Size {
    let max_scale = (window.width / 640).min(window.height / 480).max(1);
    let scale = preferred_scale.clamp(1, max_scale);
    Size::new(
        (window.width / scale).clamp(640, MAX_PARK_VIEW.width),
        (window.height / scale).clamp(480, MAX_PARK_VIEW.height),
    )
}

#[derive(Debug)]
pub struct Shell {
    pub common: Common,
    pub screen: Screen,
    pub tooltip: Tooltip,
    /// Last reported window size in physical pixels (`None` before a surface exists).
    window_size: Option<Size>,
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
        let mut shell = Self { common, screen, tooltip: Tooltip::default(), window_size: None };
        shell.sync_size();
        shell
    }

    pub fn quit_requested(&self) -> bool {
        self.common.quit
    }

    /// Updates the known physical window size and resizes the park layout if needed.
    pub fn set_window_size(&mut self, size: Option<Size>) {
        self.window_size = size;
        self.sync_size();
    }

    /// The framebuffer size wanted for the current screen: always 640 × 480 on start-up and
    /// launch screens; grows up to [`MAX_PARK_VIEW`] in [`Screen::Park`] when
    /// `resizable_park_view` or `options.view_size` is enabled (D6).
    pub fn desired_size(&self) -> Size {
        if !matches!(self.screen, Screen::Park(_)) {
            return Size::DEFAULT;
        }
        if let Some(vs) = self.common.options.view_size {
            return Size::new(
                vs.width.clamp(640, MAX_PARK_VIEW.width),
                vs.height.clamp(480, MAX_PARK_VIEW.height),
            );
        }
        if !self.common.options.resizable_park_view {
            return Size::DEFAULT;
        }
        self.window_size.map_or(Size::DEFAULT, |w| park_view_size(w, self.common.options.scale))
    }

    fn sync_size(&mut self) {
        self.common.size = self.desired_size();
        if let Screen::Park(p) = &mut self.screen {
            p.sync_size(&self.common);
        }
    }

    /// Feeds one input to the current screen.
    pub fn input(&mut self, input: Input) {
        let c = &mut self.common;
        match input {
            Input::Move(x, y) | Input::Press(x, y) | Input::Release(x, y) => c.pointer = (x, y),
            Input::Char(_) | Input::ScrollKey(..) | Input::Wheel(_) => {}
        }
        let next = self.screen.input(input, c);
        self.go(next);
        if self.desired_size() != self.common.size {
            self.sync_size();
        }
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
        if self.desired_size() != self.common.size {
            self.sync_size();
        }
        self.common.now += UPDATE_MS;
        let next = self.screen.update(&mut self.common);
        self.go(next);
        self.common.sounds.update();
    }

    /// The window became active or inactive (focus, or suspended on Android).
    pub fn set_active(&mut self, active: bool) {
        self.common.active = active;
        if !active && let Screen::Park(p) = &mut self.screen {
            p.clear_kb_scroll();
        }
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
                self.sync_size();
                self.tooltip.clear();
                let (x, y) = self.common.pointer;
                self.tooltip.hover(self.screen.tip(x, y, &self.common));
                self.tooltip.dismiss();
            }
            None => self.common.quit = true,
        }
    }

    pub fn render(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        let desired = self.desired_size();
        fb.resize(desired);
        self.common.size = fb.size();
        if let Screen::Park(p) = &mut self.screen {
            p.sync_size(&self.common);
        }
        self.screen.draw(fb, palette, &mut self.common);
        self.tooltip.draw(fb, &self.common.fonts);
    }

    /// The window's close button: in the park view this asks before leaving (vetoing the
    /// close until the player confirms); on start-up and launch screens it quits immediately.
    pub fn close_requested(&mut self) {
        if let Screen::Park(p) = &mut self.screen {
            p.ask_exit(&self.common);
        } else {
            self.common.quit = true;
        }
    }

    fn sync_cursor(&self, ctx: &mut Context) {
        let wanted = if self.common.settings_open {
            None
        } else {
            match &self.screen {
                Screen::Park(p) => p.cursor().and_then(|id| u16::try_from(id).ok()),
                _ => None,
            }
        };
        let current = match ctx.cursor() {
            Cursor::Default => None,
            Cursor::Custom { id, .. } => Some(*id),
        };
        if wanted == current {
            return;
        }
        let cursor = wanted
            .and_then(|id| {
                self.common.data.cursor(id).map(|img| Cursor::Custom {
                    id,
                    image: CursorImage {
                        width: img.width,
                        height: img.height,
                        hotspot_x: img.hotspot_x,
                        hotspot_y: img.hotspot_y,
                        rgba: img.rgba.clone(),
                    },
                })
            })
            .unwrap_or(Cursor::Default);
        ctx.set_cursor(cursor);
    }

    /// Flushes cursor, scaling mode, fullscreen, minimize and quit requests to `park-platform`.
    pub fn flush_platform(&mut self, ctx: &mut Context) {
        self.sync_cursor(ctx);
        if let Some(fit) = self.common.want_scaling_fit.take() {
            ctx.set_scaling_mode(if fit { ScalingMode::Fit } else { ScalingMode::Integer });
        }
        if let Some(fs) = self.common.want_fullscreen.take() {
            ctx.set_fullscreen(fs);
        }
        if std::mem::take(&mut self.common.minimize) {
            ctx.minimize();
        }
        if self.common.quit {
            ctx.quit();
        }
    }
}

impl Game for Shell {
    fn update(&mut self, ctx: &mut Context) {
        if ctx.window_size() != self.window_size {
            self.set_window_size(ctx.window_size());
        }
        self.step();
        self.flush_platform(ctx);
    }

    fn event(&mut self, event: &Event, ctx: &mut Context) {
        match event {
            Event::CloseRequested => self.close_requested(),
            Event::Focus(focused) => self.set_active(*focused),
            Event::Suspended => self.set_active(false),
            Event::Resumed => self.set_active(true),
            Event::Resized(size) => self.set_window_size(Some(*size)),
            _ => {}
        }
        if ctx.window_size() != self.window_size {
            self.set_window_size(ctx.window_size());
        }
        if !self.common.settings_open {
            for i in input::convert(event) {
                self.input(i);
            }
        }
        self.flush_platform(ctx);
    }

    fn draw(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        self.render(fb, palette);
    }

    fn overlay(&mut self, ui: &park_platform::egui::Context, ctx: &mut Context) {
        crate::settings_ui::draw(ui, &mut self.common);
        if self.desired_size() != self.common.size {
            self.sync_size();
        }
        self.flush_platform(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn park_view_size_picks_integer_scale_and_clamps() {
        assert_eq!(park_view_size(Size::new(640, 480), 2), Size::new(640, 480));
        assert_eq!(park_view_size(Size::new(1280, 960), 2), Size::new(640, 480));
        assert_eq!(park_view_size(Size::new(1920, 1080), 2), Size::new(960, 540));
        assert_eq!(park_view_size(Size::new(960, 540), 2), Size::new(960, 540));
        assert_eq!(park_view_size(Size::new(2560, 1440), 2), Size::new(1280, 720));
        assert_eq!(park_view_size(Size::new(3840, 2160), 2), Size::new(1920, 1080));
        assert_eq!(park_view_size(Size::new(3840, 2160), 1), Size::new(1920, 1200));
        assert_eq!(park_view_size(Size::new(400, 300), 2), Size::new(640, 480));
    }
}

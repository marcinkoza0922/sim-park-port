//! The game shell: the screen state machine on `park-platform`'s [`Game`] trait, the shell
//! clock, tooltips and sounds.

use park_platform::{
    Context, Cursor, CursorImage, Event, Framebuffer, Game, Key, KeyEvent, Pacing, Palette,
    ScalingMode, Size,
};

use crate::common::Common;
use crate::input::{self, Input};
use crate::launch::startup::Startup;
use crate::save;
use crate::screen::{Next, Screen};
use crate::touch::TouchRouter;
use crate::ui::tooltip::Tooltip;

/// Long-press duration (in shell ms) before showing a control tooltip in touch mode.
const LONG_PRESS_MS: u64 = 450;
/// How long timed touch tooltips (card selection or long-press) stay visible.
const TIMED_TIP_MS: u64 = 2_500;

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

/// Chooses an aspect-preserving, DPI-aware logical park-view size for touch devices so buttons
/// stay finger-sized on high-DPI phones while filling widescreen displays cleanly without bars.
pub fn touch_park_view_size(window: Size, scale_factor: f32) -> Size {
    if window.is_empty() {
        return Size::DEFAULT;
    }
    let density = scale_factor.clamp(1.5, 4.0);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped positive")]
    let target_h = (window.height as f32 / density).round().max(480.0) as u32;
    let h = target_h.clamp(480, MAX_PARK_VIEW.height);
    let aspect_w = u64::from(h) * u64::from(window.width) / u64::from(window.height.max(1));
    let w = u32::try_from(aspect_w).unwrap_or(MAX_PARK_VIEW.width).clamp(640, MAX_PARK_VIEW.width);
    Size::new(w, h)
}

#[derive(Debug)]
pub struct Shell {
    pub common: Common,
    pub screen: Screen,
    pub tooltip: Tooltip,
    touch_router: TouchRouter,
    /// Active stationary touch press `(x, y, started_ms)` for long-press tooltips.
    touch_hold: Option<(i32, i32, u64)>,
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
        let mut shell = Self {
            common,
            screen,
            tooltip: Tooltip::default(),
            touch_router: TouchRouter::default(),
            touch_hold: None,
            window_size: None,
        };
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
        let ui_scale = self.common.options.config.ui_scale;
        self.window_size.map_or(Size::DEFAULT, |w| {
            if ui_scale > 0 {
                park_view_size(w, u32::from(ui_scale))
            } else if self.common.touch_mode {
                touch_park_view_size(w, self.common.scale_factor)
            } else {
                park_view_size(w, self.common.options.scale)
            }
        })
    }

    /// Whether a blocking native-DPI overlay (Settings, touch menu, file picker, dialog, or
    /// name input) is open and should suppress game input and custom cursors.
    pub fn has_blocking_overlay(&self) -> bool {
        self.common.settings_open || self.screen.has_blocking_touch_overlay(&self.common)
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
            Input::Move(x, y) => {
                c.pointer = (x, y);
                if let Some((hx, hy, _)) = self.touch_hold {
                    let (dx, dy) = (x - hx, y - hy);
                    if dx * dx + dy * dy >= 100 {
                        self.touch_hold = None;
                    }
                }
            }
            Input::Press(x, y) => {
                c.pointer = (x, y);
                if c.touch_mode {
                    self.touch_hold = Some((x, y, c.now));
                }
            }
            Input::Release(x, y) => {
                c.pointer = (x, y);
                self.touch_hold = None;
            }
            Input::CancelPointer => {
                self.touch_hold = None;
            }
            Input::Char(_) | Input::ScrollKey(..) | Input::Wheel(_) | Input::Pan { .. } => {}
        }
        let next = self.screen.input(input, c);
        self.go(next);
        if self.desired_size() != self.common.size {
            self.sync_size();
        }
        if std::mem::take(&mut self.common.show_timed_tip) {
            let (x, y) = self.common.pointer;
            if let Some(tip) = self.screen.tip(x, y, &self.common) {
                self.tooltip.show_timed(tip, self.common.now + TIMED_TIP_MS);
            }
        } else if !self.common.touch_mode && matches!(input, Input::Move(..) | Input::Press(..)) {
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
        self.tooltip.update(self.common.now);
        if self.common.touch_mode
            && let Some((hx, hy, since)) = self.touch_hold
            && self.common.now >= since + LONG_PRESS_MS
        {
            self.touch_hold = None;
            if let Some(tip) = self.screen.tip(hx, hy, &self.common) {
                self.tooltip.show_timed(tip, self.common.now + TIMED_TIP_MS);
            }
        }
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
        let wanted = if self.has_blocking_overlay() || self.common.touch_mode {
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
        if let Some(show) = self.common.want_soft_keyboard.take() {
            ctx.set_soft_keyboard(show);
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
        self.common.scale_factor = ctx.scale_factor();
        self.common.safe_insets = ctx.safe_insets();
        match event {
            Event::CloseRequested => self.close_requested(),
            Event::Focus(focused) => {
                if !focused {
                    self.touch_router.reset();
                    self.touch_hold = None;
                }
                self.set_active(*focused);
            }
            Event::Suspended => {
                self.touch_router.reset();
                self.touch_hold = None;
                self.set_active(false);
                self.common.sounds.pause_output();
                if matches!(self.screen, Screen::Park(_))
                    && let Err(e) = save::autosave(&self.common)
                {
                    log::warn!("suspend autosave failed: {e}");
                }
            }
            Event::Resumed => {
                self.common.sounds.resume_output();
                self.set_active(true);
            }
            Event::Resized(size) => self.set_window_size(Some(*size)),
            _ => {}
        }
        if ctx.window_size() != self.window_size {
            self.set_window_size(ctx.window_size());
        }
        // Android Back button dismisses open native-DPI overlays before reaching game screens.
        if matches!(event, Event::Key(KeyEvent { key: Key::Back, pressed: true, .. })) {
            if self.common.settings_open {
                self.common.settings_open = false;
                self.flush_platform(ctx);
                return;
            }
            if self.screen.dismiss_touch_overlay(&self.common) {
                self.flush_platform(ctx);
                return;
            }
        }
        if !self.has_blocking_overlay() {
            let inputs = match event {
                Event::Touch { id, phase, pos } => {
                    self.common.touch_mode = true;
                    self.touch_router.handle(*id, *phase, *pos)
                }
                _ => input::convert(event),
            };
            for i in inputs {
                self.input(i);
            }
        }
        self.flush_platform(ctx);
    }

    fn draw(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        self.render(fb, palette);
    }

    fn overlay(&mut self, ui: &park_platform::egui::Context, ctx: &mut Context) {
        self.common.scale_factor = ctx.scale_factor();
        self.common.safe_insets = ctx.safe_insets();
        crate::settings_ui::draw(ui, &mut self.common);
        if !self.common.settings_open {
            let next = self.screen.overlay(ui, &mut self.common);
            self.go(next);
        }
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

    #[test]
    fn touch_park_view_size_preserves_widescreen_aspect_and_finger_scale() {
        // 2400×1080 phone at 2.75× DPI: clamps height to 480 and fills 20:9 width cleanly.
        assert_eq!(touch_park_view_size(Size::new(2400, 1080), 2.75), Size::new(1066, 480));
        // 2560×1600 tablet at 2.0× DPI: 1280×800 widescreen.
        assert_eq!(touch_park_view_size(Size::new(2560, 1600), 2.0), Size::new(1280, 800));
        // Empty or narrow screen clamps to at least 640×480.
        assert_eq!(touch_park_view_size(Size::new(0, 0), 2.0), Size::DEFAULT);
        assert_eq!(touch_park_view_size(Size::new(1080, 2400), 2.75), Size::new(640, 873));
    }
}

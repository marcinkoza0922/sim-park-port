//! Android entry point and platform bridge: attaches winit's event loop to an `AndroidApp`
//! from `android_main`, queries display safe-area insets from `content_rect`, and drives the
//! Android soft keyboard (IME). On non-Android targets, [`PlatformBridge`] is a zero-sized no-op.

#[cfg(target_os = "android")]
use winit::event_loop::EventLoop;
#[cfg(target_os = "android")]
use winit::platform::android::EventLoopBuilderExtAndroid;
#[cfg(target_os = "android")]
use winit::platform::android::activity::AndroidApp;

#[cfg(target_os = "android")]
use crate::Error;
use crate::framebuffer::Size;
use crate::game::Insets;
#[cfg(target_os = "android")]
use crate::game::{Config, Game};

/// Runs `game` inside an Android native activity started from `android_main`.
#[cfg(target_os = "android")]
pub fn run_android<G: Game>(app: AndroidApp, config: Config, game: G) -> Result<(), Error> {
    let bridge = PlatformBridge::from_app(app.clone());
    let event_loop =
        EventLoop::builder().with_android_app(app).build().map_err(Error::EventLoop)?;
    super::run_event_loop(event_loop, config, game, bridge)
}

/// Platform hooks for display safe-area insets and soft-keyboard visibility.
#[derive(Default)]
pub(super) struct PlatformBridge {
    #[cfg(target_os = "android")]
    app: Option<AndroidApp>,
    #[cfg(target_os = "android")]
    game_ime: bool,
    #[cfg(target_os = "android")]
    ime_shown: bool,
}

#[cfg(target_os = "android")]
impl PlatformBridge {
    pub(super) fn from_app(app: AndroidApp) -> Self {
        Self { app: Some(app), game_ime: false, ime_shown: false }
    }

    pub(super) fn safe_insets(&self, window: Size) -> Insets {
        let Some(app) = &self.app else { return Insets::default() };
        let rect = app.content_rect();
        if rect.right <= rect.left || rect.bottom <= rect.top || window.is_empty() {
            return Insets::default();
        }
        let w = i64::from(window.width);
        let h = i64::from(window.height);
        let clamp = |v: i64| u32::try_from(v.clamp(0, w.max(h))).unwrap_or(0);
        Insets {
            left: clamp(i64::from(rect.left)),
            top: clamp(i64::from(rect.top)),
            right: clamp(w - i64::from(rect.right)),
            bottom: clamp(h - i64::from(rect.bottom)),
        }
    }

    pub(super) fn set_game_ime(&mut self, visible: bool) {
        self.game_ime = visible;
        self.apply_ime(visible);
    }

    #[cfg(feature = "egui")]
    pub(super) fn sync_overlay_ime(&mut self, overlay_wants_ime: bool) {
        self.apply_ime(self.game_ime || overlay_wants_ime);
    }

    fn apply_ime(&mut self, visible: bool) {
        if self.ime_shown == visible {
            return;
        }
        self.ime_shown = visible;
        if let Some(app) = &self.app {
            if visible {
                app.show_soft_input(true);
            } else {
                app.hide_soft_input(true);
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
impl PlatformBridge {
    #[expect(clippy::unused_self, reason = "matches Android PlatformBridge API")]
    pub(super) fn safe_insets(&self, _window: Size) -> Insets {
        Insets::default()
    }

    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_ref_mut,
        reason = "matches Android PlatformBridge API"
    )]
    pub(super) fn set_game_ime(&mut self, _visible: bool) {}

    #[cfg(feature = "egui")]
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_ref_mut,
        reason = "matches Android PlatformBridge API"
    )]
    pub(super) fn sync_overlay_ime(&mut self, _overlay_wants_ime: bool) {}
}

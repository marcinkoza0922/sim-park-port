//! Platform layer for the SimPark port: a window, an 8-bit indexed framebuffer presented
//! through wgpu with the palette applied in a shader, integer or aspect-preserving fit scaling
//! with letterboxing, input mapped to framebuffer pixels, frame pacing, and a headless
//! screenshot path.
//!
//! The game implements [`Game`] and never touches winit or wgpu. Design notes:
//! `docs/design/platform.md`.
//!
//! ```no_run
//! use park_platform::{Config, Context, Framebuffer, Game, Palette};
//!
//! struct Demo(u8);
//!
//! impl Game for Demo {
//!     fn update(&mut self, _: &mut Context) {
//!         self.0 = self.0.wrapping_add(1);
//!     }
//!     fn draw(&mut self, fb: &mut Framebuffer, _: &mut Palette) {
//!         fb.fill(self.0);
//!     }
//! }
//!
//! park_platform::run(Config::default(), Demo(0)).unwrap();
//! ```

pub mod convert;
mod error;
mod framebuffer;
mod game;
mod gpu;
pub mod headless;
mod input;
#[cfg(feature = "egui")]
mod overlay;
pub mod pacing;
pub mod scaling;
mod window;

#[cfg(feature = "egui")]
pub use egui;
pub use error::Error;
pub use framebuffer::{DEFAULT_HEIGHT, DEFAULT_WIDTH, Framebuffer, Palette, Size};
pub use game::{Config, Context, Cursor, CursorImage, Game, Insets};
pub use input::{Event, Key, KeyEvent, Modifiers, MouseButton, TouchPhase};
pub use pacing::Pacing;
pub use scaling::{Point, ScalingMode, Viewport};
pub use window::run;
#[cfg(target_os = "android")]
pub use window::run_android;
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

//! Native-DPI touch-friendly `egui` overlays for Android and `--touch` desktop mode.
//!
//! Only non-in-game interfaces (Settings, Save/Load picker, Game Menu, modal confirmations,
//! Ranger Name text entry, and first-run Data Setup) are redrawn here; all in-game art
//! (park view, PDA, map window, Rizzo, launch screens) stays faithfully rendered in the 8-bit
//! framebuffer.

pub mod dir_browser;
pub mod file_picker;
pub mod game_menu;
pub mod name_input;
pub mod setup;
pub mod style;

pub use self::file_picker::TouchFilePicker;
pub use self::game_menu::{
    MenuAction, MenuSnapshot, draw_confirm_dialog, draw_game_menu, draw_park_hud,
};
pub use self::name_input::TouchNameInput;
pub use self::setup::{BootstrapGame, DataSetup, FolderPickState, FolderPicker, HostPaths};

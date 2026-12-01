//! First-run data setup screen and host wrapper for platforms without CLI arguments (Android).
//!
//! When the original SimPark files (`DATA/SIMPARK.SPD`, etc.) are not yet present in the app's
//! storage directories, [`BootstrapGame`] displays a touch-friendly `egui` setup guide telling
//! the player where to copy `SIMPARK/`, lets them enter a custom path or rescan, and transitions
//! seamlessly into [`Shell`] once the archives load.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use park_assets::GameData;
use park_formats::game_dir::GameDir;
use park_platform::{Context, Event, Framebuffer, Game, Palette, egui};

use super::style::{
    ACCENT, BG_CARD, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, apply_touch_style, modal_frame,
    primary_button, safe_screen_rect, secondary_button,
};
use crate::common::{Common, Options};
use crate::config::UserConfig;
use crate::shell::Shell;
use crate::sound::Sounds;

/// Storage paths provided by the host platform (e.g. Android `internal_data_path` /
/// `external_data_path`).
#[derive(Debug, Clone)]
pub struct HostPaths {
    /// Candidate directories checked automatically for `SIMPARK` files, in priority order.
    pub search_dirs: Vec<PathBuf>,
    /// Primary user-accessible directory shown in the copy instructions.
    pub recommended_dir: PathBuf,
    /// Where saved parks (`.spk`) are written and listed.
    pub save_dir: PathBuf,
    /// Where `config.ini` is stored.
    pub config_path: Option<PathBuf>,
}

impl HostPaths {
    /// Probes `configured_dir` (from `config.ini`) and `search_dirs` for a valid SimPark folder.
    pub fn find_game_dir(&self, configured_dir: Option<&Path>) -> Result<GameDir, String> {
        if let Some(dir) = configured_dir
            && let Ok(found) = GameDir::new(dir)
        {
            return Ok(found);
        }
        for candidate in &self.search_dirs {
            if let Ok(found) = GameDir::new(candidate) {
                return Ok(found);
            }
        }
        Err(format!(
            "SimPark files not found yet. Copy your SIMPARK folder to:\n{}",
            self.recommended_dir.display()
        ))
    }
}

/// Interactive touch setup state shown until valid SimPark game data is loaded.
#[derive(Debug)]
pub struct DataSetup {
    paths: HostPaths,
    custom_path: String,
    status: String,
    user_config: UserConfig,
}

impl DataSetup {
    pub fn new(paths: HostPaths, user_config: UserConfig, status: String) -> Self {
        let custom_path =
            user_config.game_dir.as_ref().unwrap_or(&paths.recommended_dir).display().to_string();
        Self { paths, custom_path, status, user_config }
    }

    pub fn try_load(&mut self) -> Option<Arc<GameData>> {
        let trimmed = self.custom_path.trim();
        let explicit = (!trimmed.is_empty()).then(|| PathBuf::from(trimmed));
        let dir = match self.paths.find_game_dir(explicit.as_deref()) {
            Ok(dir) => dir,
            Err(msg) => {
                self.status = msg;
                return None;
            }
        };
        let root = dir.root().to_path_buf();
        match GameData::load(dir) {
            Ok(data) => {
                self.user_config.game_dir = Some(root);
                if let Some(cfg_path) = &self.paths.config_path
                    && let Err(e) = self.user_config.save(cfg_path)
                {
                    log::warn!("saving config {}: {e}", cfg_path.display());
                }
                Some(Arc::new(data))
            }
            Err(e) => {
                self.status = format!("Could not load game archives: {e}");
                None
            }
        }
    }

    /// Draws the first-run setup UI; returns loaded [`GameData`] once the player's files load.
    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        insets: park_platform::Insets,
    ) -> Option<Arc<GameData>> {
        let safe = safe_screen_rect(ctx, insets);
        let width = (safe.width() - 24.0).clamp(300.0, 600.0);
        let max_h = (safe.height() - 24.0).max(240.0);
        let mut loaded = None;

        egui::Window::new("SimPark Data Setup")
            .id(egui::Id::unique("touch_data_setup"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(modal_frame())
            .fixed_size(egui::vec2(width, max_h))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                apply_touch_style(ui);
                ui.heading("Welcome to SimPark");
                ui.label(
                    egui::RichText::new("Copy your original 1996 SimPark files to play.")
                        .color(TEXT_MUTED),
                );
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("setup_scroll")
                    .max_height((max_h - 135.0).max(100.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label("1. Copy your SIMPARK folder (including DATA/) to:");
                        egui::Frame::NONE
                            .fill(BG_CARD)
                            .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(
                                        self.paths.recommended_dir.display().to_string(),
                                    )
                                    .color(ACCENT),
                                );
                            });
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Required files: DATA/SIMPARK.SPD, DATA/SOUNDZ.SPD, DATA/COMPUTER.SPD, DATA/RIZZO.SPD, BACKGND.DWD",
                            )
                            .small()
                            .color(TEXT_MUTED),
                        );

                        ui.add_space(8.0);
                        ui.label("2. Or enter the folder path containing DATA/SIMPARK.SPD:");
                        ui.add_sized(
                            egui::vec2(ui.available_width(), 42.0),
                            egui::TextEdit::singleline(&mut self.custom_path)
                                .hint_text("/storage/emulated/0/.../SIMPARK"),
                        );

                        if !self.status.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(&self.status)
                                    .small()
                                    .color(TEXT_PRIMARY),
                            );
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    if secondary_button(ui, "Use Default Path", 150.0).clicked() {
                        self.custom_path = self.paths.recommended_dir.display().to_string();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "Scan & Launch", 150.0).clicked() {
                            loaded = self.try_load();
                        }
                    });
                });
            });

        loaded
    }
}

/// Top-level [`Game`] host that starts in [`DataSetup`] when original files are missing and
/// switches live into [`Shell`] once they are found.
#[derive(Debug)]
#[expect(clippy::large_enum_variant, reason = "Shell lives for the rest of the run once loaded")]
pub enum BootstrapGame {
    Setup(DataSetup),
    Running(Shell),
}

impl BootstrapGame {
    /// Tries to locate and load `GameData` immediately; falls back to the interactive setup UI.
    pub fn start(paths: HostPaths, touch_mode: bool) -> Self {
        let mut user_config =
            paths.config_path.as_deref().map_or_else(UserConfig::default, UserConfig::load);
        if touch_mode && paths.config_path.as_deref().is_some_and(|p| !p.exists()) {
            user_config.scaling_fit = true;
        }
        match paths.find_game_dir(user_config.game_dir.as_deref()).and_then(|d| {
            GameData::load(d).map_err(|e| format!("Could not load game archives: {e}"))
        }) {
            Ok(data) => Self::Running(build_shell(Arc::new(data), &paths, user_config, touch_mode)),
            Err(status) => Self::Setup(DataSetup::new(paths, user_config, status)),
        }
    }
}

fn build_shell(
    data: Arc<GameData>,
    paths: &HostPaths,
    user_config: UserConfig,
    touch_mode: bool,
) -> Shell {
    let output = Sounds::open_output();
    let options = Options {
        seed: None,
        save_dir: Some(paths.save_dir.clone()),
        load: None,
        view_size: None,
        log_events: false,
        scale: user_config.scale.unwrap_or(crate::config::DEFAULT_SCALE),
        resizable_park_view: user_config.resizable_park_view,
        sound_off: user_config.sound_off,
        music_off: user_config.music_off,
        rizzo_off: user_config.rizzo_off,
        config_path: paths.config_path.clone(),
        config: user_config,
        touch_mode,
    };
    Shell::new(Common::new(data, output, options))
}

impl Game for BootstrapGame {
    fn update(&mut self, ctx: &mut Context) {
        if let Self::Running(shell) = self {
            shell.update(ctx);
        }
    }

    fn event(&mut self, event: &Event, ctx: &mut Context) {
        if let Self::Running(shell) = self {
            shell.event(event, ctx);
        }
    }

    fn draw(&mut self, fb: &mut Framebuffer, palette: &mut Palette) {
        match self {
            Self::Setup(_) => {
                palette.colors_mut()[0] = [18, 26, 21];
                fb.fill(0);
            }
            Self::Running(shell) => shell.draw(fb, palette),
        }
    }

    fn overlay(&mut self, ui: &egui::Context, ctx: &mut Context) {
        match self {
            Self::Setup(setup) => {
                if let Some(data) = setup.draw(ui, ctx.safe_insets()) {
                    let shell = build_shell(data, &setup.paths, setup.user_config.clone(), true);
                    *self = Self::Running(shell);
                }
            }
            Self::Running(shell) => shell.overlay(ui, ctx),
        }
    }
}

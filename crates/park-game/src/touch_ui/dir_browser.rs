//! Touch-friendly in-app folder browser used by [`super::setup::DataSetup`] when no native
//! system folder picker (such as Android SAF) is provided by the host.

use std::fs;
use std::path::{Path, PathBuf};

use park_formats::game_dir::GameDir;
use park_platform::{Insets, egui};

use super::style::{
    ACCENT, BG_CARD, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TOUCH_BTN_H, apply_touch_style,
    draw_backdrop, modal_frame, primary_button, safe_screen_rect, secondary_button,
};

/// Result returned by [`TouchDirBrowser::draw`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirBrowserAction {
    Pending,
    Selected(PathBuf),
    Cancel,
}

/// Interactive touch folder browser for locating `SIMPARK/` on platforms without a native picker.
#[derive(Debug, Clone)]
pub struct TouchDirBrowser {
    current: PathBuf,
    subdirs: Vec<PathBuf>,
    has_game_data: bool,
    read_error: Option<String>,
}

impl TouchDirBrowser {
    /// Opens the browser starting at the nearest existing ancestor of `start`, falling back to
    /// the current working directory or `/`.
    pub fn open(start: &Path) -> Self {
        let initial = nearest_existing_dir(start);
        let mut browser = Self {
            current: initial,
            subdirs: Vec::new(),
            has_game_data: false,
            read_error: None,
        };
        browser.refresh();
        browser
    }

    pub fn current_dir(&self) -> &Path {
        &self.current
    }

    fn navigate(&mut self, dir: PathBuf) {
        self.current = dir;
        self.refresh();
    }

    fn refresh(&mut self) {
        self.has_game_data = GameDir::new(&self.current).is_ok();
        self.subdirs.clear();
        match fs::read_dir(&self.current) {
            Ok(iter) => {
                self.read_error = None;
                let mut dirs: Vec<PathBuf> = iter
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .filter(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| !n.starts_with('.'))
                    })
                    .collect();
                dirs.sort_by(|a, b| {
                    let na = a.file_name().map_or_else(String::new, |n| {
                        n.to_string_lossy().to_ascii_lowercase()
                    });
                    let nb = b.file_name().map_or_else(String::new, |n| {
                        n.to_string_lossy().to_ascii_lowercase()
                    });
                    na.cmp(&nb)
                });
                self.subdirs = dirs;
            }
            Err(e) => {
                self.read_error = Some(format!("Cannot read folder: {e}"));
            }
        }
    }

    pub fn draw(&mut self, ctx: &egui::Context, insets: Insets) -> DirBrowserAction {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return DirBrowserAction::Cancel;
        }
        draw_backdrop(ctx, "touch_dir_browser_backdrop");

        let safe = safe_screen_rect(ctx, insets);
        let width = (safe.width() - 24.0).clamp(300.0, 580.0);
        let max_h = (safe.height() - 24.0).max(240.0);
        let mut action = DirBrowserAction::Pending;

        egui::Window::new("Choose SIMPARK Folder")
            .id(egui::Id::unique("touch_dir_browser"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .frame(modal_frame())
            .fixed_size(egui::vec2(width, max_h))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                apply_touch_style(ui);
                ui.horizontal(|ui| {
                    ui.heading("Choose SIMPARK Folder");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(ui, "✕", TOUCH_BTN_H).clicked() {
                            action = DirBrowserAction::Cancel;
                        }
                    });
                });

                ui.horizontal(|ui| {
                    let parent = self.current.parent().map(Path::to_path_buf);
                    ui.add_enabled_ui(parent.is_some(), |ui| {
                        if secondary_button(ui, "Up", 72.0).clicked()
                            && let Some(p) = parent
                        {
                            self.navigate(p);
                        }
                    });
                    ui.label(
                        egui::RichText::new(self.current.display().to_string())
                            .small()
                            .color(if self.has_game_data { ACCENT } else { TEXT_MUTED }),
                    );
                });

                if self.has_game_data {
                    ui.label(
                        egui::RichText::new("SimPark data found in this folder!")
                            .small()
                            .color(ACCENT),
                    );
                } else if let Some(err) = &self.read_error {
                    ui.label(
                        egui::RichText::new(err)
                            .small()
                            .color(egui::Color32::from_rgb(240, 120, 110)),
                    );
                }
                ui.separator();

                let mut next_dir = None;
                let list_h = (max_h - 195.0).max(88.0);
                egui::ScrollArea::vertical()
                    .id_salt("touch_dir_browser_list")
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.subdirs.is_empty() {
                            ui.add_space(12.0);
                            ui.label(egui::RichText::new("No subfolders here.").color(TEXT_MUTED));
                        } else {
                            for dir in &self.subdirs {
                                let name = dir
                                    .file_name()
                                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                                let frame = egui::Frame::NONE
                                    .fill(BG_CARD)
                                    .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                                    .corner_radius(egui::CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(12, 10));
                                let resp = frame
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.label(
                                            egui::RichText::new(format!("{name}/"))
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.clicked() {
                                    next_dir = Some(dir.clone());
                                }
                                ui.add_space(4.0);
                            }
                        }
                    });
                if let Some(dir) = next_dir {
                    self.navigate(dir);
                }

                ui.separator();
                ui.horizontal(|ui| {
                    if secondary_button(ui, "Cancel", 100.0).clicked() {
                        action = DirBrowserAction::Cancel;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "Select This Folder", 170.0).clicked() {
                            action = DirBrowserAction::Selected(self.current.clone());
                        }
                    });
                });
            });

        action
    }
}

fn nearest_existing_dir(start: &Path) -> PathBuf {
    let mut cur = start;
    loop {
        if cur.is_dir() {
            return cur.to_path_buf();
        }
        match cur.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => cur = parent,
            _ => break,
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"))
}

//! Touch-friendly native-DPI Save and Open Park overlay drawn via `egui`.
//!
//! Replaces the 640 × 480 bevelled `FileDialog` whenever `Common::touch_mode` is active,
//! providing large single-tap rows, finger-drag scrolling, native soft-keyboard filename entry,
//! overwrite confirmation, and save deletion.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use park_platform::{Insets, egui};

use super::style::{
    ACCENT, BG_CARD, BG_CARD_SELECTED, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TOUCH_BTN_H,
    apply_touch_style, danger_button, draw_backdrop, modal_frame, primary_button, safe_screen_rect,
    secondary_button,
};
use crate::save::{self, ParkEntry};
use crate::ui::file_dialog::{FileAction, FileMode};

const MAX_FILENAME: usize = 48;

/// Touch-friendly Save / Open park picker state.
#[derive(Debug, Clone)]
pub struct TouchFilePicker {
    pub mode: FileMode,
    pub dir: PathBuf,
    entries: Vec<ParkEntry>,
    selected: Option<usize>,
    filename: String,
    confirm_overwrite: Option<PathBuf>,
    confirm_delete: Option<usize>,
    status_error: Option<String>,
}

impl TouchFilePicker {
    /// Opens the "Load a Saved Park" touch overlay listing `.spk` and `.prk` files in `dir`.
    pub fn open(dir: PathBuf) -> Self {
        let entries = save::list_parks(&dir, true);
        let selected = (!entries.is_empty()).then_some(0);
        Self {
            mode: FileMode::Open,
            dir,
            entries,
            selected,
            filename: String::new(),
            confirm_overwrite: None,
            confirm_delete: None,
            status_error: None,
        }
    }

    /// Opens the "Save Park" touch overlay pre-filled with `park_name`.
    pub fn save(dir: PathBuf, park_name: &str) -> Self {
        let entries = save::list_parks(&dir, false);
        Self {
            mode: FileMode::Save,
            dir,
            entries,
            selected: None,
            filename: save::file_name(park_name),
            confirm_overwrite: None,
            confirm_delete: None,
            status_error: None,
        }
    }

    pub fn entries(&self) -> &[ParkEntry] {
        &self.entries
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Handles an Escape / Android Back press: dismisses inner confirmation first, else cancels.
    pub fn handle_back(&mut self) -> bool {
        !(self.confirm_overwrite.take().is_some() || self.confirm_delete.take().is_some())
    }

    fn refresh(&mut self) {
        let include_prk = self.mode == FileMode::Open;
        self.entries = save::list_parks(&self.dir, include_prk);
        if let Some(i) = self.selected
            && i >= self.entries.len()
        {
            self.selected = self.entries.len().checked_sub(1);
        }
        self.confirm_delete = None;
    }

    fn can_confirm(&self) -> bool {
        match self.mode {
            FileMode::Open => self.selected.and_then(|i| self.entries.get(i)).is_some(),
            FileMode::Save => !self.filename.trim().is_empty(),
        }
    }

    fn try_confirm(&mut self) -> FileAction {
        match self.mode {
            FileMode::Open => match self.selected.and_then(|i| self.entries.get(i)) {
                Some(entry) => FileAction::Confirm(entry.path.clone()),
                None => FileAction::Pending,
            },
            FileMode::Save => {
                if self.filename.trim().is_empty() {
                    return FileAction::Pending;
                }
                let name = save::ensure_extension(&self.filename);
                let path = self.dir.join(&name);
                if path.exists() {
                    self.confirm_overwrite = Some(path);
                    FileAction::Pending
                } else {
                    FileAction::Confirm(path)
                }
            }
        }
    }

    /// Renders the touch file picker overlay and returns any completed action.
    pub fn draw(&mut self, ctx: &egui::Context, insets: Insets) -> FileAction {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.handle_back() {
            return FileAction::Cancel;
        }

        draw_backdrop(ctx, "touch_file_picker_backdrop");

        let safe = safe_screen_rect(ctx, insets);
        let width = (safe.width() - 24.0).clamp(280.0, 560.0);
        let max_h = (safe.height() - 24.0).max(220.0);
        let mut action = FileAction::Pending;

        egui::Window::new(self.title())
            .id(egui::Id::unique("touch_file_picker"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .frame(modal_frame())
            .fixed_size(egui::vec2(width, max_h))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                apply_touch_style(ui);
                action = self.draw_contents(ui, max_h);
            });

        action
    }

    fn title(&self) -> &'static str {
        match self.mode {
            FileMode::Open => "Load a Saved Park",
            FileMode::Save => "Save Park",
        }
    }

    fn draw_contents(&mut self, ui: &mut egui::Ui, max_h: f32) -> FileAction {
        let mut action = FileAction::Pending;

        ui.horizontal(|ui| {
            ui.heading(self.title());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, "✕", TOUCH_BTN_H).clicked() {
                    action = FileAction::Cancel;
                }
            });
        });
        ui.label(egui::RichText::new(self.dir.display().to_string()).small().color(TEXT_MUTED));
        ui.separator();

        if let Some(err) = &self.status_error {
            ui.label(egui::RichText::new(err).color(egui::Color32::from_rgb(240, 120, 110)));
        }

        // Overwrite confirmation banner.
        if let Some(path) = self.confirm_overwrite.clone() {
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into());
            ui.add_space(6.0);
            ui.label(format!("{name} already exists. Overwrite it?"));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if danger_button(ui, "Overwrite", 130.0).clicked() {
                    self.confirm_overwrite = None;
                    action = FileAction::Confirm(path);
                }
                if secondary_button(ui, "Back", 110.0).clicked() {
                    self.confirm_overwrite = None;
                }
            });
            return action;
        }

        // Delete confirmation banner.
        if let Some(idx) = self.confirm_delete {
            if let Some(entry) = self.entries.get(idx).cloned() {
                ui.add_space(6.0);
                ui.label(format!("Delete saved park \"{}\"?", entry.name));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if danger_button(ui, "Delete", 120.0).clicked() {
                        match fs::remove_file(&entry.path) {
                            Ok(()) => {
                                self.status_error = None;
                                self.refresh();
                            }
                            Err(e) => {
                                self.status_error = Some(format!("Could not delete: {e}"));
                                self.confirm_delete = None;
                            }
                        }
                    }
                    if secondary_button(ui, "Cancel", 110.0).clicked() {
                        self.confirm_delete = None;
                    }
                });
                return action;
            }
            self.confirm_delete = None;
        }

        // Save mode filename editor (above the list so it stays visible above mobile keyboards).
        if self.mode == FileMode::Save {
            ui.horizontal(|ui| {
                ui.label("Name:");
                let resp = ui.add_sized(
                    egui::vec2((ui.available_width() - 8.0).max(120.0), 40.0),
                    egui::TextEdit::singleline(&mut self.filename)
                        .char_limit(MAX_FILENAME)
                        .hint_text("Park name"),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    action = self.try_confirm();
                }
            });
            ui.add_space(4.0);
        }

        // Finger-scrollable saved park list.
        let reserve = if self.mode == FileMode::Save { 215.0 } else { 165.0 };
        let list_h = (max_h - reserve).max(88.0);
        egui::ScrollArea::vertical()
            .id_salt("touch_park_list")
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.entries.is_empty() {
                    ui.add_space(16.0);
                    ui.centered_and_justified(|ui| {
                        ui.label(egui::RichText::new("No saved parks found.").color(TEXT_MUTED));
                    });
                } else {
                    self.draw_entries(ui);
                }
            });

        ui.separator();

        // Bottom action bar.
        ui.horizontal(|ui| {
            let can_delete = self.selected.and_then(|i| self.entries.get(i)).is_some();
            if can_delete && secondary_button(ui, "Delete", 92.0).clicked() {
                self.confirm_delete = self.selected;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let primary_label = match self.mode {
                    FileMode::Open => "Load Park",
                    FileMode::Save => "Save Park",
                };
                ui.add_enabled_ui(self.can_confirm(), |ui| {
                    if primary_button(ui, primary_label, 128.0).clicked() {
                        action = self.try_confirm();
                    }
                });
                if secondary_button(ui, "Cancel", 100.0).clicked() {
                    action = FileAction::Cancel;
                }
            });
        });

        action
    }

    fn draw_entries(&mut self, ui: &mut egui::Ui) {
        let mut picked = None;
        for (idx, entry) in self.entries.iter().enumerate() {
            let is_sel = self.selected == Some(idx);
            let fill = if is_sel { BG_CARD_SELECTED } else { BG_CARD };
            let stroke = if is_sel {
                egui::Stroke::new(2.0, ACCENT)
            } else {
                egui::Stroke::new(1.0, BORDER_SUBTLE)
            };
            let frame = egui::Frame::NONE
                .fill(fill)
                .stroke(stroke)
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(12, 10));
            let resp = frame
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&entry.name).strong().color(TEXT_PRIMARY));
                            if let Some(meta) = entry_subtitle(&entry.path, entry.modified) {
                                ui.label(egui::RichText::new(meta).small().color(TEXT_MUTED));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let badge = format_badge(&entry.path);
                            ui.label(egui::RichText::new(badge).small().color(ACCENT));
                        });
                    });
                })
                .response
                .interact(egui::Sense::click());
            if resp.clicked() {
                picked = Some(idx);
            }
            ui.add_space(4.0);
        }
        if let Some(idx) = picked {
            self.selected = Some(idx);
            if self.mode == FileMode::Save
                && let Some(entry) = self.entries.get(idx)
            {
                self.filename = entry.name.clone();
            }
        }
    }
}

fn format_badge(path: &Path) -> &'static str {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("prk")) { "PRK" } else { "SPK" }
}

fn entry_subtitle(path: &Path, modified: Option<SystemTime>) -> Option<String> {
    let is_autosave =
        path.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("autosave.spk"));
    let age = modified.and_then(|m| SystemTime::now().duration_since(m).ok()).map(|d| {
        let secs = d.as_secs();
        if secs < 60 {
            "Just now".to_owned()
        } else if secs < 3600 {
            format!("{}m ago", secs / 60)
        } else if secs < 86_400 {
            format!("{}h ago", secs / 3600)
        } else {
            format!("{}d ago", secs / 86_400)
        }
    });
    match (is_autosave, age) {
        (true, Some(a)) => Some(format!("Autosave · {a}")),
        (true, None) => Some("Autosave".to_owned()),
        (false, Some(a)) => Some(a),
        (false, None) => None,
    }
}

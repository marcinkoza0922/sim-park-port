//! Top-anchored touch text editor for the Ranger Name screen so the input field stays visible
//! above the Android soft keyboard and supports full IME / backspace / swipe typing.

use park_platform::{Insets, egui};

use super::style::{
    TEXT_MUTED, apply_touch_style, draw_backdrop, modal_frame, primary_button, safe_screen_rect,
    secondary_button,
};
use crate::launch::name::NAME_LIMIT;

/// State of the touch Ranger Name input overlay.
#[derive(Debug, Default, Clone)]
pub struct TouchNameInput {
    open: bool,
    just_opened: bool,
}

impl TouchNameInput {
    pub fn open(&mut self) {
        self.open = true;
        self.just_opened = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.just_opened = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Draws the top-anchored name input bar when open; returns `true` while active.
    pub fn draw(&mut self, ctx: &egui::Context, insets: Insets, name: &mut String) -> bool {
        if !self.open {
            return false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close();
            return false;
        }
        if draw_backdrop(ctx, "touch_name_backdrop") {
            self.close();
            return false;
        }

        let safe = safe_screen_rect(ctx, insets);
        let width = (safe.width() - 24.0).clamp(280.0, 460.0);
        let mut close_now = false;

        egui::Window::new("Ranger Name")
            .id(egui::Id::unique("touch_name_editor"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .frame(modal_frame())
            .min_width(width)
            .max_width(width)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, safe.min.y + 12.0))
            .show(ctx, |ui| {
                apply_touch_style(ui);
                ui.heading("What is your name?");
                ui.label(
                    egui::RichText::new(format!("Up to {NAME_LIMIT} characters"))
                        .small()
                        .color(TEXT_MUTED),
                );
                ui.add_space(4.0);
                let resp = ui.add_sized(
                    egui::vec2(ui.available_width(), 44.0),
                    egui::TextEdit::singleline(name).char_limit(NAME_LIMIT).hint_text("Ranger"),
                );
                if self.just_opened {
                    resp.request_focus();
                    self.just_opened = false;
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    close_now = true;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if secondary_button(ui, "Clear", 96.0).clicked() {
                        name.clear();
                        resp.request_focus();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "Done", 110.0).clicked() {
                            close_now = true;
                        }
                    });
                });
            });

        if close_now {
            self.close();
        }
        self.open
    }
}

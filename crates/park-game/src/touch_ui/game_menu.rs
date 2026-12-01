//! Touch-friendly in-game Menu sheet, floating HUD pills (`☰ Menu` and `✕ Done` when a tool
//! is armed), and native-DPI modal confirmation dialogs.

use park_platform::{Insets, egui};

use super::style::{
    ACCENT, BG_CARD, BG_PANEL, BORDER_SUBTLE, HUD_BTN_H, TEXT_MUTED, TEXT_PRIMARY, TOUCH_BTN_H,
    apply_touch_style, danger_button, draw_backdrop, modal_frame, primary_button, safe_screen_rect,
    secondary_button, toggle_row,
};
use crate::ui::dialog::{Answer, Buttons};
use crate::ui::menubar::MenuCmd;

/// Snapshot of park menu toggles and state for rendering the touch Game Menu.
#[derive(Debug, Clone, Copy, Default)]
#[expect(clippy::struct_excessive_bools, reason = "independent game menu state flags")]
pub struct MenuSnapshot {
    pub paused: bool,
    pub sound_off: bool,
    pub music_off: bool,
    pub rizzo_off: bool,
    pub no_disasters: bool,
    pub elk: bool,
    pub active_tool: Option<&'static str>,
}

/// Action returned by the touch HUD or Game Menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    None,
    OpenMenu,
    CloseMenu,
    ClearTool,
    Command(MenuCmd),
}

/// Renders the unobtrusive top-centre touch HUD pills (`☰ Menu`, plus `✕ <Tool>` when a tool
/// is armed) inside the park view when no modal overlay is active.
pub fn draw_park_hud(ctx: &egui::Context, insets: Insets, snap: MenuSnapshot) -> MenuAction {
    let safe = safe_screen_rect(ctx, insets);
    let mut action = MenuAction::None;

    egui::Area::new(egui::Id::unique("touch_park_hud"))
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, safe.min.y + 6.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            apply_touch_style(ui);
            ui.horizontal(|ui| {
                let menu_btn = egui::Button::new(
                    egui::RichText::new("☰ Menu").strong().size(14.0).color(TEXT_PRIMARY),
                )
                .fill(BG_PANEL.gamma_multiply(0.9))
                .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(egui::CornerRadius::same(16))
                .min_size(egui::vec2(84.0, HUD_BTN_H));
                if ui.add(menu_btn).clicked() {
                    action = MenuAction::OpenMenu;
                }

                if let Some(tool) = snap.active_tool {
                    let pill = egui::Button::new(
                        egui::RichText::new(format!("✕ {tool}"))
                            .strong()
                            .size(14.0)
                            .color(egui::Color32::WHITE),
                    )
                    .fill(ACCENT.gamma_multiply(0.9))
                    .corner_radius(egui::CornerRadius::same(16))
                    .min_size(egui::vec2(84.0, HUD_BTN_H));
                    if ui.add(pill).clicked() {
                        action = MenuAction::ClearTool;
                    }
                }
            });
        });

    action
}

/// Renders the touch-friendly SimPark Game Menu sheet (replaces the hover-only top menu bar).
pub fn draw_game_menu(ctx: &egui::Context, insets: Insets, snap: MenuSnapshot) -> MenuAction {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return MenuAction::CloseMenu;
    }
    if draw_backdrop(ctx, "touch_game_menu_backdrop") {
        return MenuAction::CloseMenu;
    }

    let safe = safe_screen_rect(ctx, insets);
    let width = (safe.width() - 24.0).clamp(300.0, 580.0);
    let max_h = (safe.height() - 24.0).max(220.0);
    let mut action = MenuAction::None;

    egui::Window::new("SimPark Menu")
        .id(egui::Id::unique("touch_game_menu"))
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
                ui.heading("SimPark Menu");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Resume", 104.0).clicked() {
                        action = MenuAction::CloseMenu;
                    }
                });
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("touch_game_menu_scroll")
                .max_height((max_h - 74.0).max(120.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let two_col = width >= 460.0;
                    if two_col {
                        ui.columns(2, |cols| {
                            if let [left, right] = cols {
                                if let Some(cmd) = draw_park_section(left, snap) {
                                    action = MenuAction::Command(cmd);
                                }
                                if let Some(cmd) = draw_options_section(right, snap) {
                                    action = MenuAction::Command(cmd);
                                }
                            }
                        });
                    } else {
                        if let Some(cmd) = draw_park_section(ui, snap) {
                            action = MenuAction::Command(cmd);
                        }
                        ui.separator();
                        if let Some(cmd) = draw_options_section(ui, snap) {
                            action = MenuAction::Command(cmd);
                        }
                    }
                    ui.separator();
                    if let Some(cmd) = draw_disasters_section(ui, snap) {
                        action = MenuAction::Command(cmd);
                    }
                });
        });

    action
}

fn draw_park_section(ui: &mut egui::Ui, snap: MenuSnapshot) -> Option<MenuCmd> {
    ui.label(egui::RichText::new("Park").strong().color(TEXT_MUTED));
    let w = ui.available_width();
    if secondary_button(ui, "Save Park...", w).clicked() {
        return Some(MenuCmd::Save);
    }
    if secondary_button(ui, "Load Park...", w).clicked() {
        return Some(MenuCmd::Open);
    }
    if secondary_button(ui, "New Park", w).clicked() {
        return Some(MenuCmd::New);
    }
    if secondary_button(ui, "Save Screenshot (PNG)", w).clicked() {
        return Some(MenuCmd::Print);
    }
    if snap.elk && secondary_button(ui, "Export Elk Certificate", w).clicked() {
        return Some(MenuCmd::PrintCertificate);
    }
    if danger_button(ui, "Exit SimPark", w).clicked() {
        return Some(MenuCmd::Exit);
    }
    None
}

fn draw_options_section(ui: &mut egui::Ui, snap: MenuSnapshot) -> Option<MenuCmd> {
    ui.label(egui::RichText::new("Options").strong().color(TEXT_MUTED));
    let w = ui.available_width();
    if primary_button(ui, "Settings...", w).clicked() {
        return Some(MenuCmd::Settings);
    }
    let mut paused = snap.paused;
    if toggle_row(ui, "Pause Sim", &mut paused) {
        return Some(MenuCmd::Pause);
    }
    let mut sound = !snap.sound_off;
    if toggle_row(ui, "Sound Effects", &mut sound) {
        return Some(MenuCmd::SoundOff);
    }
    let mut music = !snap.music_off;
    if toggle_row(ui, "Music", &mut music) {
        return Some(MenuCmd::MusicOff);
    }
    let mut rizzo = !snap.rizzo_off;
    if toggle_row(ui, "Rizzo Hints", &mut rizzo) {
        return Some(MenuCmd::RizzoOff);
    }
    if secondary_button(ui, "About SimPark", w).clicked() {
        return Some(MenuCmd::About);
    }
    None
}

fn draw_disasters_section(ui: &mut egui::Ui, snap: MenuSnapshot) -> Option<MenuCmd> {
    ui.label(egui::RichText::new("Disasters").strong().color(TEXT_MUTED));
    let mut no_dis = snap.no_disasters;
    if toggle_row(ui, "Disable Random Disasters", &mut no_dis) {
        return Some(MenuCmd::NoDisasters);
    }
    let mut cmd = None;
    ui.horizontal_wrapped(|ui| {
        for (label, c) in [
            ("Fire", MenuCmd::Fire),
            ("Kudzu", MenuCmd::Kudzu),
            ("Garbage Dump", MenuCmd::GarbageDump),
            ("Aliens", MenuCmd::AlienInvasion),
        ] {
            if secondary_button(ui, label, 118.0).clicked() {
                cmd = Some(c);
            }
        }
    });
    cmd
}

/// Renders a modal confirmation dialog (`Ok`, `YesNo`, `YesNoCancel`) with large touch buttons.
pub fn draw_confirm_dialog(
    ctx: &egui::Context,
    insets: Insets,
    text: &str,
    buttons: Buttons,
) -> Option<Answer> {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return Some(match buttons {
            Buttons::Ok => Answer::Ok,
            Buttons::YesNo => Answer::No,
            Buttons::YesNoCancel => Answer::Cancel,
        });
    }
    draw_backdrop(ctx, "touch_confirm_backdrop");

    let safe = safe_screen_rect(ctx, insets);
    let width = (safe.width() - 32.0).clamp(260.0, 440.0);
    let mut chosen = None;
    let body = text.replace('|', "\n");

    egui::Window::new("SimPark")
        .id(egui::Id::unique("touch_confirm_dialog"))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .frame(modal_frame())
        .min_width(width)
        .max_width(width)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            apply_touch_style(ui);
            ui.label(egui::RichText::new(body).size(17.0).color(TEXT_PRIMARY));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| match buttons {
                        Buttons::Ok => {
                            if primary_button(ui, "OK", 110.0).clicked() {
                                chosen = Some(Answer::Ok);
                            }
                        }
                        Buttons::YesNo => {
                            if primary_button(ui, "Yes", 104.0).clicked() {
                                chosen = Some(Answer::Yes);
                            }
                            if secondary_button(ui, "No", 104.0).clicked() {
                                chosen = Some(Answer::No);
                            }
                        }
                        Buttons::YesNoCancel => {
                            if primary_button(ui, "Yes", 96.0).clicked() {
                                chosen = Some(Answer::Yes);
                            }
                            if secondary_button(ui, "No", 96.0).clicked() {
                                chosen = Some(Answer::No);
                            }
                            let cancel =
                                egui::Button::new(egui::RichText::new("Cancel").color(TEXT_MUTED))
                                    .fill(BG_CARD)
                                    .corner_radius(egui::CornerRadius::same(8))
                                    .min_size(egui::vec2(96.0, TOUCH_BTN_H));
                            if ui.add(cancel).clicked() {
                                chosen = Some(Answer::Cancel);
                            }
                        }
                    },
                );
            });
        });

    chosen
}

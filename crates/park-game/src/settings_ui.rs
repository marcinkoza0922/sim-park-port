//! Native-DPI `SimPark Settings` overlay window (`Options > Settings...`), drawn via
//! `park-platform`'s `egui` pass above the 8-bit framebuffer.
//!
//! In desktop mode, renders a compact centred window. In touch mode (Android or `--touch`),
//! renders a responsive, scrollable touch-styled sheet with large tap targets, UI scale presets,
//! and touch-placement options.

use park_platform::egui;
use park_sim::Command;

use crate::common::Common;
use crate::touch_ui::style::{
    ACCENT, BG_CARD, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, apply_touch_style, draw_backdrop,
    modal_frame, primary_button, safe_screen_rect, toggle_row,
};

/// Renders the `SimPark Settings` window when [`Common::settings_open`] is `true`.
///
/// Returns immediately without emitting any shapes when closed, so normal gameplay pays zero
/// GPU overlay cost. Any changed setting is applied live and persisted to `config.ini`.
pub fn draw(ui: &egui::Context, c: &mut Common) {
    if !c.settings_open {
        return;
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        c.settings_open = false;
        return;
    }

    let changed = if c.touch_mode { draw_touch(ui, c) } else { draw_desktop(ui, c) };
    if changed {
        c.save_config();
    }
}

fn draw_desktop(ui: &egui::Context, c: &mut Common) -> bool {
    let mut open = true;
    let mut close_clicked = false;
    let mut changed = false;

    egui::Window::new("SimPark Settings")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;

            changed |= draw_display_section(ui, c);
            ui.separator();
            changed |= draw_controls_section(ui, c);
            ui.separator();
            changed |= draw_audio_section(ui, c);
            ui.separator();
            changed |= draw_rizzo_section(ui, c);
            ui.separator();

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if ui.button("Close").clicked() {
                    close_clicked = true;
                }
            });
        });

    c.settings_open = open && !close_clicked;
    changed
}

fn draw_touch(ctx: &egui::Context, c: &mut Common) -> bool {
    if draw_backdrop(ctx, "touch_settings_backdrop") {
        c.settings_open = false;
        return false;
    }

    let safe = safe_screen_rect(ctx, c.safe_insets);
    let width = (safe.width() - 24.0).clamp(300.0, 560.0);
    let max_h = (safe.height() - 24.0).max(240.0);
    let mut close_clicked = false;
    let mut changed = false;

    egui::Window::new("SimPark Settings")
        .id(egui::Id::unique("touch_settings_window"))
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
                ui.heading("Settings");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Done", 104.0).clicked() {
                        close_clicked = true;
                    }
                });
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("touch_settings_scroll")
                .max_height((max_h - 74.0).max(120.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    changed |= draw_touch_display(ui, c);
                    ui.separator();
                    changed |= draw_touch_controls(ui, c);
                    ui.separator();
                    changed |= draw_touch_audio(ui, c);
                    ui.separator();
                    changed |= draw_touch_rizzo(ui, c);
                    ui.separator();
                    draw_touch_storage(ui, c);
                });
        });

    if close_clicked {
        c.settings_open = false;
    }
    changed
}

fn draw_touch_display(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new("Display").strong().color(TEXT_MUTED));

    ui.horizontal(|ui| {
        ui.label("Scaling:");
        let fit = c.options.config.scaling_fit;
        for (label, want_fit) in [("Fit Screen", true), ("Sharp Integer", false)] {
            let active = fit == want_fit;
            let btn = egui::Button::new(egui::RichText::new(label).color(TEXT_PRIMARY))
                .fill(if active { ACCENT } else { BG_CARD })
                .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(120.0, 38.0));
            if ui.add(btn).clicked() && !active {
                c.options.config.scaling_fit = want_fit;
                c.want_scaling_fit = Some(want_fit);
                changed = true;
            }
        }
    });

    let mut resizable = c.options.resizable_park_view;
    if toggle_row(ui, "Widescreen park view", &mut resizable) {
        c.options.resizable_park_view = resizable;
        c.options.config.resizable_park_view = resizable;
        changed = true;
    }

    if resizable {
        ui.horizontal_wrapped(|ui| {
            ui.label("UI Size:");
            let current = c.options.config.ui_scale;
            for (label, val) in [("Auto", 0_u8), ("1×", 1), ("2×", 2), ("3×", 3), ("4×", 4)] {
                let active = current == val;
                let btn = egui::Button::new(egui::RichText::new(label).color(TEXT_PRIMARY))
                    .fill(if active { ACCENT } else { BG_CARD })
                    .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                    .corner_radius(egui::CornerRadius::same(8))
                    .min_size(egui::vec2(54.0, 38.0));
                if ui.add(btn).clicked() && !active {
                    c.options.config.ui_scale = val;
                    changed = true;
                }
            }
        });
    }

    if !cfg!(target_os = "android") {
        let mut fullscreen = c.options.config.fullscreen.unwrap_or(false);
        if toggle_row(ui, "Fullscreen", &mut fullscreen) {
            c.options.config.fullscreen = Some(fullscreen);
            c.want_fullscreen = Some(fullscreen);
            changed = true;
        }
    }

    changed
}

fn draw_touch_controls(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new("Touch Controls").strong().color(TEXT_MUTED));
    if toggle_row(
        ui,
        "Drag to aim buildings (release to place)",
        &mut c.options.config.touch_place_on_release,
    ) {
        changed = true;
    }
    ui.label(
        egui::RichText::new(
            "Tip: Drag with 1 finger to pan (no tool) or 2 fingers anytime. Long-press controls for captions.",
        )
        .small()
        .color(TEXT_MUTED),
    );
    changed
}

fn draw_touch_audio(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new("Audio").strong().color(TEXT_MUTED));

    let mut effects_on = c.sounds.effects_on();
    if toggle_row(ui, "Sound effects", &mut effects_on) {
        c.sounds.set_effects(effects_on);
        c.options.config.sound_off = !effects_on;
        changed = true;
    }

    let mut effects_vol = c.sounds.effects_volume();
    ui.horizontal(|ui| {
        ui.label("Effects vol:");
        if ui.add(egui::Slider::new(&mut effects_vol, 0..=100).suffix("%")).changed() {
            c.sounds.set_effects_volume(effects_vol);
            c.options.config.effects_volume = effects_vol;
            changed = true;
        }
    });

    let mut music_on = c.sounds.music_on();
    if toggle_row(ui, "Background music", &mut music_on) {
        c.sounds.set_music(music_on);
        c.options.config.music_off = !music_on;
        changed = true;
    }

    let mut music_vol = c.sounds.music_volume();
    ui.horizontal(|ui| {
        ui.label("Music vol:");
        if ui.add(egui::Slider::new(&mut music_vol, 0..=100).suffix("%")).changed() {
            c.sounds.set_music_volume(music_vol);
            c.options.config.music_volume = music_vol;
            changed = true;
        }
    });

    changed
}

fn draw_touch_rizzo(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new("Rizzo").strong().color(TEXT_MUTED));

    let mut rizzo_on = c.sim.session().rizzo_on;
    if toggle_row(ui, "Rizzo hints & appearances", &mut rizzo_on) {
        c.apply(Command::SetRizzo(rizzo_on));
        c.options.config.rizzo_off = !rizzo_on;
        changed = true;
    }
    changed
}

fn draw_touch_storage(ui: &mut egui::Ui, c: &Common) {
    ui.label(egui::RichText::new("Storage").strong().color(TEXT_MUTED));
    if let Some(dir) = c.data.dir() {
        ui.label(
            egui::RichText::new(format!("Game files: {}", dir.root().display()))
                .small()
                .color(TEXT_MUTED),
        );
    }
    ui.label(
        egui::RichText::new(format!("Saves folder: {}", c.save_dir().display()))
            .small()
            .color(TEXT_MUTED),
    );
}

fn draw_display_section(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.heading("Display");

    ui.horizontal(|ui| {
        ui.label("Scaling:");
        let mut fit = c.options.config.scaling_fit;
        let r_int = ui.radio_value(&mut fit, false, "Integer (sharp pixels)");
        let r_fit = ui.radio_value(&mut fit, true, "Fit (fill window)");
        if r_int.changed() || r_fit.changed() {
            c.options.config.scaling_fit = fit;
            c.want_scaling_fit = Some(fit);
            changed = true;
        }
    });

    let mut fullscreen = c.options.config.fullscreen.unwrap_or(false);
    if ui.checkbox(&mut fullscreen, "Fullscreen").changed() {
        c.options.config.fullscreen = Some(fullscreen);
        c.want_fullscreen = Some(fullscreen);
        changed = true;
    }

    let mut resizable = c.options.resizable_park_view;
    if ui.checkbox(&mut resizable, "Resizable park view (larger than 640×480)").changed() {
        c.options.resizable_park_view = resizable;
        c.options.config.resizable_park_view = resizable;
        changed = true;
    }

    changed
}

fn draw_controls_section(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.heading("Controls");

    if ui.checkbox(&mut c.options.config.wasd_scroll, "WASD viewport scrolling").changed() {
        changed = true;
    }
    ui.small("Arrow keys always scroll");

    changed
}

fn draw_audio_section(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.heading("Audio");

    let mut effects_on = c.sounds.effects_on();
    if ui.checkbox(&mut effects_on, "Sound effects").changed() {
        c.sounds.set_effects(effects_on);
        c.options.config.sound_off = !effects_on;
        changed = true;
    }

    let mut effects_vol = c.sounds.effects_volume();
    if ui
        .add(egui::Slider::new(&mut effects_vol, 0..=100).suffix("%").text("Effects volume"))
        .changed()
    {
        c.sounds.set_effects_volume(effects_vol);
        c.options.config.effects_volume = effects_vol;
        changed = true;
    }

    let mut music_on = c.sounds.music_on();
    if ui.checkbox(&mut music_on, "Background sounds & music").changed() {
        c.sounds.set_music(music_on);
        c.options.config.music_off = !music_on;
        changed = true;
    }

    let mut music_vol = c.sounds.music_volume();
    if ui.add(egui::Slider::new(&mut music_vol, 0..=100).suffix("%").text("Music volume")).changed()
    {
        c.sounds.set_music_volume(music_vol);
        c.options.config.music_volume = music_vol;
        changed = true;
    }

    changed
}

fn draw_rizzo_section(ui: &mut egui::Ui, c: &mut Common) -> bool {
    let mut changed = false;
    ui.heading("Rizzo");

    let mut rizzo_on = c.sim.session().rizzo_on;
    if ui.checkbox(&mut rizzo_on, "Rizzo hints & appearances").changed() {
        c.apply(Command::SetRizzo(rizzo_on));
        c.options.config.rizzo_off = !rizzo_on;
        changed = true;
    }

    changed
}

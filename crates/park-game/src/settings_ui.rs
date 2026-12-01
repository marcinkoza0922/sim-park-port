//! Native-DPI `SimPark Settings` overlay window (`Options > Settings...`), drawn via
//! `park-platform`'s `egui` pass above the 8-bit framebuffer.

use park_platform::egui;
use park_sim::Command;

use crate::common::Common;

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
    if changed {
        c.save_config();
    }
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

//! The main menu (`interface.md`, Main menu): four hot labels on sprite 92. The sound system
//! is shut down here, so the menu is silent.

use park_platform::{Framebuffer, egui};

use crate::common::{Common, Setup};
use crate::input::Input;
use crate::screen::Next;
use crate::sound::id;
use crate::text::FontId;
use crate::touch_ui::style::{
    BG_PANEL, BORDER_SUBTLE, HUD_BTN_H, TEXT_PRIMARY, apply_touch_style, safe_screen_rect,
};
use crate::touch_ui::{TouchFilePicker, draw_confirm_dialog};
use crate::ui::dialog::{Buttons, Dialog};
use crate::ui::file_dialog::{FileAction, FileDialog};
use crate::ui::{Label, Rect, colour, ltrb};

const BACKGROUND: u32 = 92;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    NewPark,
    SavedPark,
    Tutorial,
    Exit,
}

/// The labels: rectangle, text, choice.
pub const LABELS: [(Rect, &str, Choice); 4] = [
    (ltrb(100, 110, 320, 260), "Start a|New Park", Choice::NewPark),
    (ltrb(365, 140, 535, 280), "Play a|Saved Park", Choice::SavedPark),
    (ltrb(170, 300, 315, 380), "Tutorial", Choice::Tutorial),
    (ltrb(365, 315, 500, 380), "Exit", Choice::Exit),
];

/// The label under (`x`, `y`).
pub fn hit(x: i32, y: i32) -> Option<Choice> {
    LABELS.iter().find(|(r, _, _)| r.contains(x, y)).map(|&(_, _, c)| c)
}

#[derive(Debug)]
pub struct MainMenu {
    dialog: Option<Dialog<()>>,
    file_dialog: Option<Box<FileDialog>>,
    touch_file_picker: Option<Box<TouchFilePicker>>,
}

impl MainMenu {
    pub fn new(c: &mut Common) -> Self {
        c.sounds.set_system(false);
        c.sounds.want_music(false);
        Self { dialog: None, file_dialog: None, touch_file_picker: None }
    }

    pub fn input(&mut self, input: Input, c: &mut Common) -> Option<Next> {
        if let Some(picker) = &mut self.file_dialog {
            match picker.input(input, c.screen(), &c.fonts, c.now) {
                FileAction::Pending => {}
                FileAction::Cancel => self.file_dialog = None,
                FileAction::Confirm(path) => {
                    self.file_dialog = None;
                    c.options.load = Some(path);
                    return Some(Next::LoadPark);
                }
            }
            return None;
        }
        if let Some(d) = &self.dialog {
            let answer = match input {
                Input::Press(x, y) => d.press(x, y, c.screen(), &c.fonts),
                Input::Char(ch) => d.typed(ch),
                _ => None,
            };
            if answer.is_some() {
                self.dialog = None;
            }
            return None;
        }
        let Input::Press(x, y) = input else { return None };
        match hit(x, y)? {
            Choice::NewPark => {
                c.sounds.play(id::MENU_CHOICE);
                c.setup = Setup::default();
                c.sounds.set_system(true);
                Some(Next::Name)
            }
            Choice::SavedPark => {
                c.sounds.play(id::MENU_CHOICE);
                if c.touch_mode {
                    self.touch_file_picker = Some(Box::new(TouchFilePicker::open(c.save_dir())));
                } else {
                    self.file_dialog = Some(Box::new(FileDialog::open(c.save_dir())));
                }
                None
            }
            Choice::Tutorial => {
                c.sounds.play(id::MENU_CHOICE);
                let path = c.ini.as_ref().and_then(|i| i.get("TUTORIAL", "path")).unwrap_or("");
                // The port doesn't launch the separate tutorial program.
                let text = format!("Cannot launch the tutorial ({path}).  Check the ini file.");
                self.dialog = Some(Dialog::new(text, Buttons::Ok, ()));
                None
            }
            Choice::Exit => {
                c.sounds.play(id::MENU_EXIT);
                Some(Next::Quit)
            }
        }
    }

    /// Shows a message over the menu (e.g. a saved park that didn't load).
    pub fn message(&mut self, text: impl Into<String>) {
        self.dialog = Some(Dialog::new(text, Buttons::Ok, ()));
    }

    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some() || self.file_dialog.is_some() || self.touch_file_picker.is_some()
    }

    pub fn has_blocking_touch_overlay(&self, c: &Common) -> bool {
        self.touch_file_picker.is_some() || (c.touch_mode && self.dialog.is_some())
    }

    pub fn dismiss_touch_overlay(&mut self, c: &Common) -> bool {
        if let Some(picker) = &mut self.touch_file_picker {
            if picker.handle_back() {
                self.touch_file_picker = None;
            }
            return true;
        }
        c.touch_mode && self.dialog.take().is_some()
    }

    pub fn overlay(&mut self, ui: &egui::Context, c: &mut Common) -> Option<Next> {
        if let Some(mut picker) = self.touch_file_picker.take() {
            match picker.draw(ui, c.safe_insets) {
                FileAction::Pending => {
                    self.touch_file_picker = Some(picker);
                    return None;
                }
                FileAction::Cancel => return None,
                FileAction::Confirm(path) => {
                    c.options.load = Some(path);
                    return Some(Next::LoadPark);
                }
            }
        }
        if c.touch_mode
            && let Some(d) = &self.dialog
        {
            if draw_confirm_dialog(ui, c.safe_insets, &d.text, d.buttons).is_some() {
                self.dialog = None;
            }
            return None;
        }
        if c.touch_mode && self.file_dialog.is_none() {
            let safe = safe_screen_rect(ui, c.safe_insets);
            egui::Area::new(egui::Id::unique("touch_main_menu_settings"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-10.0, safe.min.y + 8.0))
                .order(egui::Order::Foreground)
                .show(ui, |ui| {
                    apply_touch_style(ui);
                    let btn = egui::Button::new(
                        egui::RichText::new("Settings").strong().size(14.0).color(TEXT_PRIMARY),
                    )
                    .fill(BG_PANEL.gamma_multiply(0.9))
                    .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
                    .corner_radius(egui::CornerRadius::same(16))
                    .min_size(egui::vec2(92.0, HUD_BTN_H));
                    if ui.add(btn).clicked() {
                        c.settings_open = true;
                    }
                });
        }
        None
    }

    pub fn file_dialog(&self) -> Option<&FileDialog> {
        self.file_dialog.as_deref()
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        fb.fill(0);
        c.sprite(fb, BACKGROUND, 0, 0);
        let hover = if self.dialog_open() { None } else { hit(c.pointer.0, c.pointer.1) };
        for &(rect, text, choice) in &LABELS {
            let col = if hover == Some(choice) { colour::LAUNCH_HOT } else { colour::LAUNCH_TEXT };
            Label::centred(rect, text, FontId::D, col).draw(fb, &c.fonts);
        }
        if !c.touch_mode
            && let Some(d) = &self.dialog
        {
            d.draw(fb, &c.fonts);
        }
        if let Some(picker) = &self.file_dialog {
            picker.draw(fb, &c.fonts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_hit_areas_follow_the_spec() {
        assert_eq!(hit(212, 185), Some(Choice::NewPark));
        assert_eq!(hit(450, 200), Some(Choice::SavedPark));
        assert_eq!(hit(242, 338), Some(Choice::Tutorial));
        assert_eq!(hit(430, 347), Some(Choice::Exit));
        assert_eq!(hit(99, 185), None);
        assert_eq!(hit(320, 185), None, "right edge is exclusive");
        assert_eq!(hit(500, 379), None);
    }
}

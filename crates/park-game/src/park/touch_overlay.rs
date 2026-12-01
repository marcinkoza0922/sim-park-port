//! Park screen native-DPI touch overlays (`☰ Menu` HUD pill, Game Menu sheet, Touch Save/Open
//! picker, and touch modal confirmation dialogs) and Android Back-button handling.

use park_formats::object_table::Category;
use park_platform::egui;
use park_sim::{Command, RangerClass, Screen};

use super::menu::{Ask, FilePurpose};
use super::tools::Tool;
use super::{Overlay, ParkScreen, send};
use crate::common::Common;
use crate::save;
use crate::screen::Next;
use crate::touch_ui::{
    MenuAction, MenuSnapshot, TouchFilePicker, draw_confirm_dialog, draw_game_menu, draw_park_hud,
};
use crate::ui::dialog::{Answer, Buttons, Dialog};
use crate::ui::file_dialog::FileAction;
use crate::ui::menubar::MenuCmd;

impl ParkScreen {
    /// Whether a blocking native-DPI touch overlay (menu, file picker, or touch confirm box)
    /// is currently open on top of the park view.
    pub fn has_blocking_touch_overlay(&self, c: &Common) -> bool {
        self.touch_menu_open
            || self.touch_file_picker.is_some()
            || (c.touch_mode && self.dialog.is_some())
    }

    /// Dismisses an active touch overlay on Android Back; returns `true` if consumed.
    pub fn dismiss_touch_overlay(&mut self, c: &Common) -> bool {
        if let Some((picker, _)) = &mut self.touch_file_picker {
            if picker.handle_back() {
                self.touch_file_picker = None;
            }
            return true;
        }
        if c.touch_mode && self.dialog.take().is_some() {
            return true;
        }
        if self.touch_menu_open {
            self.touch_menu_open = false;
            return true;
        }
        false
    }

    /// Opens either the touch-friendly `egui` file picker or the classic 8-bit `FileDialog`.
    pub(super) fn open_file_picker(&mut self, purpose: FilePurpose, c: &Common) {
        if c.touch_mode {
            let picker = match purpose {
                FilePurpose::Open => TouchFilePicker::open(c.save_dir()),
                FilePurpose::Save | FilePurpose::SaveAndExit => {
                    TouchFilePicker::save(c.save_dir(), &c.sim.view().name)
                }
            };
            self.touch_file_picker = Some((picker, purpose));
        } else {
            let picker = match purpose {
                FilePurpose::Open => crate::ui::file_dialog::FileDialog::open(c.save_dir()),
                FilePurpose::Save | FilePurpose::SaveAndExit => {
                    crate::ui::file_dialog::FileDialog::save(c.save_dir(), &c.sim.view().name)
                }
            };
            self.file_dialog = Some((picker, purpose));
        }
    }

    /// Handles Android Back / Escape inside the park view.
    pub(super) fn handle_back(&mut self, c: &mut Common) {
        if self.menu.open().is_some() {
            self.menu.close();
            return;
        }
        if self.about.take().is_some() {
            let back = if self.pda.is_some() { Screen::Pda } else { Screen::ParkView };
            send(c, Command::SetScreen(back));
            return;
        }
        match &mut self.overlay {
            Overlay::Pda => {
                if let Some(mut p) = self.pda.take() {
                    p.close(c);
                    c.sounds.play(crate::pda::sound::OPEN_CLOSE);
                }
                self.overlay = Overlay::None;
                send(c, Command::SetScreen(Screen::ParkView));
                return;
            }
            Overlay::Map(m) => {
                let layers = m.layers;
                self.overlay = Overlay::None;
                send(c, Command::SetScreen(Screen::ParkView));
                send(c, Command::SetLayers(layers));
                return;
            }
            Overlay::None => {}
        }
        if self.strip.is_some() || self.tool.is_some() {
            self.close_strip();
            self.tool = None;
            return;
        }
        if c.touch_mode {
            self.kb_scroll.clear();
            self.touch_menu_open = true;
        }
    }

    /// Draws the park screen's native-DPI touch overlays (called from `Shell::overlay`).
    pub fn overlay(&mut self, ui: &egui::Context, c: &mut Common) -> Option<Next> {
        if !c.touch_mode && !self.touch_menu_open && self.touch_file_picker.is_none() {
            return None;
        }

        // 1. Touch Save / Open picker.
        if let Some((mut picker, purpose)) = self.touch_file_picker.take() {
            match picker.draw(ui, c.safe_insets) {
                FileAction::Pending => {
                    self.touch_file_picker = Some((picker, purpose));
                    return None;
                }
                FileAction::Cancel => return None,
                FileAction::Confirm(path) => return self.complete_file_action(purpose, path, c),
            }
        }

        // 2. Touch modal confirmation dialog.
        if c.touch_mode
            && let Some(d) = &self.dialog
        {
            if let Some(answer) = draw_confirm_dialog(ui, c.safe_insets, &d.text, d.buttons) {
                let purpose = d.purpose;
                self.dialog = None;
                return self.complete_dialog_answer(purpose, answer, c);
            }
            return None;
        }

        let snap = self.menu_snapshot(c);

        // 3. Touch Game Menu sheet.
        if self.touch_menu_open {
            match draw_game_menu(ui, c.safe_insets, snap) {
                MenuAction::CloseMenu => self.touch_menu_open = false,
                MenuAction::Command(cmd) => {
                    let keep_open = matches!(
                        cmd,
                        MenuCmd::Pause
                            | MenuCmd::SoundOff
                            | MenuCmd::MusicOff
                            | MenuCmd::RizzoOff
                            | MenuCmd::NoDisasters
                    );
                    if !keep_open {
                        self.touch_menu_open = false;
                    }
                    return self.menu_command(cmd, c);
                }
                MenuAction::None | MenuAction::OpenMenu | MenuAction::ClearTool => {}
            }
            return None;
        }

        // 4. Floating HUD pill bar during normal park play.
        if c.touch_mode
            && matches!(self.overlay, Overlay::None)
            && self.about.is_none()
            && !self.rizzo.appearing()
        {
            match draw_park_hud(ui, c.safe_insets, snap) {
                MenuAction::OpenMenu => {
                    self.kb_scroll.clear();
                    self.touch_menu_open = true;
                }
                MenuAction::ClearTool => {
                    self.close_strip();
                    self.tool = None;
                }
                MenuAction::None | MenuAction::CloseMenu | MenuAction::Command(_) => {}
            }
        }
        None
    }

    pub(super) fn complete_file_action(
        &mut self,
        purpose: FilePurpose,
        path: std::path::PathBuf,
        c: &mut Common,
    ) -> Option<Next> {
        match purpose {
            FilePurpose::Open => {
                c.options.load = Some(path);
                Some(Next::LoadPark)
            }
            FilePurpose::Save => {
                let text = match save::save_to(c, &path) {
                    Ok(saved) => format!("Your park was saved as {}.", saved.display()),
                    Err(_) => save::FAILED.to_owned(),
                };
                self.dialog = Some(Dialog::new(text, Buttons::Ok, Ask::Info));
                None
            }
            FilePurpose::SaveAndExit => {
                if save::save_to(c, &path).is_ok() {
                    return Some(Next::Quit);
                }
                self.dialog = Some(Dialog::new(save::FAILED, Buttons::Ok, Ask::Info));
                None
            }
        }
    }

    pub(super) fn complete_dialog_answer(
        &mut self,
        purpose: Ask,
        answer: Answer,
        c: &Common,
    ) -> Option<Next> {
        match (purpose, answer) {
            (Ask::Exit, Answer::Yes) | (Ask::SaveBeforeExit, Answer::No) => Some(Next::Quit),
            (Ask::SaveBeforeExit, Answer::Yes) => {
                self.open_file_picker(FilePurpose::SaveAndExit, c);
                None
            }
            (Ask::GiveUp, Answer::Yes) => Some(Next::Name),
            _ => None,
        }
    }

    fn menu_snapshot(&self, c: &Common) -> MenuSnapshot {
        let view = c.sim.view();
        MenuSnapshot {
            paused: view.paused,
            sound_off: !c.sounds.effects_on(),
            music_off: !c.sounds.music_on(),
            rizzo_off: !c.sim.session().rizzo_on,
            no_disasters: c.sim.no_disasters(),
            elk: view.ranger_class == RangerClass::Elk,
            active_tool: self.tool.map(tool_short_name),
        }
    }
}

fn tool_short_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Net => "Net",
        Tool::Bulldozer => "Bulldozer",
        Tool::Microphone => "Mic",
        Tool::Category(Category::Tree) => "Trees",
        Tool::Category(Category::Shrub) => "Shrubs",
        Tool::Category(Category::GrassOrFlower) => "Plants",
        Tool::Category(Category::Mammal) => "Mammals",
        Tool::Category(Category::Bird) => "Birds",
        Tool::Category(Category::ReptileOrAmphibian) => "Reptiles",
        Tool::Category(Category::PeopleStuff) => "Buildings",
    }
}

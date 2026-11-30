//! The park view's menu commands, message boxes and tool actions.

use park_formats::object_table::Category;
use park_sim::{Command, DisasterKind, Layers};

use super::tools::Tool;
use super::{Overlay, ParkScreen, reactions, send};
use crate::common::Common;
use crate::input::Input;
use crate::save;
use crate::screen::Next;
use crate::sound::id;
use crate::ui::dialog::{Answer, Buttons, Dialog};
use crate::ui::menubar::{MenuCmd, MenuModel};

/// What an open message box is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// "Are you sure you want to exit SimPark?" (first week of a new park).
    Exit,
    /// "Do you want to save your game before leaving SimPark?"
    SaveBeforeExit,
    /// "Are you sure you want to give up the current game?"
    GiveUp,
    /// A message with OK.
    Info,
}

/// The menu's view of the park state.
#[expect(clippy::struct_excessive_bools, reason = "independent check marks, as in the menu")]
pub struct Model {
    paused: bool,
    sound_off: bool,
    music_off: bool,
    /// Which disasters are in progress, in `DisasterKind::ALL` order (3E: their check marks).
    disasters: [bool; 4],
    no_disasters: bool,
}

/// The Disasters menu's item for a disaster (3E).
fn disaster(cmd: MenuCmd) -> Option<DisasterKind> {
    match cmd {
        MenuCmd::Fire => Some(DisasterKind::Fire),
        MenuCmd::Kudzu => Some(DisasterKind::Kudzu),
        MenuCmd::GarbageDump => Some(DisasterKind::GarbageDump),
        MenuCmd::AlienInvasion => Some(DisasterKind::Aliens),
        _ => None,
    }
}

impl MenuModel for Model {
    fn enabled(&self, cmd: MenuCmd) -> bool {
        matches!(
            cmd,
            MenuCmd::New
                | MenuCmd::Open
                | MenuCmd::Save
                | MenuCmd::Exit
                | MenuCmd::Pause
                | MenuCmd::SoundOff
                | MenuCmd::MusicOff
                | MenuCmd::RizzoOff
                | MenuCmd::About
                // 3E: the Disasters menu.
                | MenuCmd::Fire
                | MenuCmd::Kudzu
                | MenuCmd::GarbageDump
                | MenuCmd::AlienInvasion
                | MenuCmd::NoDisasters
        )
    }

    fn checked(&self, cmd: MenuCmd) -> bool {
        match cmd {
            MenuCmd::Pause => self.paused,
            MenuCmd::SoundOff => self.sound_off,
            MenuCmd::MusicOff => self.music_off,
            MenuCmd::NoDisasters => self.no_disasters,
            _ => disaster(cmd).is_some_and(|k| {
                let i = DisasterKind::ALL.iter().position(|&a| a == k);
                i.and_then(|i| self.disasters.get(i)).copied().unwrap_or(false)
            }),
        }
    }
}

impl Model {
    pub fn of(c: &Common) -> Self {
        Self {
            paused: c.sim.view().paused,
            sound_off: !c.sounds.effects_on(),
            music_off: !c.sounds.music_on(),
            disasters: DisasterKind::ALL.map(|k| c.sim.disaster_in_progress(k)),
            no_disasters: c.sim.no_disasters(),
        }
    }
}

impl ParkScreen {
    /// Starts the exit flow (Park > Exit, or the window being closed).
    pub fn ask_exit(&mut self, c: &Common) {
        let cal = c.sim.view().calendar;
        self.dialog = Some(if cal.year() == 0 && cal.step < 18 {
            Dialog::new("Are you sure you want to exit SimPark?", Buttons::YesNo, Ask::Exit)
        } else {
            let text = "Do you want to save your game before leaving SimPark?";
            Dialog::new(text, Buttons::YesNoCancel, Ask::SaveBeforeExit)
        });
    }

    pub(super) fn menu_command(&mut self, cmd: MenuCmd, c: &mut Common) -> Option<Next> {
        match cmd {
            MenuCmd::New => {
                let text = "Are you sure you want to give up the current game?";
                self.dialog = Some(Dialog::new(text, Buttons::YesNo, Ask::GiveUp));
            }
            MenuCmd::Open => return Some(Next::LoadPark),
            MenuCmd::Save => {
                let text = match save::save(c) {
                    Ok(path) => format!("Your park was saved as {}.", path.display()),
                    Err(_) => save::FAILED.to_owned(),
                };
                self.dialog = Some(Dialog::new(text, Buttons::Ok, Ask::Info));
            }
            MenuCmd::Exit => self.ask_exit(c),
            MenuCmd::Pause => {
                let paused = !c.sim.view().paused;
                send(c, Command::SetPaused(paused));
            }
            MenuCmd::SoundOff => c.sounds.set_effects(!c.sounds.effects_on()),
            MenuCmd::MusicOff => c.sounds.set_music(!c.sounds.music_on()),
            // 3G: toggles Rizzo; the item gets no check mark (`long-runs.md` §8).
            MenuCmd::RizzoOff => {
                let on = !c.sim.session().rizzo_on;
                send(c, Command::SetRizzo(on));
            }
            // 3E: a disaster at once (paused or not), and the No Disasters toggle.
            MenuCmd::Fire | MenuCmd::Kudzu | MenuCmd::GarbageDump | MenuCmd::AlienInvasion => {
                if let Some(kind) = disaster(cmd) {
                    send(c, Command::StartDisaster(kind));
                }
            }
            MenuCmd::NoDisasters => {
                let on = !c.sim.no_disasters();
                send(c, Command::SetNoDisasters(on));
            }
            MenuCmd::About => {
                self.about = Some(crate::pda::about::About::new(c));
                send(c, Command::SetScreen(park_sim::Screen::Other));
            }
            _ => {}
        }
        None
    }

    pub(super) fn dialog_input(&mut self, input: Input, c: &Common) -> Option<Next> {
        let d = self.dialog.as_ref()?;
        let answer = match input {
            Input::Press(x, y) => d.press(x, y, c.screen(), &c.fonts),
            Input::Char(ch) => d.typed(ch),
            Input::Move(x, y) => {
                self.menu.pointer(x, y);
                None
            }
            Input::Release(..) => None,
        }?;
        let purpose = d.purpose;
        self.dialog = None;
        match (purpose, answer) {
            (Ask::Exit, Answer::Yes) | (Ask::SaveBeforeExit, Answer::No) => Some(Next::Quit),
            (Ask::SaveBeforeExit, Answer::Yes) => {
                if save::save(c).is_ok() {
                    return Some(Next::Quit);
                }
                self.dialog = Some(Dialog::new(save::FAILED, Buttons::Ok, Ask::Info));
                None
            }
            (Ask::GiveUp, Answer::Yes) => Some(Next::Name),
            _ => None,
        }
    }

    /// The tool's action at framebuffer pixel (`x`, `y`) (`interface.md`, Cursor modes).
    pub(super) fn act(&mut self, x: i32, y: i32, c: &mut Common) {
        let Some(tool) = self.tool else { return };
        if !matches!(self.overlay, Overlay::None) {
            return;
        }
        let shown = c.sim.view().layers;
        let layers = match tool {
            Tool::Bulldozer => Layers(shown.0 & 0x0F),
            Tool::Net => Layers(shown.0 & 0x70),
            Tool::Microphone | Tool::Category(_) => shown,
        };
        let pick = c.renderer.pick(c.sim.view(), &self.camera(), x, y, layers);
        let Some(tile) = pick.tile else { return };
        let command = match tool {
            Tool::Category(cat) => {
                let Some(object_type) = self.selected_type(cat, c) else { return };
                Command::Place { object_type, tile }
            }
            Tool::Bulldozer => Command::Bulldoze { tile, target: pick.object },
            Tool::Net => {
                let Some(target) = pick.creature else { return };
                Command::Net { target }
            }
            Tool::Microphone => {
                let target = pick.creature.or(pick.object);
                if target.is_none() {
                    return;
                }
                c.sounds.play(id::TOOL);
                // 3G: what follows (Kudzu's sound, a remark, a report) comes from the sim.
                Command::Microphone { tile, target }
            }
        };
        // 3G: microphone reports and remarks go to Rizzo's voice channel.
        let events = send(c, command);
        self.rizzo.events(&events, c);
    }

    /// The selected card's type for a category tool (from the open strip, else from the
    /// category's remembered selection).
    pub(super) fn selected_type(&self, cat: Category, c: &Common) -> Option<park_sim::ObjectType> {
        if let Some(s) = self.strip.as_ref().filter(|s| s.category == cat) {
            return s.selected_card().map(|card| card.object_type);
        }
        let memory = self.memories.get(&cat).copied().unwrap_or_default();
        reactions::cards(&c.sim, cat).get(memory.selected).map(|card| card.object_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_model_checks() {
        let m = Model {
            paused: true,
            sound_off: false,
            music_off: true,
            disasters: [false, true, false, true],
            no_disasters: true,
        };
        assert!(m.checked(MenuCmd::Pause) && !m.checked(MenuCmd::SoundOff));
        assert!(m.checked(MenuCmd::MusicOff));
        assert!(
            m.enabled(MenuCmd::Exit) && m.enabled(MenuCmd::Fire) && m.enabled(MenuCmd::RizzoOff)
        );
        assert!(!m.checked(MenuCmd::Fire) && m.checked(MenuCmd::Kudzu));
        assert!(!m.checked(MenuCmd::GarbageDump) && m.checked(MenuCmd::AlienInvasion));
        assert!(m.checked(MenuCmd::NoDisasters) && !m.checked(MenuCmd::RizzoOff));
    }
}

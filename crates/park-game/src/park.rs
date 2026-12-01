//! The park view (`interface.md`, Park view layout onwards): the isometric park drawn by
//! `park-render`, the floating controls, the park map window, the PDA frame, the menu bar and
//! message boxes. The view runs a frame every 125 ms (the compass step and the sim tick) while
//! the window is active and no message box is up; the sim ticks in it unless paused. The time
//! without ticks goes to the sim's session clock (`clock.rs`).

pub mod cards;
mod clock;
pub mod compass;
mod draw;
pub mod extras;
pub mod layout;
pub mod map_window;
pub mod menu;
pub mod reactions;
mod rizzo_stall;
pub mod status;
pub mod tools;

use park_render::Camera;
use park_sim::{Command, Event, Layers, MAP_SIZE, Screen, TICK_MS};

use self::cards::{Memories, Strip};
use self::clock::SessionSync;
use self::compass::{Scroll, Zone};
use self::extras::{CheatBuffer, MailFlag};
use self::layout::ParkLayout;
use self::map_window::MapWindow;
use self::menu::{Ask, FilePurpose};
use self::tools::{COLUMN, Tool, ToolButton};
use crate::common::Common;
use crate::input::{CTRL_V, Input};
use crate::pda::Pda;
use crate::pda::about::About;
use crate::rizzo::RizzoShell;
use crate::screen::Next;
use crate::sound::id;
use crate::ui::Rect;
use crate::ui::dialog::{Buttons, Dialog};
use crate::ui::file_dialog::FileDialog;
use crate::ui::menubar::{MenuBar, MenuPress};

/// The park size in tiles.
pub const MAP: (i32, i32) = (MAP_SIZE, MAP_SIZE);

/// A window over the park view.
#[derive(Debug, Clone)]
pub enum Overlay {
    None,
    Map(MapWindow),
    Pda,
}

/// A held button in the park view with a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ToolDrag {
    tool: Tool,
    last_tile: (i32, i32),
}

#[derive(Debug)]
pub struct ParkScreen {
    pub layout: ParkLayout,
    /// The view origin tile.
    pub origin: (i32, i32),
    pub tool: Option<Tool>,
    /// The eye hid the columns.
    pub panels_hidden: bool,
    pub strip: Option<Strip>,
    memories: Memories,
    scroll: Option<Scroll>,
    drag: Option<ToolDrag>,
    pub overlay: Overlay,
    /// The open PDA (with [`Overlay::Pda`]).
    pub pda: Option<Pda>,
    /// The About box, over everything (`pda.md` §11).
    pub about: Option<About>,
    pub menu: MenuBar,
    dialog: Option<Dialog<Ask>>,
    file_dialog: Option<(FileDialog, FilePurpose)>,
    mail: MailFlag,
    calls: reactions::AmbientCalls,
    facility_sound: reactions::FacilitySound,
    cheats: CheatBuffer,
    /// When the next 125 ms frame is due.
    next_tick: u64,
    /// Shell time at the last update.
    last_update: u64,
    /// The session clock and the camera, as the sim last heard them.
    sync: SessionSync,
    /// 3G: Rizzo's peeks, appearances and voice channel.
    pub rizzo: RizzoShell,
}

impl ParkScreen {
    pub fn new(c: &mut Common) -> Self {
        let view = c.options.view_size.map_or_else(
            || c.screen(),
            |s| {
                Rect::new(
                    0,
                    0,
                    i32::try_from(s.width).unwrap_or(640),
                    i32::try_from(s.height).unwrap_or(480),
                )
            },
        );
        c.sounds.set_system(true);
        c.sounds.want_music(true);
        Self {
            layout: ParkLayout::new(view),
            origin: c.sim.view().start_origin,
            tool: None,
            panels_hidden: false,
            strip: None,
            memories: Memories::new(),
            scroll: None,
            drag: None,
            overlay: Overlay::None,
            pda: None,
            about: None,
            menu: MenuBar::default(),
            dialog: None,
            file_dialog: None,
            mail: MailFlag::new(c.now, c.mail_seen),
            calls: reactions::AmbientCalls::new(c.now, u32::try_from(c.now).unwrap_or(1)),
            facility_sound: reactions::FacilitySound::default(),
            cheats: CheatBuffer::default(),
            next_tick: c.now + u64::from(TICK_MS),
            last_update: c.now,
            sync: SessionSync::default(),
            rizzo: RizzoShell::default(),
        }
    }

    pub fn camera(&self) -> Camera {
        Camera::new(self.origin, self.layout.view)
    }

    /// The cursor the original would show: the tool's number, or `None` for the arrow
    /// (menus, windows, no tool).
    pub fn cursor(&self) -> Option<u32> {
        if self.menu.shown()
            || self.dialog.is_some()
            || self.file_dialog.is_some()
            || self.about.is_some()
            || !matches!(self.overlay, Overlay::None)
        {
            return None;
        }
        self.tool.map(Tool::cursor)
    }

    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some() || self.file_dialog.is_some()
    }

    pub fn file_dialog(&self) -> Option<&FileDialog> {
        self.file_dialog.as_ref().map(|(d, _)| d)
    }

    pub fn input(&mut self, input: Input, c: &mut Common) -> Option<Next> {
        if self.file_dialog.is_some() {
            return self.file_dialog_input(input, c);
        }
        if self.dialog.is_some() {
            return self.dialog_input(input, c);
        }
        match input {
            Input::Move(x, y) => {
                self.menu.pointer(x, y);
                self.moved(x, y, c);
                None
            }
            Input::Press(x, y) => self.press(x, y, c),
            Input::Release(x, y) => {
                self.release(c);
                if let Some(p) = &mut self.pda {
                    p.release(x, y, c);
                }
                None
            }
            // 3G: keys are ignored while Rizzo speaks.
            Input::Char(_) if self.about.is_some() || self.rizzo.appearing() => None,
            Input::Char(ch) => {
                if ch == CTRL_V {
                    let text = format!("SimPark port, version {}", env!("CARGO_PKG_VERSION"));
                    self.dialog = Some(Dialog::new(text, Buttons::Ok, Ask::Info));
                } else if let Some(word) = self.cheats.push(ch) {
                    let events = send(c, Command::Cheat(word.to_owned()));
                    self.rizzo.events(&events, c);
                }
                None
            }
        }
    }

    fn moved(&mut self, x: i32, y: i32, c: &mut Common) {
        if let Some(s) = &mut self.scroll {
            let (cx, cy) = self.layout.compass_centre();
            s.steer(x - cx, y - cy);
        }
        if let Overlay::Map(m) = &self.overlay
            && m.dragging
            && let Some(o) = m.drag_to(x, y, &self.camera(), MAP)
        {
            self.origin = o;
        }
        if let Some(p) = &mut self.pda {
            p.moved(x, y, c);
        }
        if let Some(d) = self.drag {
            let tile = self.camera().tile_at(x, y);
            if tools::repeats(d.tool, Some(d.last_tile), tile) {
                self.drag = Some(ToolDrag { last_tile: tile, ..d });
                send(c, Command::Touch);
                self.act(x, y, c);
            }
        }
    }

    fn release(&mut self, c: &mut Common) {
        if self.scroll.take().is_some() {
            c.sounds.stop_loop();
        }
        if let Overlay::Map(m) = &mut self.overlay
            && m.dragging
        {
            m.dragging = false;
            c.sounds.stop_loop();
        }
        self.drag = None;
    }

    fn press(&mut self, x: i32, y: i32, c: &mut Common) -> Option<Next> {
        // 3G: an appearance takes every press (dismissing him), a peek the ones on it.
        if self.rizzo.press(x, y) {
            return None;
        }
        let model = menu::Model::of(c);
        match self.menu.press(x, y, &c.fonts, &model) {
            MenuPress::Command(cmd) => return self.menu_command(cmd, c),
            MenuPress::Consumed => return None,
            MenuPress::NotMine => {}
        }
        if let Some(about) = &self.about {
            // Nothing behind the box reacts; only OK closes it.
            if about.press_in(x, y, c.screen()) {
                self.about = None;
                let back = if self.pda.is_some() { Screen::Pda } else { Screen::ParkView };
                send(c, Command::SetScreen(back));
            }
            return None;
        }
        let camera = self.camera();
        match &mut self.overlay {
            Overlay::Map(m) => {
                if !m.geom.panel.contains(x, y) {
                    let layers = m.layers;
                    self.overlay = Overlay::None;
                    send(c, Command::SetScreen(Screen::ParkView));
                    send(c, Command::SetLayers(layers));
                } else if let Some(i) = m.button_at(x, y) {
                    m.toggle(i);
                    m.refresh(c);
                    c.sounds.play(id::MAP_LAYER);
                } else {
                    m.dragging = true;
                    c.sounds.start_loop(id::SCROLL_LOOP);
                    if let Some(o) = m.drag_to(x, y, &camera, MAP) {
                        self.origin = o;
                    }
                }
                return None;
            }
            Overlay::Pda => {
                if self.pda.as_mut().is_none_or(|p| p.press(x, y, c)) {
                    self.pda = None;
                    self.overlay = Overlay::None;
                    send(c, Command::SetScreen(Screen::ParkView));
                }
                return None;
            }
            Overlay::None => {}
        }
        if self.layout.compass().contains(x, y) {
            let (cx, cy) = self.layout.compass_centre();
            match compass::zone(x - cx, y - cy) {
                Zone::Eye => self.toggle_panels(c),
                Zone::Ring(_) | Zone::Out => {
                    // The first step comes on the next frame.
                    self.scroll = Some(Scroll::start(x - cx, y - cy));
                    c.sounds.start_loop(id::SCROLL_LOOP);
                }
            }
            return None;
        }
        if !self.panels_hidden {
            if let Some(b) = (0..5).find(|&i| self.layout.tool(i).contains(x, y)) {
                self.tool_button(ToolButton::ALL.get(b).copied()?, c);
                return None;
            }
            for i in 0..COLUMN.len() {
                if self.layout.toggle(i).contains(x, y) {
                    toggle_layer(i, c);
                    return None;
                }
                if self.layout.category(i).contains(x, y) {
                    self.category_button(i, c);
                    return None;
                }
            }
        }
        if self.strip_press(x, y, c) {
            return None;
        }
        if self.layout.view.contains(x, y) {
            // Any press in the park view restarts Rizzo's idle time (`rizzo.md` §5.1).
            send(c, Command::Touch);
            if let Some(tool) = self.tool {
                self.drag = Some(ToolDrag { tool, last_tile: self.camera().tile_at(x, y) });
                self.act(x, y, c);
            }
        }
        None
    }

    fn toggle_panels(&mut self, c: &mut Common) {
        c.sounds.play(id::EYE);
        self.panels_hidden = !self.panels_hidden;
        if self.panels_hidden {
            self.close_strip();
            self.tool = None;
        }
    }

    fn tool_button(&mut self, button: ToolButton, c: &mut Common) {
        c.dismiss_tip = true;
        c.sounds.play(if button == ToolButton::Computer { id::PDA } else { id::TOOL });
        self.close_strip();
        let click = tools::click_tool(self.tool, button);
        self.tool = click.tool;
        if click.open_map {
            let mut m = MapWindow::new(self.layout.view, c.sim.view().layers);
            m.refresh(c);
            self.overlay = Overlay::Map(m);
            send(c, Command::SetScreen(Screen::Map));
        } else if click.open_pda {
            self.pda = Some(Pda::open(c));
            self.overlay = Overlay::Pda;
            send(c, Command::SetScreen(Screen::Pda));
        }
    }

    fn category_button(&mut self, row: usize, c: &mut Common) {
        let Some(&cat) = COLUMN.get(row) else { return };
        c.sounds.play(id::TOOL);
        c.dismiss_tip = true;
        self.close_strip();
        self.tool = tools::click_category(self.tool, cat);
        if self.tool.is_none() {
            return;
        }
        let layers = c.sim.view().layers;
        if layers.0 & cat.bit() == 0 {
            send(c, Command::SetLayers(Layers(layers.0 | cat.bit())));
        }
        let memory = self.memories.get(&cat).copied().unwrap_or_default();
        let strip =
            Strip::new(cat, reactions::cards(&c.sim, cat), self.layout.cards_per_page(), memory);
        send(c, Command::CardsShown(strip.shown_types()));
        self.strip = Some(strip);
    }

    fn close_strip(&mut self) {
        if let Some(s) = self.strip.take() {
            self.memories.insert(s.category, s.memory());
        }
    }

    /// A press on the card strip; true if it hit it.
    fn strip_press(&mut self, x: i32, y: i32, c: &mut Common) -> bool {
        let Some(strip) = &mut self.strip else { return false };
        if !self.layout.strip(strip.page_cards().len()).contains(x, y) {
            return false;
        }
        let turned = if self.layout.page_up().contains(x, y) {
            strip.turn(false)
        } else if self.layout.page_down().contains(x, y) {
            strip.turn(true)
        } else {
            let slot = (0..strip.per_page).find(|&i| self.layout.card(i).contains(x, y));
            if slot.is_some_and(|s| strip.select_slot(s)) {
                c.sounds.play(id::CARD_SELECT);
                c.dismiss_tip = true;
            }
            false
        };
        if turned {
            c.sounds.play(id::CARD_PAGE);
            let shown = strip.shown_types();
            send(c, Command::CardsShown(shown));
        }
        true
    }

    /// Whether the view's frames run: not while the window is inactive or a modal dialog is
    /// open (`clock-and-money.md`, Background and modal dialogs).
    pub fn running(&self, c: &Common) -> bool {
        c.active && self.dialog.is_none() && self.file_dialog.is_none()
    }

    pub fn update(&mut self, c: &mut Common) -> Option<Next> {
        let now = c.now;
        let elapsed = now.saturating_sub(self.last_update);
        self.last_update = now;
        if self.rizzo_update(elapsed, c) {
            return None;
        }
        if !self.running(c) {
            // Everything the frames drive stops (the date, the sim, the compass, animation,
            // the mail check, ambient calls), and the time isn't caught up: the next frame
            // comes a frame after the return. The sim's session clock gets it later.
            self.next_tick = now + u64::from(TICK_MS);
            self.sync.stalled(elapsed);
            return None;
        }
        if c.sim.view().paused {
            self.sync.stalled(elapsed);
        }
        while now >= self.next_tick {
            self.next_tick += u64::from(TICK_MS);
            if let Some(s) = &mut self.scroll {
                s.frame(&mut self.origin, MAP);
            }
            if !c.sim.view().paused {
                self.sync.resume(c);
                let events = c.tick();
                self.facility_sound.note(&events);
                // 3E: the random disasters' start sounds.
                for n in reactions::tick_sounds(&events) {
                    c.sounds.play(n);
                }
                if !events.is_empty()
                    && let Overlay::Map(m) = &mut self.overlay
                {
                    m.refresh(c);
                }
                // 3G: a peek or an appearance stops the frames until it is over.
                self.rizzo.events(&events, c);
                if self.rizzo.busy() {
                    self.next_tick = now + u64::from(TICK_MS);
                    break;
                }
            }
        }
        self.sync.view(c, self.origin, self.layout.view);
        // 3E: the fire loop while any fire burns (`hazards.md` §2).
        c.sounds.set_fire(c.sim.any_fire());
        if let Some(p) = &mut self.pda {
            p.update(c);
        }
        if let Some(a) = &mut self.about {
            a.update(now, c.fonts.line_height(crate::text::FontId::B));
        }
        // The mail check and the ambient calls run only while the park view itself is up
        // (`events.md` §5, `pda.md` §2).
        if !matches!(self.overlay, Overlay::None) || self.about.is_some() {
            return None;
        }
        if self.mail.update(now, c.sim.mailbox().len()) {
            c.sounds.play(id::NEW_MAIL);
        }
        c.mail_seen = self.mail.seen();
        let data = &c.data;
        if let Some(call) = self.calls.update(now, &c.sim, |n| data.sound(n).is_some()) {
            c.sounds.play(call);
        }
        if let Some(sound) = self.facility_sound.due(&c.sim, &self.camera()) {
            c.sounds.play(sound);
        }
        None
    }
}

/// Sends a command to the sim and plays what its events call for.
pub fn send(c: &mut Common, command: Command) -> Vec<Event> {
    let events = c.apply(command);
    for n in reactions::command_sounds(&events, &c.sim) {
        c.sounds.play(n);
    }
    events
}

/// The show/hide toggle of category row `row`.
fn toggle_layer(row: usize, c: &mut Common) {
    let Some(cat) = COLUMN.get(row) else { return };
    let layers = c.sim.view().layers;
    send(c, Command::SetLayers(Layers(layers.0 ^ cat.bit())));
}

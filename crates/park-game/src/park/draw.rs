//! Drawing the park view and its controls, and the captions under the pointer.

use park_formats::object_table::Category;
use park_platform::Framebuffer;
use park_render::Outline;

use super::cards::{self, ARROW_DOWN, ARROW_UP, ARROWS_INACTIVE, CARD_PICTURE_BASE};
use super::compass::{self, EYE_SPRITE, Zone};
use super::extras::MailFlag;
use super::tools::{CATEGORY_NAMES, COLUMN, Tool, ToolButton};
use super::{MAP, Overlay, ParkScreen, reactions, status};
use crate::common::Common;
use crate::ui::tooltip::Tip;
use crate::ui::{Rect, colour, frame};

/// Tooltip keys.
const TIP_TOOL: u32 = 100;
const TIP_CATEGORY: u32 = 200;
const TIP_TOGGLE: u32 = 300;
const TIP_LAYER: u32 = 500;
const TIP_CARD: u32 = 1000;

const COMPASS: u32 = 8;
const TOGGLE_SHOWN: u32 = 57;
const TOGGLE_HIDDEN: u32 = 87;
const CATEGORY_SHOWN: u32 = 50;
const CATEGORY_HIDDEN: u32 = 80;

impl ParkScreen {
    /// Draws a clean snapshot of the park view without menu bar, dialogs, outline or Rizzo
    /// (used by `Park > Print...` PNG export).
    pub fn draw_clean(&self, fb: &mut Framebuffer, c: &mut Common) {
        let camera = self.camera();
        c.renderer.draw(fb, c.sim.view(), &camera);
        match &self.overlay {
            Overlay::None => self.draw_controls(fb, c),
            Overlay::Map(m) => m.draw(fb, c, &camera, MAP),
            Overlay::Pda => {
                if let Some(p) = &self.pda {
                    p.draw(fb, c);
                }
            }
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &mut Common) {
        let camera = self.camera();
        c.renderer.draw(fb, c.sim.view(), &camera);
        if let Some(outline) = self.outline(c) {
            c.renderer.draw_outline(fb, &camera, outline);
        }
        match &self.overlay {
            Overlay::None => self.draw_controls(fb, c),
            Overlay::Map(m) => m.draw(fb, c, &camera, MAP),
            Overlay::Pda => {
                if let Some(p) = &self.pda {
                    p.draw(fb, c);
                }
            }
        }
        // 3G: Rizzo's peeks and appearances over the screen, under the menus.
        self.rizzo.draw(fb, c);
        if let Some(a) = &self.about {
            a.draw_centred(fb, c);
        }
        let model = super::menu::Model::of(c);
        self.menu.draw(fb, &c.fonts, &model);
        if !c.touch_mode
            && let Some(d) = &self.dialog
        {
            d.draw(fb, &c.fonts);
        }
        if let Some((picker, _)) = &self.file_dialog {
            picker.draw(fb, &c.fonts);
        }
    }

    /// The People Stuff footprint outline under the pointer.
    fn outline(&self, c: &Common) -> Option<Outline> {
        let Some(Tool::Category(Category::PeopleStuff)) = self.tool else { return None };
        if c.touch_mode && c.options.config.touch_place_on_release && !self.pan.is_previewing() {
            return None;
        }
        let (x, y) = c.pointer;
        if !matches!(self.overlay, Overlay::None)
            || self.dialog_open()
            || self.menu.shown()
            || !self.layout.view.contains(x, y)
            || self.over_control(x, y)
        {
            return None;
        }
        let t = self.selected_type(Category::PeopleStuff, c)?;
        Some(Outline {
            tile: self.camera().tile_at(x, y),
            footprint: reactions::footprint(&c.sim, t),
        })
    }

    /// Whether (`x`, `y`) is on a floating control rather than the park.
    pub(super) fn over_control(&self, x: i32, y: i32) -> bool {
        let l = &self.layout;
        if l.compass().contains(x, y) || l.panel().contains(x, y) {
            return true;
        }
        if !self.panels_hidden
            && ((0..5).any(|i| l.tool(i).contains(x, y))
                || (0..7).any(|i| l.category(i).contains(x, y) || l.toggle(i).contains(x, y)))
        {
            return true;
        }
        self.strip.as_ref().is_some_and(|s| l.strip(s.page_cards().len()).contains(x, y))
    }

    fn draw_controls(&self, fb: &mut Framebuffer, c: &Common) {
        let lay = &self.layout;
        status::draw(fb, c, lay);
        let comp = lay.compass();
        c.sprite(fb, COMPASS, comp.x, comp.y);
        if let Some(dir) = self.scroll.and_then(|s| s.dir) {
            c.sprite(fb, dir.arrow(), comp.x, comp.y);
        }
        if self.panels_hidden {
            c.sprite(fb, EYE_SPRITE, comp.x, comp.y);
        } else {
            for (i, b) in ToolButton::ALL.iter().enumerate() {
                let r = lay.tool(i);
                c.sprite(fb, b.sprite(), r.x, r.y);
                let active = c.touch_mode
                    && matches!(
                        (self.tool, b),
                        (Some(Tool::Net), ToolButton::Net)
                            | (Some(Tool::Bulldozer), ToolButton::Bulldozer)
                            | (Some(Tool::Microphone), ToolButton::Microphone)
                    );
                if active {
                    draw_active_ring(fb, r);
                }
            }
            let layers = c.sim.view().layers;
            for (i, cat) in COLUMN.iter().enumerate() {
                let shown = layers.0 & cat.bit() != 0;
                let n = u32::try_from(i).unwrap_or(0);
                let (t, b) = (lay.toggle(i), lay.category(i));
                let toggle = if shown { TOGGLE_SHOWN } else { TOGGLE_HIDDEN };
                let button = if shown { CATEGORY_SHOWN } else { CATEGORY_HIDDEN };
                c.sprite(fb, toggle, t.x, t.y);
                c.sprite(fb, button + n, b.x, b.y);
                if c.touch_mode && self.tool == Some(Tool::Category(*cat)) {
                    draw_active_ring(fb, b);
                }
            }
        }
        if let Some(strip) = &self.strip {
            let page = strip.page_cards();
            if !page.is_empty() {
                let a = lay.arrows();
                c.sprite(fb, ARROWS_INACTIVE, a.x, a.y);
            }
            if strip.can_page_up() {
                let r = lay.page_up();
                c.sprite(fb, ARROW_UP, r.x, r.y);
            }
            if strip.can_page_down() {
                let r = lay.page_down();
                c.sprite(fb, ARROW_DOWN, r.x, r.y);
            }
            for (i, card) in page.iter().enumerate() {
                let r = lay.card(i);
                c.sprite(fb, CARD_PICTURE_BASE + u32::from(card.object_type.0), r.x, r.y);
                c.sprite(fb, cards::frame_sprite(card.rating), r.x, r.y);
            }
            if let Some(slot) = strip.selected_slot() {
                let r = lay.card(slot);
                frame(fb, r, colour::MAGENTA);
                frame(fb, Rect::new(r.x + 1, r.y + 1, r.width - 2, r.height - 2), colour::MAGENTA);
            }
        }
        if self.mail.visible() {
            let (x, y) = lay.mail();
            c.sprite(fb, MailFlag::SPRITE, x, y);
        }
    }

    /// The caption of the control under (`x`, `y`).
    pub fn tip(&self, x: i32, y: i32, c: &Common) -> Option<Tip> {
        if self.dialog_open()
            || self.about.is_some()
            || self.menu.shown()
            || self.scroll.is_some()
            || self.drag.is_some()
        {
            return None;
        }
        let tip = |key: u32, anchor: Rect, text: String, above: bool| {
            Some(Tip { key, anchor, text, above })
        };
        match &self.overlay {
            Overlay::Map(map) => {
                let (index, rect, text) = map.tip(x, y)?;
                return tip(TIP_LAYER + u32::try_from(index).unwrap_or(0), rect, text, false);
            }
            Overlay::Pda => return self.pda.as_ref()?.tip(x, y, c),
            Overlay::None => {}
        }
        let lay = &self.layout;
        if !self.panels_hidden {
            for (i, b) in ToolButton::ALL.iter().enumerate() {
                if lay.tool(i).contains(x, y) {
                    return tip(
                        TIP_TOOL + u32::try_from(i).unwrap_or(0),
                        lay.tool(i),
                        b.caption().to_owned(),
                        false,
                    );
                }
            }
            let layers = c.sim.view().layers;
            for (i, cat) in COLUMN.iter().enumerate() {
                let n = u32::try_from(i).unwrap_or(0);
                if lay.toggle(i).contains(x, y) {
                    let shown = layers.0 & cat.bit() != 0;
                    let text = if shown { "Hide" } else { "Show" };
                    return tip(TIP_TOGGLE + n, lay.toggle(i), text.to_owned(), false);
                }
                if lay.category(i).contains(x, y) {
                    let name = CATEGORY_NAMES.get(i).copied().unwrap_or_default();
                    return tip(TIP_CATEGORY + n, lay.category(i), name.to_owned(), false);
                }
            }
        }
        let strip = self.strip.as_ref()?;
        let slot = (0..strip.page_cards().len()).find(|&i| lay.card(i).contains(x, y))?;
        let card = strip.page_cards().get(slot)?;
        let name = c.sim.tables().record(card.object_type).map_or("", |r| r.name.as_str());
        let key = TIP_CARD + u32::from(card.object_type.0);
        tip(key, lay.card(slot), cards::caption(name, card), false)
    }

    /// Whether a press at (`x`, `y`) would hit the compass eye (for tests and traces).
    pub fn on_eye(&self, x: i32, y: i32) -> bool {
        let (cx, cy) = self.layout.compass_centre();
        self.layout.compass().contains(x, y) && compass::zone(x - cx, y - cy) == Zone::Eye
    }
}

/// High-contrast 2 px selection frame around the active tool/category button in touch mode
/// (where no custom mouse cursor is visible).
fn draw_active_ring(fb: &mut Framebuffer, r: Rect) {
    frame(fb, r, colour::MAGENTA);
    frame(fb, Rect::new(r.x + 1, r.y + 1, r.width - 2, r.height - 2), colour::LAUNCH_HOT);
}

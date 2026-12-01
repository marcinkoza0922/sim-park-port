//! Touch finger-panning for the isometric park viewport.
//!
//! Converts accumulated screen-pixel finger deltas into clamped whole-tile camera origin steps
//! matching `park_render::Camera`'s isometric basis (+x = (+40, +21), +y = (−40, +21)), keeping
//! sub-tile remainder so dragging feels 1:1 with the finger.

use park_formats::object_table::Category;
use park_render::{HALF_TILE_H, HALF_TILE_W};
use park_sim::Command;

use super::tools::{Repeat, Tool, ToolButton};
use super::{MAP, Overlay, ParkScreen, ToolDrag, send};
use crate::common::Common;
use crate::sound::id;

/// Finger movement distance (in framebuffer pixels) before a touch becomes a pan drag instead
/// of a tap.
pub const PAN_SLOP: i32 = 10;
/// Horizontal drag distance on the card strip to turn one page.
const STRIP_SWIPE_PX: i32 = 24;

/// Active horizontal swipe gesture on the card strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripDrag {
    last_x: i32,
    swiped: bool,
    pending_slot: Option<usize>,
}

/// What happens if a 1-finger touch ends before crossing [`PAN_SLOP`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchIntent {
    /// No tool armed: always pan immediately on drag.
    PanOnly,
    /// Single-tap tool (animals, microphone): tap on release if not dragged, else pan.
    TapOrPan,
    /// Building placement (People Stuff) with release-to-place: drag moves footprint preview,
    /// release places at the final position.
    PreviewPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveTouch {
    start: (i32, i32),
    last: (i32, i32),
    intent: TouchIntent,
    dragging: bool,
}

/// Outcome of releasing an active 1-finger park touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchRelease {
    None,
    /// Execute the active tool at `(x, y)`.
    Act(i32, i32),
}

/// Tracks 1-finger and 2-finger isometric map panning state.
#[derive(Debug, Default, Clone)]
pub struct MapPan {
    rem_x: f32,
    rem_y: f32,
    active: Option<ActiveTouch>,
}

impl MapPan {
    pub fn start(&mut self, x: i32, y: i32, intent: TouchIntent) {
        self.rem_x = 0.0;
        self.rem_y = 0.0;
        self.active = Some(ActiveTouch {
            start: (x, y),
            last: (x, y),
            intent,
            dragging: intent == TouchIntent::PanOnly,
        });
    }

    pub fn cancel(&mut self) {
        self.active = None;
        self.rem_x = 0.0;
        self.rem_y = 0.0;
    }

    pub fn is_previewing(&self) -> bool {
        self.active.is_some_and(|a| a.intent == TouchIntent::PreviewPlace)
    }

    pub fn is_dragging(&self) -> bool {
        self.active.is_some_and(|a| a.dragging)
    }

    /// Updates 1-finger touch movement; returns `true` if the camera origin moved.
    pub fn moved(&mut self, x: i32, y: i32, origin: &mut (i32, i32), map: (i32, i32)) -> bool {
        let Some(mut a) = self.active else { return false };
        if a.intent == TouchIntent::PreviewPlace {
            a.last = (x, y);
            self.active = Some(a);
            return false;
        }
        if !a.dragging {
            let dx = x - a.start.0;
            let dy = y - a.start.1;
            if dx * dx + dy * dy < PAN_SLOP * PAN_SLOP {
                return false;
            }
            a.dragging = true;
            // Apply delta from the original touch-down so the map catches up smoothly.
            let step_dx = x - a.start.0;
            let step_dy = y - a.start.1;
            a.last = (x, y);
            self.active = Some(a);
            return self.apply_delta(step_dx, step_dy, origin, map);
        }
        let dx = x - a.last.0;
        let dy = y - a.last.1;
        a.last = (x, y);
        self.active = Some(a);
        self.apply_delta(dx, dy, origin, map)
    }

    /// Finishes the active 1-finger touch and returns whether a deferred tool action should fire.
    pub fn release(&mut self, x: i32, y: i32) -> TouchRelease {
        let Some(a) = self.active.take() else { return TouchRelease::None };
        self.rem_x = 0.0;
        self.rem_y = 0.0;
        match a.intent {
            TouchIntent::PanOnly => TouchRelease::None,
            TouchIntent::TapOrPan => {
                if a.dragging {
                    TouchRelease::None
                } else {
                    TouchRelease::Act(a.start.0, a.start.1)
                }
            }
            TouchIntent::PreviewPlace => TouchRelease::Act(x, y),
        }
    }

    /// Applies a finger movement delta `(dx, dy)` in framebuffer pixels (positive moves the
    /// visible map right/down with the finger). Returns `true` if `origin` changed.
    pub fn apply_delta(
        &mut self,
        dx: i32,
        dy: i32,
        origin: &mut (i32, i32),
        map: (i32, i32),
    ) -> bool {
        self.rem_x += dx as f32;
        self.rem_y += dy as f32;

        // Moving the map by (+dx, +dy) shifts the camera origin by screen delta (-dx, -dy).
        // Camera::anchor: sx = 40 * (ox - oy), sy = 21 * (ox + oy)
        // Inverse: d_ox = sy / 42 + sx / 80, d_oy = sy / 42 - sx / 80.
        let sx = -self.rem_x;
        let sy = -self.rem_y;
        let full_w = (2 * HALF_TILE_W) as f32;
        let full_h = (2 * HALF_TILE_H) as f32;
        #[expect(clippy::cast_possible_truncation, reason = "tile pan steps are small integers")]
        let want_ox = (sy / full_h + sx / full_w).round() as i32;
        #[expect(clippy::cast_possible_truncation, reason = "tile pan steps are small integers")]
        let want_oy = (sy / full_h - sx / full_w).round() as i32;

        if want_ox == 0 && want_oy == 0 {
            return false;
        }

        let new_ox = (origin.0 + want_ox).clamp(-12, map.0 - 9);
        let new_oy = (origin.1 + want_oy).clamp(-2, map.1 + 1);
        let actual_ox = new_ox - origin.0;
        let actual_oy = new_oy - origin.1;

        *origin = (new_ox, new_oy);

        // Subtract the exact screen displacement produced by the applied tile step.
        self.rem_x += (HALF_TILE_W * (actual_ox - actual_oy)) as f32;
        self.rem_y += (HALF_TILE_H * (actual_ox + actual_oy)) as f32;

        // Clamp residual when pushing into a map boundary so reversing feels immediate.
        if actual_ox != want_ox || actual_oy != want_oy {
            self.rem_x = self.rem_x.clamp(-full_w, full_w);
            self.rem_y = self.rem_y.clamp(-full_h, full_h);
        }
        actual_ox != 0 || actual_oy != 0
    }
}

impl ParkScreen {
    /// Two-finger (or direct) pan delta in framebuffer pixels.
    pub(super) fn pan_by(&mut self, dx: i32, dy: i32, c: &mut Common) {
        if !matches!(self.overlay, Overlay::None) || self.about.is_some() || self.rizzo.appearing()
        {
            return;
        }
        self.drag = None;
        self.strip_drag = None;
        if self.scroll.take().is_some() {
            c.sounds.stop_loop();
        }
        if self.pan.apply_delta(dx, dy, &mut self.origin, MAP) {
            send(c, Command::Touch);
        }
    }

    /// Aborts any in-progress 1-finger drag, tap, compass scroll, or PDA drag.
    pub(super) fn cancel_pointer(&mut self, c: &mut Common) {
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
        self.pan.cancel();
        self.strip_drag = None;
        if let Some(p) = &mut self.pda {
            p.cancel();
        }
    }

    /// Handles a press inside the park view (not on a control or overlay).
    pub(super) fn park_view_press(&mut self, x: i32, y: i32, c: &mut Common) {
        // Any press in the park view restarts Rizzo's idle time (`rizzo.md` §5.1).
        send(c, Command::Touch);
        if c.touch_mode {
            match self.tool {
                None => self.pan.start(x, y, TouchIntent::PanOnly),
                Some(Tool::Category(Category::PeopleStuff))
                    if c.options.config.touch_place_on_release =>
                {
                    self.pan.start(x, y, TouchIntent::PreviewPlace);
                }
                Some(tool) if tool.repeat() == Repeat::Never => {
                    self.pan.start(x, y, TouchIntent::TapOrPan);
                }
                Some(tool) => {
                    self.drag = Some(ToolDrag { tool, last_tile: self.camera().tile_at(x, y) });
                    self.act(x, y, c);
                }
            }
            return;
        }
        if let Some(tool) = self.tool {
            self.drag = Some(ToolDrag { tool, last_tile: self.camera().tile_at(x, y) });
            self.act(x, y, c);
        }
    }

    /// Handles a release inside the park view (finishes 1-finger tap/pan or building placement).
    pub(super) fn release_touch(&mut self, x: i32, y: i32, c: &mut Common) {
        if let TouchRelease::Act(ax, ay) = self.pan.release(x, y)
            && self.layout.view.contains(ax, ay)
            && !self.over_control(ax, ay)
        {
            self.act(ax, ay, c);
        }
        if let Some(sd) = self.strip_drag.take()
            && !sd.swiped
            && let Some(slot) = sd.pending_slot
            && let Some(strip) = &mut self.strip
            && strip.select_slot(slot)
        {
            c.sounds.play(id::CARD_SELECT);
            c.show_timed_tip = true;
        }
    }

    /// Toggles the floating tool/category columns (compass eye).
    pub(super) fn toggle_panels(&mut self, c: &mut Common) {
        c.sounds.play(id::EYE);
        self.panels_hidden = !self.panels_hidden;
        if self.panels_hidden {
            self.close_strip();
            self.tool = None;
        }
    }

    /// Closes the card strip and remembers its page and selected card for the session.
    pub(super) fn close_strip(&mut self) {
        if let Some(s) = self.strip.take() {
            self.memories.insert(s.category, s.memory());
        }
    }

    /// A press on the card strip; true if it hit it.
    pub(super) fn strip_press(&mut self, x: i32, y: i32, c: &mut Common) -> bool {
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
            if c.touch_mode {
                self.start_strip_touch(x, slot);
                return true;
            }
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

    /// Starts a touch gesture inside the card strip (horizontal swipe turns pages; tap selects).
    pub(super) fn start_strip_touch(&mut self, x: i32, slot: Option<usize>) {
        self.strip_drag = Some(StripDrag { last_x: x, swiped: false, pending_slot: slot });
    }

    /// Updates an active horizontal swipe on the card strip.
    pub(super) fn strip_drag_moved(&mut self, x: i32, c: &mut Common) {
        let Some(mut sd) = self.strip_drag else { return };
        let dx = x - sd.last_x;
        if dx.abs() >= STRIP_SWIPE_PX {
            sd.swiped = true;
            sd.last_x = x;
            if let Some(strip) = &mut self.strip
                && strip.turn(dx < 0)
            {
                c.sounds.play(id::CARD_PAGE);
                let shown = strip.shown_types();
                send(c, Command::CardsShown(shown));
            }
        }
        self.strip_drag = Some(sd);
    }

    /// In touch mode, tapping the already-active Net, Bulldozer, or Microphone button toggles it
    /// off so the player can return to 1-finger map panning without a mouse cursor.
    pub(super) fn toggle_off_active_tool(&mut self, button: ToolButton, c: &Common) -> bool {
        if !c.touch_mode {
            return false;
        }
        let matches = matches!(
            (self.tool, button),
            (Some(Tool::Net), ToolButton::Net)
                | (Some(Tool::Bulldozer), ToolButton::Bulldozer)
                | (Some(Tool::Microphone), ToolButton::Microphone)
        );
        if matches {
            self.tool = None;
        }
        matches
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: (i32, i32) = (128, 128);

    #[test]
    fn finger_drag_right_and_down_moves_origin_one_to_one() {
        let mut pan = MapPan::default();
        let mut origin = (50, 50);
        // Dragging finger right by 80 px moves origin (-1, +1) (map shifts +80 px right).
        assert!(pan.apply_delta(80, 0, &mut origin, MAP));
        assert_eq!(origin, (49, 51));
        // Dragging finger down by 42 px moves origin (-1, -1) (map shifts +42 px down).
        assert!(pan.apply_delta(0, 42, &mut origin, MAP));
        assert_eq!(origin, (48, 50));
        // Small sub-tile drags accumulate until crossing a tile step.
        assert!(!pan.apply_delta(-15, 0, &mut origin, MAP));
        assert!(!pan.apply_delta(-15, 0, &mut origin, MAP));
        assert!(pan.apply_delta(-50, 0, &mut origin, MAP));
        assert_eq!(origin, (49, 49));
    }

    #[test]
    fn pan_clamps_to_map_bounds() {
        let mut pan = MapPan::default();
        let mut origin = (-11, 0);
        pan.apply_delta(400, 400, &mut origin, MAP);
        assert_eq!(origin, (-12, -2));
        let mut far = (118, 128);
        pan.apply_delta(-400, -400, &mut far, MAP);
        assert_eq!(far, (119, 129));
    }

    #[test]
    fn tap_or_pan_distinguishes_tap_from_drag() {
        let mut pan = MapPan::default();
        let mut origin = (40, 40);
        pan.start(200, 200, TouchIntent::TapOrPan);
        assert!(!pan.moved(204, 203, &mut origin, MAP));
        assert_eq!(pan.release(204, 203), TouchRelease::Act(200, 200));

        pan.start(200, 200, TouchIntent::TapOrPan);
        assert!(pan.moved(280, 200, &mut origin, MAP));
        assert_eq!(origin, (39, 41));
        assert_eq!(pan.release(280, 200), TouchRelease::None);
    }
}

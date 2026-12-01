//! Multi-touch gesture router translating raw platform [`Event::Touch`] contacts into
//! single-finger pointer events and two-finger pan deltas.
//!
//! When a second finger touches the screen while a first finger is down, [`TouchRouter`] emits
//! [`Input::CancelPointer`] before entering two-finger pan mode so in-progress taps or tool
//! strokes are cleanly aborted rather than firing accidentally.

use park_platform::{Point, TouchPhase};

use crate::input::Input;

#[derive(Debug, Default, Clone)]
pub struct TouchRouter {
    contacts: Vec<(u64, Point)>,
    two_finger_pan: bool,
    last_mid: Option<(i32, i32)>,
}

impl TouchRouter {
    pub fn reset(&mut self) {
        self.contacts.clear();
        self.two_finger_pan = false;
        self.last_mid = None;
    }

    pub fn is_panning(&self) -> bool {
        self.two_finger_pan
    }

    /// Processes one platform touch event and returns the resulting shell [`Input`]s.
    pub fn handle(&mut self, id: u64, phase: TouchPhase, pos: Point) -> Vec<Input> {
        match phase {
            TouchPhase::Started => self.started(id, pos),
            TouchPhase::Moved => self.moved(id, pos),
            TouchPhase::Ended | TouchPhase::Cancelled => self.ended(id, pos),
        }
    }

    fn started(&mut self, id: u64, pos: Point) -> Vec<Input> {
        if let Some((_, p)) = self.contacts.iter_mut().find(|(cid, _)| *cid == id) {
            *p = pos;
        } else {
            self.contacts.push((id, pos));
        }

        if self.contacts.len() >= 2 {
            let mut out = Vec::new();
            if !self.two_finger_pan {
                self.two_finger_pan = true;
                out.push(Input::CancelPointer);
            }
            self.last_mid = self.midpoint();
            return out;
        }

        if self.two_finger_pan {
            return Vec::new();
        }
        vec![Input::Move(pos.x, pos.y), Input::Press(pos.x, pos.y)]
    }

    fn moved(&mut self, id: u64, pos: Point) -> Vec<Input> {
        let Some((_, p)) = self.contacts.iter_mut().find(|(cid, _)| *cid == id) else {
            return Vec::new();
        };
        *p = pos;

        if self.two_finger_pan {
            if self.contacts.len() >= 2
                && let Some(mid) = self.midpoint()
            {
                let prev = self.last_mid.replace(mid);
                if let Some(prev) = prev {
                    let (dx, dy) = (mid.0 - prev.0, mid.1 - prev.1);
                    if dx != 0 || dy != 0 {
                        return vec![Input::Pan { dx, dy }];
                    }
                }
            }
            return Vec::new();
        }

        vec![Input::Move(pos.x, pos.y)]
    }

    fn ended(&mut self, id: u64, pos: Point) -> Vec<Input> {
        self.contacts.retain(|(cid, _)| *cid != id);
        if self.two_finger_pan {
            if self.contacts.is_empty() {
                self.two_finger_pan = false;
                self.last_mid = None;
            } else {
                self.last_mid = self.midpoint();
            }
            return Vec::new();
        }
        vec![Input::Release(pos.x, pos.y)]
    }

    fn midpoint(&self) -> Option<(i32, i32)> {
        let [(_, a), (_, b), ..] = self.contacts.as_slice() else { return None };
        Some((i32::midpoint(a.x, b.x), i32::midpoint(a.y, b.y)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_finger_maps_to_move_press_release() {
        let mut r = TouchRouter::default();
        assert_eq!(
            r.handle(1, TouchPhase::Started, Point::new(10, 20)),
            [Input::Move(10, 20), Input::Press(10, 20)]
        );
        assert_eq!(r.handle(1, TouchPhase::Moved, Point::new(15, 25)), [Input::Move(15, 25)]);
        assert_eq!(r.handle(1, TouchPhase::Ended, Point::new(15, 25)), [Input::Release(15, 25)]);
        assert!(!r.is_panning());
    }

    #[test]
    fn two_finger_drag_cancels_pointer_and_emits_pan_deltas() {
        let mut r = TouchRouter::default();
        assert_eq!(
            r.handle(1, TouchPhase::Started, Point::new(100, 100)),
            [Input::Move(100, 100), Input::Press(100, 100)]
        );
        assert_eq!(r.handle(2, TouchPhase::Started, Point::new(200, 100)), [Input::CancelPointer]);
        assert!(r.is_panning());
        // Midpoint moves from (150, 100) to (170, 120).
        assert_eq!(
            r.handle(1, TouchPhase::Moved, Point::new(140, 140)),
            [Input::Pan { dx: 20, dy: 20 }]
        );
        // Lifting one finger does not emit Release or re-trigger tap.
        assert_eq!(r.handle(2, TouchPhase::Ended, Point::new(200, 100)), []);
        assert!(r.is_panning());
        assert_eq!(r.handle(1, TouchPhase::Moved, Point::new(150, 150)), []);
        // Lifting the last finger exits pan mode cleanly without a stray Release.
        assert_eq!(r.handle(1, TouchPhase::Ended, Point::new(150, 150)), []);
        assert!(!r.is_panning());
    }
}

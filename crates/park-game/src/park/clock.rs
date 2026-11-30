//! What the park view tells the sim's session besides player commands
//! (`docs/design/sim.md`, Wave 3 contract): wall time that passed with the park open but no
//! ticks (`Command::Elapsed`, one per stretch, sent when ticks resume) and the camera
//! (`Command::SetViewRect`, when it changes).

use park_sim::{Command, ViewRect};

use crate::common::Common;
use crate::ui::Rect;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionSync {
    /// Wall time since the last tick that no tick covered (paused, window inactive, a
    /// message box).
    stalled_ms: u64,
    /// The camera last sent.
    view: Option<ViewRect>,
}

impl SessionSync {
    /// Wall time passed without ticks.
    pub fn stalled(&mut self, ms: u64) {
        self.stalled_ms = self.stalled_ms.saturating_add(ms);
    }

    /// Before a tick: the stretch without ticks is over, report it.
    pub fn resume(&mut self, c: &mut Common) {
        if self.stalled_ms > 0 {
            let ms = u32::try_from(std::mem::take(&mut self.stalled_ms)).unwrap_or(u32::MAX);
            c.apply(Command::Elapsed { ms });
        }
    }

    /// Sends the camera if it changed.
    pub fn view(&mut self, c: &mut Common, origin: (i32, i32), view: Rect) {
        let rect = ViewRect {
            origin,
            width: u32::try_from(view.width).unwrap_or(0),
            height: u32::try_from(view.height).unwrap_or(0),
        };
        if self.view != Some(rect) {
            self.view = Some(rect);
            c.apply(Command::SetViewRect(rect));
        }
    }
}

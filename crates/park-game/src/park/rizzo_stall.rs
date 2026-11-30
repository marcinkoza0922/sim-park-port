//! 3G: the park view while Rizzo is on screen (`rizzo.md` §12): its frames stop, and the
//! stall goes to the sim's session clock before the sim hears how the peek or appearance
//! ended.

use park_sim::TICK_MS;

use super::{Overlay, ParkScreen, send};
use crate::common::Common;

impl ParkScreen {
    /// 3G: Rizzo's update. While a peek or an appearance is on screen the frames stop and
    /// the time goes to the session clock (`rizzo.md` §12); when it ends the sim hears the
    /// time first, then how it ended. True while the frames are held.
    pub(super) fn rizzo_update(&mut self, elapsed: u64, c: &mut Common) -> bool {
        let overlay = !matches!(self.overlay, Overlay::None) || self.about.is_some();
        self.rizzo.view(self.origin, overlay);
        let held = self.rizzo.busy();
        let answers = self.rizzo.update(c);
        if !held {
            return false;
        }
        self.sync.stalled(elapsed);
        // No catch-up: the next frame is a frame after the stall ends.
        self.next_tick = c.now + u64::from(TICK_MS);
        for answer in answers {
            self.sync.resume(c);
            let events = send(c, answer);
            self.rizzo.events(&events, c);
        }
        true
    }
}

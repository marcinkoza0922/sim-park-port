//! Frame pacing: how many logical ticks to run for each displayed frame.
//!
//! The display refreshes at whatever rate it has (vsync); the game advances in fixed logical
//! ticks so the simulation stays deterministic. [`FramePacer`] converts elapsed real time into
//! a whole number of ticks, carrying the remainder to the next frame.

use std::time::Duration;

/// How the game's `update` is scheduled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pacing {
    /// A fixed number of logical ticks per second, independent of the display rate.
    Fixed { ticks_per_second: f64 },
    /// Exactly one tick per displayed frame (menus, tools, animation previews).
    PerFrame,
}

impl Pacing {
    pub const fn fixed(ticks_per_second: f64) -> Self {
        Self::Fixed { ticks_per_second }
    }

    /// Length of one tick, or `None` for [`Pacing::PerFrame`] or a non-positive rate.
    pub fn tick_length(self) -> Option<Duration> {
        match self {
            Self::Fixed { ticks_per_second } if ticks_per_second > 0.0 => {
                Duration::try_from_secs_f64(1.0 / ticks_per_second).ok().filter(|d| !d.is_zero())
            }
            Self::Fixed { .. } | Self::PerFrame => None,
        }
    }
}

impl Default for Pacing {
    fn default() -> Self {
        Self::fixed(60.0)
    }
}

/// Accumulates real time and hands out ticks.
#[derive(Debug, Clone)]
pub struct FramePacer {
    pacing: Pacing,
    max_ticks_per_frame: u32,
    accumulated: Duration,
}

impl FramePacer {
    /// `max_ticks_per_frame` bounds catch-up after a stall (at least 1): excess time is
    /// dropped, so the game slows down rather than freezing to catch up.
    pub fn new(pacing: Pacing, max_ticks_per_frame: u32) -> Self {
        Self {
            pacing,
            max_ticks_per_frame: max_ticks_per_frame.max(1),
            accumulated: Duration::ZERO,
        }
    }

    pub fn pacing(&self) -> Pacing {
        self.pacing
    }

    /// Changes the tick rate (e.g. the game's speed setting), keeping accumulated time.
    pub fn set_pacing(&mut self, pacing: Pacing) {
        self.pacing = pacing;
    }

    /// Forgets accumulated time, e.g. after the app was suspended.
    pub fn reset(&mut self) {
        self.accumulated = Duration::ZERO;
    }

    /// Advances by `elapsed` real time and returns the number of ticks to run now.
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        let Some(tick) = self.pacing.tick_length() else {
            self.accumulated = Duration::ZERO;
            return u32::from(matches!(self.pacing, Pacing::PerFrame));
        };
        self.accumulated = self.accumulated.saturating_add(elapsed);
        let due = self.accumulated.as_nanos() / tick.as_nanos();
        let ticks = u32::try_from(due).unwrap_or(u32::MAX).min(self.max_ticks_per_frame);
        if u128::from(ticks) < due {
            // Stalled: drop the backlog, keep the phase.
            self.accumulated = Duration::from_nanos(
                u64::try_from(self.accumulated.as_nanos() % tick.as_nanos()).unwrap_or(0),
            );
        } else {
            self.accumulated -= tick * ticks;
        }
        ticks
    }

    /// How far into the next tick the accumulated time is, from 0 up to (not including) 1.
    pub fn alpha(&self) -> f64 {
        self.pacing.tick_length().map_or(0.0, |t| self.accumulated.as_secs_f64() / t.as_secs_f64())
    }

    /// Time remaining until the next logical tick is due under [`Pacing::Fixed`], or `None`
    /// for [`Pacing::PerFrame`] or a non-positive (paused) tick rate.
    ///
    /// Returns [`Duration::ZERO`] if enough time has already accumulated for a tick (for
    /// example right after switching to a faster tick rate).
    pub fn next_tick_in(&self) -> Option<Duration> {
        let tick = self.pacing.tick_length()?;
        Some(tick.saturating_sub(self.accumulated))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_60: Duration = Duration::from_nanos(16_666_667);

    #[test]
    fn one_tick_per_frame_at_matching_rates() {
        let mut pacer = FramePacer::new(Pacing::fixed(60.0), 4);
        let ticks: u32 = (0..600).map(|_| pacer.advance(FRAME_60)).sum();
        assert!((599..=600).contains(&ticks), "{ticks}");
    }

    #[test]
    fn slower_tick_rate_skips_frames() {
        let mut pacer = FramePacer::new(Pacing::fixed(20.0), 4);
        let ticks: Vec<u32> = (0..9).map(|_| pacer.advance(FRAME_60)).collect();
        assert_eq!(ticks.iter().sum::<u32>(), 3);
        assert!(ticks.iter().all(|&t| t <= 1));
    }

    #[test]
    fn faster_tick_rate_runs_several_per_frame() {
        let mut pacer = FramePacer::new(Pacing::fixed(240.0), 8);
        let ticks: u32 = (0..60).map(|_| pacer.advance(FRAME_60)).sum();
        assert!((239..=240).contains(&ticks), "{ticks}");
    }

    #[test]
    fn stall_is_capped_and_backlog_dropped() {
        let mut pacer = FramePacer::new(Pacing::fixed(10.0), 3);
        assert_eq!(pacer.advance(Duration::from_millis(1_050)), 3);
        assert!((pacer.alpha() - 0.5).abs() < 1e-6, "{}", pacer.alpha());
        assert_eq!(pacer.advance(Duration::from_millis(50)), 1);
    }

    #[test]
    fn per_frame_and_changes() {
        let mut pacer = FramePacer::new(Pacing::PerFrame, 4);
        assert_eq!(pacer.advance(Duration::ZERO), 1);
        assert_eq!(pacer.advance(Duration::from_secs(5)), 1);
        pacer.set_pacing(Pacing::fixed(1.0));
        assert_eq!(pacer.advance(Duration::from_millis(999)), 0);
        assert_eq!(pacer.advance(Duration::from_millis(1)), 1);
        pacer.set_pacing(Pacing::fixed(0.0));
        assert_eq!(pacer.advance(Duration::from_secs(1)), 0);
        pacer.reset();
        assert!(pacer.alpha().abs() < f64::EPSILON);
    }

    #[test]
    fn next_tick_in_tracks_remaining_time_and_non_fixed_modes() {
        let mut pacer = FramePacer::new(Pacing::fixed(10.0), 4);
        assert_eq!(pacer.next_tick_in(), Some(Duration::from_millis(100)));

        assert_eq!(pacer.advance(Duration::from_millis(35)), 0);
        assert_eq!(pacer.next_tick_in(), Some(Duration::from_millis(65)));

        assert_eq!(pacer.advance(Duration::from_millis(65)), 1);
        assert_eq!(pacer.next_tick_in(), Some(Duration::from_millis(100)));

        // Speeding up past accumulated remainder makes a tick immediately due (Duration::ZERO).
        assert_eq!(pacer.advance(Duration::from_millis(45)), 0);
        pacer.set_pacing(Pacing::fixed(50.0)); // 20 ms tick
        assert_eq!(pacer.next_tick_in(), Some(Duration::ZERO));

        // Resetting clears the backlog.
        pacer.reset();
        assert_eq!(pacer.next_tick_in(), Some(Duration::from_millis(20)));

        // Paused (0 Hz) and PerFrame have no fixed deadline.
        pacer.set_pacing(Pacing::fixed(0.0));
        assert_eq!(pacer.next_tick_in(), None);
        pacer.set_pacing(Pacing::fixed(-5.0));
        assert_eq!(pacer.next_tick_in(), None);
        pacer.set_pacing(Pacing::PerFrame);
        assert_eq!(pacer.next_tick_in(), None);
    }
}

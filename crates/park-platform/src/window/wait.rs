//! Event-loop wait policy for `window.rs`: avoids spinning at 100% CPU when vsync is off
//! by scheduling [`winit::event_loop::ControlFlow::WaitUntil`] on the next fixed tick.

use std::time::Instant;

use crate::pacing::{FramePacer, Pacing};

/// What the event loop should do in `about_to_wait`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WaitAction {
    /// No surface or paused without pending input: sleep until an OS event arrives.
    Idle,
    /// Request a redraw immediately (vsync, `PerFrame`, due tick, or pending visual change).
    RedrawNow,
    /// Sleep until the next fixed tick without spinning the CPU.
    WaitUntil(Instant),
}

pub(super) fn next_wait_action(
    vsync: bool,
    has_surface: bool,
    redraw_pending: bool,
    pacer: &FramePacer,
    last_frame: Option<Instant>,
    now: Instant,
) -> WaitAction {
    if !has_surface {
        return WaitAction::Idle;
    }
    if vsync || redraw_pending || matches!(pacer.pacing(), Pacing::PerFrame) {
        return WaitAction::RedrawNow;
    }
    let Some(wait) = pacer.next_tick_in() else {
        return WaitAction::Idle;
    };
    let Some(last) = last_frame else {
        return WaitAction::RedrawNow;
    };
    match last.checked_add(wait) {
        Some(deadline) if deadline > now => WaitAction::WaitUntil(deadline),
        _ => WaitAction::RedrawNow,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn wait_action_uses_wait_until_without_vsync() {
        let t0 = Instant::now();
        let mut pacer = FramePacer::new(Pacing::fixed(20.0), 4); // 50 ms tick
        assert_eq!(next_wait_action(true, false, false, &pacer, Some(t0), t0), WaitAction::Idle);
        assert_eq!(
            next_wait_action(true, true, false, &pacer, Some(t0), t0),
            WaitAction::RedrawNow
        );

        // No vsync, fixed pacing: sleep until t0 + 50 ms when now is t0 + 10 ms.
        let now = t0 + Duration::from_millis(10);
        assert_eq!(
            next_wait_action(false, true, false, &pacer, Some(t0), now),
            WaitAction::WaitUntil(t0 + Duration::from_millis(50))
        );

        // Pending redraw overrides WaitUntil.
        assert_eq!(
            next_wait_action(false, true, true, &pacer, Some(t0), now),
            WaitAction::RedrawNow
        );

        // Once the deadline passes, redraw immediately.
        let past = t0 + Duration::from_millis(50);
        assert_eq!(
            next_wait_action(false, true, false, &pacer, Some(t0), past),
            WaitAction::RedrawNow
        );

        // First frame (no last_frame yet) redraws immediately.
        assert_eq!(next_wait_action(false, true, false, &pacer, None, t0), WaitAction::RedrawNow);

        // Paused fixed rate sleeps passively; PerFrame redraws continuously.
        pacer.set_pacing(Pacing::fixed(0.0));
        assert_eq!(next_wait_action(false, true, false, &pacer, Some(t0), now), WaitAction::Idle);
        pacer.set_pacing(Pacing::PerFrame);
        assert_eq!(
            next_wait_action(false, true, false, &pacer, Some(t0), now),
            WaitAction::RedrawNow
        );
    }
}

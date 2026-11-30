//! The appearance scheduler (`rizzo.md` §1): the interval *k*, the counter *c*, and the try
//! state machine with its peeks and retries on the session clock.
//!
//! A peek is an event for the shell, which plays it (stalling the clock) and answers with
//! `Command::RizzoPeekEnded`. The sim doesn't wait for the answer: a peek counts as ignored
//! when it is shown, and a click turns the waiting try into an appearance. So a sim that
//! nobody answers (`sim-harness`, an unattended game) sees every peek ignored, as the
//! original does when nobody clicks.

use crate::command::{AppearanceSide, Event};
use crate::evaluation::{Evaluation, RizzoTry};
use crate::place::HINT_AFTER;
use crate::session::Screen;
use crate::state::World;

use super::appearance;
use super::usage::Usage;

/// Peeks in a try before it gives up.
pub const TRIES: u32 = 6;
/// From the start of a pass that peeked (or failed to) to the next try.
pub const RETRY_MS: u64 = 6_000;
/// *k* after an appearance, and its ceiling after ignored tries.
pub const INTERVAL_AFTER_APPEARANCE: u32 = 2;
pub const INTERVAL_MAX: u32 = 5;
/// The first peek call clip (1000–1004).
pub const CALL_BASE: u32 = 1000;

/// Whether a terrain hint is pending: three refused placements in a row since it was last
/// cleared (`rizzo.md` §1). The core forces evaluations with it only while Rizzo is on.
pub fn hint_pending(world: &World<'_>) -> bool {
    world.state.hint.count >= HINT_AFTER
}

/// The `Schedule` stage: *c* counts, and an appearance starts when it is due (or a terrain
/// hint is pending), Rizzo is on and no try is under way. Starting restarts the idle timer
/// and clears the terrain hint.
pub fn schedule(world: &mut World<'_>, eval: &mut Evaluation) {
    let r = &mut eval.rizzo;
    r.counter = r.counter.wrapping_add(1);
    let due = r.counter.is_multiple_of(r.interval.max(1)) || hint_pending(world);
    if due && world.state.session.rizzo_on && r.try_state == RizzoTry::Idle {
        r.counter = 0;
        r.try_state = RizzoTry::Peeking;
        r.tries = 0;
        let s = &mut world.state.session;
        s.idle_since_ms = s.ms;
        world.clear_terrain_hint();
    }
}

/// The `Pass` stage for every state but `Appearing` (the caller builds the appearance).
/// Returns whether a peek was shown on this pass; `side` gets its appearance side.
pub fn pass(world: &mut World<'_>, eval: &mut Evaluation, side: &mut AppearanceSide) -> bool {
    let now = world.state.session.ms;
    let r = &mut eval.rizzo;
    if let RizzoTry::Waiting { retry_at_ms } = r.try_state {
        if now <= retry_at_ms {
            return false;
        }
        if r.tries < TRIES {
            r.try_state = RizzoTry::Peeking;
        } else {
            r.interval = (r.interval + 1).min(INTERVAL_MAX);
            r.try_state = RizzoTry::Idle;
            return false;
        }
    }
    if r.try_state != RizzoTry::Peeking {
        return false;
    }
    // Counted as ignored now; a click reported by the shell makes it an appearance.
    r.tries += 1;
    r.try_state = RizzoTry::Waiting { retry_at_ms: now + RETRY_MS };
    if world.state.session.screen != Screen::ParkView {
        return false;
    }
    let video = world.state.rng.below(3);
    let call = CALL_BASE + world.state.rng.below(5);
    *side = if video == 1 { AppearanceSide::Bottom } else { AppearanceSide::Left };
    world.emit(Event::RizzoPeek { video: u8::try_from(video).unwrap_or(0), call });
    true
}

/// The shell says the peek shown at the last pass was clicked.
pub fn clicked(eval: &mut Evaluation) {
    let r = &mut eval.rizzo;
    if matches!(r.try_state, RizzoTry::Waiting { .. }) {
        r.tries = 0;
        r.try_state = RizzoTry::Appearing;
    }
}

/// The `Appearing` state on a pass: *k* ← 2, the appearance is built (the caller emits it),
/// the idle timer restarts and the try ends. Building it is the end of the appearance as far
/// as the sim is concerned (the shell plays it while no ticks run), so the terrain hint is
/// cleared here too; `RizzoDone` clears it again.
pub fn appear(
    world: &mut World<'_>,
    eval: &mut Evaluation,
    usage: &mut Usage,
    terrain_mode: bool,
    side: AppearanceSide,
) -> Option<crate::Appearance> {
    eval.rizzo.interval = INTERVAL_AFTER_APPEARANCE;
    let appearance = appearance::build(world, eval, usage, terrain_mode, side);
    let s = &mut world.state.session;
    s.idle_since_ms = s.ms;
    world.clear_terrain_hint();
    eval.rizzo.try_state = RizzoTry::Idle;
    appearance
}

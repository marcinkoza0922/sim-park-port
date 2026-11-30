//! The evaluation clock (`events.md` §1, `rizzo.md` §1) and the state the events (3D) and
//! Rizzo (3G) subsystems share through it: the census, the event sources with their mail and
//! Rizzo ratings, and Rizzo's scheduler state. All of it is session state.
//!
//! Each running tick ends with the evaluation test ([`test`]): an evaluation is made when the
//! session clock reaches [`Evaluation::next_ms`], or on every running pass while a terrain
//! hint is pending and Rizzo is on. An evaluation runs the subsystems' [`Stage`]s in order:
//! `Census` (only if a tick ran since the last census), `Rate`, `Schedule`, then `Mail` unless
//! a Rizzo try was already under way. After the test, on every running pass, Rizzo's try is
//! forced idle while a fire burns or Rizzo is off, and the `Pass` stage runs.

mod sources;

pub use sources::{Source, Sources};

use crate::object::ObjectType;
use crate::place::HINT_AFTER;
use crate::save::Writer;
use crate::state::World;
use crate::subsystem::Subsystem;

/// Time between evaluations, from each evaluation's own time.
pub const EVALUATION_MS: u64 = 120_000;

/// A step of an evaluation, or of every running pass, as [`Subsystem::evaluate`] sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// Bring [`Evaluation::census`] up to date and add to the running totals. Only called
    /// when a tick ran since the last census (`events.md` §2: lazy).
    Census,
    /// Every source sets its mail and Rizzo ratings.
    Rate,
    /// Rizzo's counter and the start of an appearance (`rizzo.md` §1).
    Schedule,
    /// The mail step over [`Sources::order`] (`events.md` §3). Skipped while a Rizzo try that
    /// began at an earlier evaluation is under way.
    Mail,
    /// Every running pass, after the evaluation test: Rizzo's try state machine.
    Pass,
    /// After a subsystem set [`Evaluation::rerate_requested`] (RIZME, `rizzo.md` §11): the
    /// census (if stale) and `Rate` have just run; build the appearance.
    Rerated,
}

/// The census of one evaluation (`events.md` §2), filled by the events subsystem in the
/// `Census` stage. All counts are live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Census {
    /// *N*: counted species (natural types present that are available or trees).
    pub species: u32,
    /// *n*<sub>T</sub>, *n*<sub>S</sub>, *n*<sub>F</sub>, *n*<sub>M</sub>, *n*<sub>B</sub>,
    /// *n*<sub>R</sub>.
    pub trees: u32,
    pub shrubs: u32,
    pub flowers: u32,
    pub mammals: u32,
    pub birds: u32,
    pub reptiles: u32,
    /// *G*, *F*, *P*: counted species rated good, fair, poor.
    pub good: u32,
    pub fair: u32,
    pub poor: u32,
    /// *Y*: counted species whose ten newest 50-year values are all ≥ 2.
    pub thriving: u32,
    /// *V*: visitors in the park.
    pub visitors: u32,
    /// *g*, *h*, *t*, *p*: Gazebos, Fire Hydrants, Trash Cans, Dirt Paths.
    pub gazebos: u32,
    pub hydrants: u32,
    pub trash_cans: u32,
    pub paths: u32,
    /// *X*, the facility total: always 0 in the original (`events.md` §2).
    pub facility_total: u32,
}

impl Census {
    fn write(&self, w: &mut Writer) {
        for v in [
            self.species,
            self.trees,
            self.shrubs,
            self.flowers,
            self.mammals,
            self.birds,
            self.reptiles,
            self.good,
            self.fair,
            self.poor,
            self.thriving,
            self.visitors,
            self.gazebos,
            self.hydrants,
            self.trash_cans,
            self.paths,
            self.facility_total,
        ] {
            w.u32(v);
        }
    }
}

/// The running totals each census adds to, never reset during the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RunningTotals {
    /// *D* (`events.md` §2): counted species whose last 50 weeks averaged 0 after more than 5.
    pub declining: u32,
    /// *Z* (`rizzo.md` §5.6): counted species whose newest 50-year point is 0 after nine ≥ 2.
    pub unhealthy: u32,
    /// *H* (`rizzo.md` §5.2): natural types with a starvation tally above 0.
    pub hungry: u32,
}

/// Rizzo's try (`rizzo.md` §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RizzoTry {
    #[default]
    Idle,
    /// A peek is due on this pass.
    Peeking,
    /// Waiting to peek again: from `retry_at_ms` on the session clock.
    Waiting { retry_at_ms: u64 },
    /// The peek was clicked: the appearance is built and played.
    Appearing,
}

/// Rizzo's scheduler state (`rizzo.md` §1); the Rizzo subsystem runs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RizzoScheduler {
    /// *k*, the interval in evaluations: 3 at the start of the session.
    pub interval: u32,
    /// *c*, evaluations counted since the last appearance started.
    pub counter: u32,
    pub try_state: RizzoTry,
    /// Peeks ignored in the current try.
    pub tries: u32,
}

impl Default for RizzoScheduler {
    fn default() -> Self {
        Self { interval: 3, counter: 0, try_state: RizzoTry::Idle, tries: 0 }
    }
}

/// Everything the evaluations keep.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Evaluation {
    /// *E*: the next evaluation is due when the session clock reaches it. 0 at the start of
    /// the session, so the first one is made on the first running tick of the first park.
    pub next_ms: u64,
    /// Evaluations made in this session.
    pub count: u32,
    /// A tick ran since the census was last computed (and a new or loaded park starts so).
    pub census_stale: bool,
    pub census: Census,
    pub totals: RunningTotals,
    pub sources: Sources,
    pub rizzo: RizzoScheduler,
    /// Set by a subsystem (RIZME) to have every source re-rated at once, after the command;
    /// then `Stage::Rerated` runs. The core clears it.
    pub rerate_requested: bool,
}

impl Evaluation {
    pub(crate) fn write(&self, w: &mut Writer) {
        w.u64(self.next_ms);
        w.u32(self.count);
        w.bool(self.census_stale);
        self.census.write(w);
        for v in [self.totals.declining, self.totals.unhealthy, self.totals.hungry] {
            w.u32(v);
        }
        self.sources.write(w);
        let r = &self.rizzo;
        w.u32(r.interval);
        w.u32(r.counter);
        let (code, at) = match r.try_state {
            RizzoTry::Idle => (0, 0),
            RizzoTry::Peeking => (1, 0),
            RizzoTry::Waiting { retry_at_ms } => (2, retry_at_ms),
            RizzoTry::Appearing => (3, 0),
        };
        w.u8(code);
        w.u64(at);
        w.u32(r.tries);
        w.bool(self.rerate_requested);
    }
}

/// Runs `stage` for every subsystem with the evaluation taken out of the session, so the
/// subsystems get it as an argument while the world stays borrowable.
fn stage(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>], stage: Stage) {
    let mut eval = std::mem::take(&mut world.state.session.evaluation);
    for s in subsystems.iter_mut() {
        s.evaluate(world, stage, &mut eval);
    }
    world.state.session.evaluation = eval;
}

/// The census stage, if a tick ran since the last one.
fn census(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    if world.state.session.evaluation.census_stale {
        stage(world, subsystems, Stage::Census);
        world.state.session.evaluation.census_stale = false;
    }
}

/// Whether a pending terrain hint forces an evaluation: Rizzo is on and the hint count has
/// reached [`HINT_AFTER`] (Rizzo clears it when an appearance starts or ends).
fn hint_forces(world: &World<'_>) -> bool {
    world.state.session.rizzo_on && world.state.hint.count >= HINT_AFTER
}

/// One evaluation (`events.md` §1): census, ratings, Rizzo's schedule, the mail step.
pub fn evaluate(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    let eval = &mut world.state.session.evaluation;
    eval.next_ms = world.state.session.ms + EVALUATION_MS;
    eval.count = eval.count.wrapping_add(1);
    census(world, subsystems);
    stage(world, subsystems, Stage::Rate);
    let was_idle = world.state.session.evaluation.rizzo.try_state == RizzoTry::Idle;
    stage(world, subsystems, Stage::Schedule);
    if was_idle {
        stage(world, subsystems, Stage::Mail);
    }
}

/// The end of every running tick: the evaluation test, then the per-pass Rizzo bookkeeping.
pub fn test(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    let session = &world.state.session;
    if session.ms >= session.evaluation.next_ms || hint_forces(world) {
        evaluate(world, subsystems);
    }
    let fire = ObjectType::FIRES.iter().any(|&t| world.state.view.has_live(t));
    let session = &mut world.state.session;
    if fire || !session.rizzo_on {
        session.evaluation.rizzo.try_state = RizzoTry::Idle;
    }
    stage(world, subsystems, Stage::Pass);
}

/// After a command: if a subsystem asked for a re-rating (RIZME), the census (if stale), the
/// ratings and `Stage::Rerated`, with no clock, counter or mail step (`rizzo.md` §11).
pub fn rerate_if_requested(world: &mut World<'_>, subsystems: &mut [Box<dyn Subsystem>]) {
    if !std::mem::take(&mut world.state.session.evaluation.rerate_requested) {
        return;
    }
    census(world, subsystems);
    stage(world, subsystems, Stage::Rate);
    stage(world, subsystems, Stage::Rerated);
}

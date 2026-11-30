//! The Rizzo ratings of the sources (`rizzo.md` §5) and the running totals *Z* and *H* the
//! census adds to. Rated in the sources' current order, after the events subsystem's mail
//! ratings, which general mail's Rizzo rating is drawn from.

use crate::evaluation::{Evaluation, Source};
use crate::history::GraphYears;
use crate::state::World;
use crate::tallies::Cause;
use crate::tick::disaster_in_progress;

use super::schedule::hint_pending;
use super::usage::Usage;

/// The top rating (terrain mode, nature facts, a promotion, trampling's cap).
pub const TOP: i32 = 1_000_000;
/// The boss reminders, and general mail and gazebo requests when on.
pub const HIGH: i32 = 800_000;
/// Nature facts once 7005 has been said.
pub const FACTS_LATER: i32 = 600_000;
/// Advice and getting started when they have something to say; gazebo requests before 2500.
pub const MEDIUM: i32 = 500_000;
pub const JOKE: i32 = 50_000;

/// The nature fact that lowers the source's rating once said.
pub const FOOD_WEB: u32 = 7005;
/// The gazebo line whose use raises the gazebo requests' rating.
pub const PEOPLE_STUFF: u32 = 2500;

/// *Z* (`rizzo.md` §5.6): the newest 50-year point is 0 and the nine before it are ≥ 2.
const Z_BEFORE: u32 = 2;
const Z_SPAN: usize = 10;

/// The `Census` stage, after the events subsystem's census: adds to *Z* the counted species
/// whose newest 50-year point is 0 while the nine before are all ≥ 2, and to *H* the natural
/// types with a live individual whose starvation tally is above 0.
pub fn census(world: &World<'_>, eval: &mut Evaluation) {
    let mut collapsed = 0u32;
    let mut hungry = 0u32;
    for t in world.tables.types() {
        let natural =
            world.record(t).is_some_and(|r| r.category.is_plant() || r.category.is_animal());
        if !natural || !world.state.view.has_live(t) {
            continue;
        }
        if world.state.tallies.get(t).running(Cause::Starvation) > 0.0 {
            hungry += 1;
        }
        if crate::events::is_counted(world, t).is_some() {
            let v = world.state.histories.get(t).values(GraphYears::Fifty);
            let before = v.iter().skip(1).take(Z_SPAN - 1);
            if v.first() == Some(&0) && v.len() >= Z_SPAN && before.clone().all(|&x| x >= Z_BEFORE)
            {
                collapsed += 1;
            }
        }
    }
    let totals = &mut eval.totals;
    totals.unhealthy = totals.unhealthy.saturating_add(collapsed);
    totals.hungry = totals.hungry.saturating_add(hungry);
}

/// The `Rate` stage (and RIZME's re-rating). Returns whether Advice was rated in terrain
/// mode (a terrain hint pending), which its pick needs.
pub fn rate(world: &mut World<'_>, eval: &mut Evaluation, usage: &Usage) -> bool {
    let order = *eval.sources.order();
    let census = eval.census;
    let session = &world.state.session;
    let (idle, age) = (session.idle_ms(), session.park_age_ms());
    let terrain = hint_pending(world);
    for source in order {
        let c = &census;
        let rating = match source {
            Source::Jokes => {
                if world.state.rng.below(20) == 0 {
                    JOKE
                } else {
                    0
                }
            }
            Source::Advice => {
                // X < 11 always holds (X = 0).
                let n = u64::from(c.species);
                let shares = n == 0
                    || (10 * u64::from(c.good) <= 7 * n
                        && 10 * u64::from(c.fair + c.poor) <= 4 * n);
                let quiet = idle <= 300_000 && shares && (age <= 600_000 || c.species > 5);
                if terrain {
                    TOP
                } else if quiet {
                    0
                } else {
                    MEDIUM
                }
            }
            Source::Promotion => {
                // Nothing is rated when N = 0: the rating keeps its value.
                if c.species == 0 {
                    continue;
                }
                let class = world.state.view.ranger_class;
                let due = crate::events::promotion_due(c, class, session_ids(world));
                if due == Some(true) { TOP } else { 0 }
            }
            Source::NatureFacts => {
                if usage.used(FOOD_WEB) {
                    FACTS_LATER
                } else {
                    TOP
                }
            }
            Source::BossReminders => HIGH,
            Source::GettingStarted => {
                let animals = c.mammals + c.birds + c.reptiles;
                let quiet = idle <= 180_000 && animals > 2 && (age <= 300_000 || animals > 3);
                if quiet { 0 } else { MEDIUM }
            }
            Source::Trampling => trampling(c.paths, c.visitors),
            Source::GeneralMail => {
                // During a disaster, and on 2 in 3 other evaluations, the rating is kept.
                if disaster_in_progress(world) || world.state.rng.below(3) != 0 {
                    continue;
                }
                if world.state.rng.below(3) < 2 { eval.sources.mail_rating(source) } else { 0 }
            }
            Source::GazeboRequests => {
                if c.gazebos == 0 {
                    continue;
                }
                if usage.used(PEOPLE_STUFF) {
                    HIGH
                } else if c.visitors > 0 {
                    MEDIUM
                } else {
                    0
                }
            }
            // Compared with X = 0: always 0 (`rizzo.md` §5.11).
            Source::HydrantReminders | Source::TrashReminders => 0,
        };
        eval.sources.set_rizzo_rating(source, rating);
    }
    terrain
}

fn session_ids(world: &World<'_>) -> u32 {
    world.state.session.identified_count
}

/// Trampling's rating (`rizzo.md` §5.9): *p* Dirt Paths, *V* visitors.
pub fn trampling(paths: u32, visitors: u32) -> i32 {
    let (p, v) = (i64::from(paths), i64::from(visitors));
    if (p == 0 && v >= 1) || p < v / 20 {
        let r = (20_000 * (v - 20 * p) + 150_000).min(i64::from(TOP));
        i32::try_from(r).unwrap_or(TOP)
    } else {
        0
    }
}

//! The mail ratings (`events.md` §3): promotion, boss reminders, general mail and gazebo
//! requests, plus the trash and hydrant reminders, whose rating is always 0. Rated in the
//! sources' current order. The Rizzo ratings of the same sources are Rizzo's (3G); for
//! general mail it reads the mail rating set here (`rizzo.md` §5.7), so events runs before
//! Rizzo in the registry.

use crate::evaluation::{Census, Evaluation, Source};
use crate::money::RangerClass;
use crate::state::World;
use crate::tick::disaster_in_progress;

/// A mail rating above zero: the value of a source that will pick (`rizzo.md` §5.7 gives
/// general mail's as 800,000; the spec only needs "above zero" for the others).
pub const MAIL_ON: i32 = 800_000;
/// The promotion's rating when due (as its Rizzo rating, `rizzo.md` §5.5).
pub const PROMOTION_ON: i32 = 1_000_000;

/// One coin flip: one draw, even odds.
pub fn coin(world: &mut World<'_>) -> bool {
    world.state.rng.below(2) == 0
}

/// Whether the park meets the criteria for the class after `class` (`events.md` §3.1), from
/// the census and the identification count *I*. `None` when *N* = 0 and at Elk (no next
/// class); both rate the source 0, the mail and the Rizzo side alike. Shares are compared exactly in integers (*G*/*N* ≥ 0.75 as
/// 100 *G* ≥ 75 *N*).
pub fn promotion_due(census: &Census, class: RangerClass, identified: u32) -> Option<bool> {
    let c = census;
    if c.species == 0 {
        return None;
    }
    // (good share in hundredths, species per category, Y, I)
    let (share, per_category, thriving, ids) = match class {
        RangerClass::Skink => (50, 3, 0, 0),
        RangerClass::Duck => (75, 5, 0, 10),
        RangerClass::Owl => (85, 5, 5, 20),
        RangerClass::Wolf => (95, 8, 15, 30),
        RangerClass::Elk => return None,
    };
    let good = u64::from(c.good) * 100 >= u64::from(c.species) * share;
    let categories = [c.trees, c.shrubs, c.flowers, c.mammals, c.birds, c.reptiles]
        .iter()
        .all(|&k| k >= per_category);
    // From Owl: h ≥ ⌊X/10⌋ and t ≥ ⌊X/5⌋, always true since X = 0 (`events.md` §2).
    let facilities = class < RangerClass::Owl
        || (c.hydrants >= c.facility_total / 10 && c.trash_cans >= c.facility_total / 5);
    Some(good && categories && c.thriving >= thriving && identified >= ids && facilities)
}

/// The rate stage for the mail-capable sources, in the list's current order.
pub fn rate(world: &mut World<'_>, eval: &mut Evaluation) {
    let order = *eval.sources.order();
    let census = eval.census;
    for source in order {
        let rating = match source {
            // N = 0 rates nothing; we rate 0 then (`events.md` question 1 of implementation).
            Source::Promotion => {
                let due = promotion_due(
                    &census,
                    world.state.view.ranger_class,
                    world.state.session.identified_count,
                );
                if due == Some(true) { PROMOTION_ON } else { 0 }
            }
            Source::BossReminders => on(coin(world)),
            Source::GeneralMail => on(disaster_in_progress(world) || coin(world)),
            Source::GazeboRequests => on(census.gazebos > 0 && {
                let k = (census.gazebos / 4 + 1).min(10);
                world.state.rng.below(12) <= k
            }),
            // Compared with X = 0: never a reminder (`events.md` Edge cases).
            Source::HydrantReminders | Source::TrashReminders => 0,
            _ => continue,
        };
        eval.sources.set_mail_rating(source, rating);
    }
}

fn on(yes: bool) -> i32 {
    if yes { MAIL_ON } else { 0 }
}

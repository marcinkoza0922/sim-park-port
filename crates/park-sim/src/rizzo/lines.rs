//! The sources' pick lists (`rizzo.md` §5): which line a source says when an appearance asks
//! it, through the usage records. Nature facts are in [`super::facts`].

use crate::evaluation::{Census, RunningTotals, Source};
use crate::money::RangerClass;
use crate::state::World;

use super::facts;
use super::usage::Usage;

/// What the pick lists read besides the world.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    pub census: &'a Census,
    pub totals: &'a RunningTotals,
    /// Advice was rated in terrain mode.
    pub terrain_mode: bool,
}

/// One coin flip (heads: true).
pub fn coin(world: &mut World<'_>) -> bool {
    world.state.rng.below(2) == 0
}

/// The line `source` says now, if any.
pub fn pick(
    source: Source,
    world: &mut World<'_>,
    usage: &mut Usage,
    ctx: &Ctx<'_>,
) -> Option<u32> {
    match source {
        Source::Jokes => jokes(usage),
        Source::Advice => advice(world, usage, ctx),
        Source::Promotion => promotion(world.state.view.ranger_class, usage),
        Source::NatureFacts => facts::pick(world, usage, ctx.census),
        Source::BossReminders => boss(world, usage, ctx),
        Source::GettingStarted => getting_started(world, usage, ctx.census),
        Source::Trampling => trampling(world, usage),
        Source::GeneralMail => general(world, usage, ctx.census),
        Source::GazeboRequests => gazebo(usage, ctx.census),
        // Never rated above 0 after the first evaluation (`rizzo.md` §5.11).
        Source::HydrantReminders | Source::TrashReminders => None,
    }
}

/// The first of `lines` (clip, *u*<sub>max</sub>, *q*, condition) that is chosen; every
/// line before it is reached (the conditions are already evaluated).
fn first(usage: &mut Usage, lines: &[(u32, u8, u8, bool)]) -> Option<u32> {
    lines
        .iter()
        .find(|&&(clip, max, period, cond)| usage.reach(clip, max, period, cond))
        .map(|l| l.0)
}

/// Jokes (§5.10): each only after the previous one was used.
fn jokes(usage: &mut Usage) -> Option<u32> {
    const JOKES: [u32; 5] = [2700, 2701, 2702, 2704, 2705];
    let next = JOKES.iter().copied().find(|&clip| !usage.exhausted(clip))?;
    usage.once(next, true).then_some(next)
}

/// Advice (§5.2). In terrain mode the pick clears the terrain hint and zeroes the refusal
/// counter, whether or not a terrain line is chosen, in any appearance, RIZME's included
/// (R13 question 2).
fn advice(world: &mut World<'_>, usage: &mut Usage, ctx: &Ctx<'_>) -> Option<u32> {
    if ctx.terrain_mode {
        world.clear_terrain_hint();
    }
    if ctx.terrain_mode
        && let Some(record) = world.state.hint.species.and_then(|t| world.record(t))
    {
        let animal = record.category.is_animal();
        let shallow = record.accepts_terrain(crate::Level::Shallow.mask_bit());
        let deep = record.accepts_terrain(crate::Level::Deep.mask_bit());
        let lines = [
            (2103, 255, 1, animal && shallow),
            (2101, 255, 1, animal && deep),
            (2102, 255, 1, !animal && shallow),
            (2100, 255, 1, !animal && deep),
        ];
        if let Some(line) = first(usage, &lines) {
            return Some(line);
        }
    }
    let c = ctx.census;
    let n = u64::from(c.species);
    let good = u64::from(c.good);
    let ids = world.state.session.identified_count;
    if usage.once(2115, ids > 19) {
        return Some(2115);
    }
    let song = world.state.rng.below(5) == 0;
    if usage.once(2116, song) {
        return Some(2116);
    }
    let idle = world.state.session.idle_ms();
    let animals = c.mammals + c.birds + c.reptiles;
    first(
        usage,
        &[
            (2106, 1, 1, idle > 300_000 && c.species <= 5),
            (2107, 1, 1, c.facility_total > 10),
            (2105, 1, 1, n >= 11 && 10 * good > 7 * n),
            (2104, 1, 1, n >= 11 && 10 * good < 6 * n),
            (2109, 1, 1, animals / 4 < ctx.totals.hungry),
            (2110, 1, 1, animals / 4 < ctx.totals.hungry),
        ],
    )
}

/// Promotion (§5.5): by the current class.
fn promotion(class: RangerClass, usage: &mut Usage) -> Option<u32> {
    let clip = match class {
        RangerClass::Skink => None,
        RangerClass::Duck => Some(5000),
        RangerClass::Owl => Some(5001),
        RangerClass::Wolf => Some(5002),
        RangerClass::Elk => Some(5003),
    };
    if let Some(clip) = clip
        && usage.once(clip, true)
    {
        return Some(clip);
    }
    usage.once(5004, true).then_some(5004)
}

/// Boss reminders (§5.6).
fn boss(world: &World<'_>, usage: &mut Usage, ctx: &Ctx<'_>) -> Option<u32> {
    let c = ctx.census;
    let broke = world.state.view.money.0 < 100;
    let years = world.state.view.calendar.year();
    let ids = world.state.session.identified_count;
    let (n, i) = (u64::from(c.species), u64::from(ids));
    let every =
        [c.trees, c.shrubs, c.flowers, c.mammals, c.birds, c.reptiles].iter().all(|&k| k >= 2);
    first(
        usage,
        &[
            (2408, 2, 2, broke),
            (2406, 2, 2, broke),
            (2400, 1, 1, years >= 10 && c.thriving >= 16 && ids >= 16),
            (2402, 1, 1, years >= 10 && c.thriving >= 26),
            (2401, 3, 3, years >= 10 && ctx.totals.unhealthy >= 20),
            (2404, 1, 1, every && ids >= 16),
            (2405, 3, 2, years >= 2 && ctx.totals.declining >= 4),
            // I / N < 0.3 as 10 I < 3 N.
            (2407, 3, 3, n >= 3 && 10 * i < 3 * n),
        ],
    )
}

/// Getting started (§5.3): three coin-chosen pairs.
fn getting_started(world: &mut World<'_>, usage: &mut Usage, c: &Census) -> Option<u32> {
    let plants = c.trees + c.shrubs + c.flowers;
    let idle = world.state.session.idle_ms();
    let first = if coin(world) { 2000 } else { 2003 };
    if usage.once(first, plants < 5 && idle > 180_000) {
        return Some(first);
    }
    let second = if coin(world) { 2001 } else { 2002 };
    if usage.once(second, plants >= 1 && c.species <= 3) {
        return Some(second);
    }
    let third = if coin(world) { 2004 } else { 2114 };
    usage.once(third, true).then_some(third)
}

/// Trampling (§5.9).
fn trampling(world: &mut World<'_>, usage: &mut Usage) -> Option<u32> {
    let t = 1400 + world.state.rng.below(3);
    first(usage, &[(t, 1, 1, true), (1404, 1, 1, true), (1405, 1, 1, true), (1406, 1, 1, true)])
}

/// General mail (§5.7).
fn general(world: &mut World<'_>, usage: &mut Usage, c: &Census) -> Option<u32> {
    let piled = world.state.mailbox.len() >= 4;
    let check = piled && coin(world);
    if usage.reach(2606, 2, 2, check) {
        return Some(2606);
    }
    let piling = piled && coin(world);
    if usage.reach(2607, 2, 2, piling) {
        return Some(2607);
    }
    let species = u64::from(c.species);
    let ids = u64::from(world.state.session.identified_count);
    // I / N < 0.3 as 10 I < 3 N.
    usage.reach(2605, 3, 2, species > 0 && 10 * ids < 3 * species).then_some(2605)
}

/// Gazebo requests (§5.8). The value 2111 tests is never set, so it never holds.
fn gazebo(usage: &mut Usage, c: &Census) -> Option<u32> {
    first(usage, &[(2108, 1, 1, c.gazebos >= 1), (2111, 1, 1, false), (2500, 1, 1, true)])
}

//! Building an appearance (`rizzo.md` §3, §6): the line limit, the sort, the walk over the
//! sources, then every draw the playing makes (greeting, farewell and exit, the snack scene,
//! the fillers), so the shell plays it without the generator.

use crate::command::{Appearance, AppearanceSide, SnackScene};
use crate::evaluation::Evaluation;
use crate::state::World;

use super::lines::{self, Ctx, coin};
use super::usage::Usage;

pub const GREETING_BASE: u32 = 1100;
pub const FAREWELL_BASE: u32 = 2200;
pub const EXIT_BASE: u32 = 1800;
pub const FILLER_BASE: u32 = 6000;
/// Fillers 6000–6013.
pub const FILLERS: u32 = 14;

/// Builds an appearance on `side` from the latest ratings: `None` if no source has a line
/// (nothing appears). Re-sorts the sources by Rizzo rating.
pub fn build(
    world: &mut World<'_>,
    eval: &mut Evaluation,
    usage: &mut Usage,
    terrain_mode: bool,
    side: AppearanceSide,
) -> Option<Appearance> {
    let limit = if world.state.rng.below(5) == 0 { 4 } else { 3 };
    eval.sources.sort_by_rizzo();
    let ctx = Ctx { census: &eval.census, totals: &eval.totals, terrain_mode };
    let mut found = Vec::new();
    let mut draw = 0;
    for &source in eval.sources.order() {
        if found.len() >= limit {
            break;
        }
        if eval.sources.rizzo_rating(source) <= 0 {
            continue;
        }
        let Some(line) = lines::pick(source, world, usage, &ctx) else { continue };
        if found.is_empty() {
            // Three discarded draws, then the one greeting, farewell and exit come from.
            for _ in 0..3 {
                world.state.rng.next_u15();
            }
            draw = world.state.rng.below(32_768);
        }
        found.push(line);
    }
    if found.is_empty() {
        return None;
    }
    let (a, e) = (draw % 4, draw % 3);
    let snack = (side == AppearanceSide::Bottom && world.state.rng.below(30) == 0)
        .then(|| if coin(world) { SnackScene::Pictee } else { SnackScene::CatchFly });
    let fillers = (0..found.len())
        .map(|i| {
            (i > 0 && world.state.rng.below(3) == 0)
                .then(|| FILLER_BASE + world.state.rng.below(FILLERS))
        })
        .collect();
    let appearance =
        Appearance::new(side, GREETING_BASE + a, found, FAREWELL_BASE + a, EXIT_BASE + e);
    Some(appearance.with_snack(snack).with_fillers(fillers))
}

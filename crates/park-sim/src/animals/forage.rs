//! Local foraging of non-flying animals (`animals.md` §9): the near and wide searches over
//! the tile food marks, eating at a tile, fleeing a fire, the fish and insect cell pools, and
//! the target the animal steers towards during the next week.

use super::census::Pool;
use super::health::{PassA, feed, health, lose};
use super::species::{LOW_GROUPS, Species, food_groups};
use crate::command::Removal;
use crate::food::GARBAGE_BIT;
use crate::object::{ObjectId, ObjectType};
use crate::state::World;
use crate::tallies::Cause;
use crate::tile::Tile;

/// The near search's steps through its 64 cells.
const NEAR_STEPS: [u32; 8] = [7, 11, 17, 27, 37, 47, 53, 57];
/// The wide search's steps through its 256 cells.
const WIDE_STEPS: [u32; 16] = [61, 87, 91, 117, 181, 189, 211, 219, 7, 11, 17, 27, 37, 47, 53, 57];

/// What eating at a tile gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meal {
    /// Food taken, possibly 0.
    Ate(i32),
    /// The tile's fixed object is a fire.
    Flee,
}

/// Eats at `tile` with remaining appetite `wanted` (`animals.md` §9, Eating at a tile):
/// creatures on the tile first, in list order (not the eater's own type), then the live
/// fixed object, or flee from a fire.
pub fn eat_at(world: &mut World<'_>, species: &Species, tile: Tile, wanted: i32) -> Meal {
    let diet = species.low_diet();
    let mut eaten = 0;
    let creatures: Vec<ObjectId> = world.state.view.creatures_on(tile).to_vec();
    for prey in creatures {
        if eaten >= wanted {
            break;
        }
        let Some(t) = world.state.view.creature(prey).map(|c| c.object_type) else { continue };
        if t == ObjectType::VISITOR
            || t == species.object_type
            || food_groups(world.tables, t) & diet == 0
        {
            continue;
        }
        let take = (wanted - eaten).min(health(world, prey));
        if take > 0 {
            lose(world, prey, take, Cause::Predation, Removal::Eaten);
            eaten += take;
        }
    }
    if eaten >= wanted {
        return Meal::Ate(eaten);
    }
    let view = &world.state.view;
    let Some((id, t)) = view
        .object_at(tile)
        .and_then(|id| view.object(id).filter(|o| !o.dead).map(|o| (id, o.object_type)))
    else {
        return Meal::Ate(eaten);
    };
    let garbage = t == ObjectType::GARBAGE || t == ObjectType::GARBAGE_DUMP;
    if food_groups(world.tables, t) & diet != 0 || (species.eats_garbage() && garbage) {
        let take = (wanted - eaten).min(health(world, id));
        if take > 0 {
            lose(world, id, take, Cause::Predation, Removal::Eaten);
            eaten += take;
        }
    } else if t.is_fire() {
        return Meal::Flee;
    }
    Meal::Ate(eaten)
}

/// A random sweep through an `n` × `n` window (cells *q* + *k*·*s* mod *n*², *k* from 2: the
/// original skips the first two cells, `animals.md` quirks), as tiles with their cell's
/// column. Draws the step, then the start.
fn sweep(world: &mut World<'_>, at: Tile, n: i32, steps: &[u32]) -> Vec<(Tile, i32)> {
    let half = n / 2;
    let (x0, y0) = ((at.x() - half).clamp(0, 128 - n), (at.y() - half).clamp(0, 128 - n));
    let step = steps.get(world.state.rng.index(steps.len())).copied().unwrap_or(1);
    let cells = u32::try_from(n * n).unwrap_or(1);
    let start = world.state.rng.below(cells);
    (2..cells)
        .filter_map(|k| {
            let c = i32::try_from((start + k * step) % cells).ok()?;
            Tile::new(x0 + c % n, y0 + c / n).map(|t| (t, c % n))
        })
        .collect()
}

/// The target directly away from a fire at `fire`: the animal's position plus three times
/// its offset from the fire.
fn flee_target(at: Tile, fire: Tile) -> Option<Tile> {
    let away = |p: i32, f: i32| (4 * p - 3 * f).clamp(0, 127);
    Tile::new(away(at.x(), fire.x()), away(at.y(), fire.y()))
}

/// Local foraging and the week's feeding for a non-flyer at `at`.
pub fn forage(world: &mut World<'_>, pass: &mut PassA<'_>, id: ObjectId, at: Tile) {
    let species = pass.species;
    let (appetite, diet) = (species.appetite, species.low_diet());
    let mut eaten = 0;
    let mut target = None;
    // 1. The near search: any food or garbage mark.
    for (tile, _) in sweep(world, at, 8, &NEAR_STEPS) {
        if world.food_marks(tile) & LOW_GROUPS & (diet | GARBAGE_BIT) == 0 {
            continue;
        }
        match eat_at(world, &species, tile, appetite - eaten) {
            Meal::Flee => {
                // Fleeing: the target points away, and health doesn't change this week.
                match flee_target(at, tile) {
                    Some(t) => pass.targets.insert(id, t),
                    None => pass.targets.remove(&id),
                };
                return;
            }
            Meal::Ate(n) => {
                target = Some(tile);
                eaten += n;
            }
        }
        if eaten >= appetite {
            break;
        }
    }
    // 2. The wide search: food marks only, columns 1 and 2 of every four.
    if eaten < appetite {
        for (tile, column) in sweep(world, at, 16, &WIDE_STEPS) {
            if !matches!(column % 4, 1 | 2) || world.food_marks(tile) & LOW_GROUPS & diet == 0 {
                continue;
            }
            if let Meal::Ate(n) = eat_at(world, &species, tile, appetite - eaten)
                && n > 0
            {
                target = Some(tile);
                eaten += n;
                if eaten >= appetite {
                    break;
                }
            }
        }
    }
    // 3, 4. The fish, then the insect cell pools around the animal.
    for (eats, pool) in [(species.eats_fish(), Pool::Fish), (species.eats_insects(), Pool::Insects)]
    {
        if eats && eaten < appetite {
            let taken = pass.census.take_cells(pool, at, appetite - eaten);
            if taken > 0 {
                target = Some(at);
                eaten += taken;
            }
        }
    }
    // 5. A week of foraging always replaces the target.
    match target {
        Some(t) => pass.targets.insert(id, t),
        None => pass.targets.remove(&id),
    };
    feed(world, &species, id, eaten);
}

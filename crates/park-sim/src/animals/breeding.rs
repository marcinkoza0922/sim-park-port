//! Breeding (pass C, first week of the month) and aging (pass D) of animals (`objects.md`,
//! Reproduction and Aging; `animals.md` §12).

use super::census::FoodCensus;
use super::health::change_health;
use super::species::Species;
use crate::command::Removal;
use crate::object::{ObjectId, ObjectType};
use crate::spawn::OnAdded;
use crate::state::{World, resolve};
use crate::tile::Tile;

/// Animals breed only once older than this many weeks.
const BREEDING_AGE: u32 = 23;

/// Visits the live individuals of a type in handle order, including those that join the type
/// during the visit (newer handles), as the passes do (`plants.md` §1).
fn each_individual(
    world: &mut World<'_>,
    object_type: ObjectType,
    mut visit: impl FnMut(&mut World<'_>, ObjectId),
) {
    let mut done: Option<ObjectId> = None;
    loop {
        let batch: Vec<ObjectId> = world
            .state
            .view
            .live_of_type(object_type)
            .filter(|&id| done.is_none_or(|d| id > d))
            .collect();
        if batch.is_empty() {
            return;
        }
        for id in batch {
            done = Some(id);
            if world.state.view.creature(id).is_some() {
                visit(world, id);
            }
        }
    }
}

/// Pass C for one animal species.
pub fn breed(world: &mut World<'_>, species: &Species, census: &FoodCensus) {
    let natural = species.natural;
    let brood = u32::from(natural.brood_size);
    let Some(offspring) = resolve(world.tables, natural.offspring) else { return };
    if brood == 0 {
        return;
    }
    let month = u8::try_from(world.state.view.calendar.month()).unwrap_or(0);
    let in_season = natural.breeds_in(month);
    // Food-shortage brood halving (`objects.md` quirks, `animals.md` question 1): computed
    // once, before the individuals, on the live count at this moment.
    let live = world.state.view.live_count(species.object_type);
    let short = census.short_of_food(species.diet, live);
    let mut visited = 0u32;
    each_individual(world, species.object_type, |world, id| {
        visited += 1;
        if natural.alternate_breeding != 0 && visited.is_multiple_of(2) {
            return;
        }
        let rng = &mut world.state.rng;
        let season = if in_season { rng.below(8) < 7 } else { rng.below(88) == 0 };
        let Some(individual) = world.state.individuals.get(&id).copied() else { return };
        let max = species.max_health;
        if !season || individual.age <= BREEDING_AGE || individual.health <= max - max / 4 {
            return;
        }
        // The brood draw, then (short of food only) the coin, drawn even when n = 0; heads
        // halves the drawn n, rounding up (R13).
        let mut n = world.state.rng.below(brood + 1);
        if short && world.state.rng.below(2) == 0 {
            n = n.div_ceil(2);
        }
        let Some(parent) = world.state.view.creature(id).map(|c| c.tile) else { return };
        for _ in 0..n {
            place_offspring(world, species, offspring, parent);
        }
    });
}

/// One offspring near `parent` (`objects.md`, Reproduction): a random tile within the
/// species' radius (*x* drawn first; off the map it is lost), in whichever of the offspring
/// type and its own offspring (the water or land form) the tile accepts (a coin if both),
/// at full health less rand(⌊*h*<sub>max</sub> / 2⌋ + 1).
fn place_offspring(world: &mut World<'_>, species: &Species, offspring: ObjectType, parent: Tile) {
    let r = species.brood_radius();
    let span = u32::try_from(2 * r + 1).unwrap_or(1);
    let dx = i32::try_from(world.state.rng.below(span)).unwrap_or(0) - r;
    let dy = i32::try_from(world.state.rng.below(span)).unwrap_or(0) - r;
    let Some(tile) = parent.offset(dx, dy) else { return };
    let other = world
        .record(offspring)
        .and_then(|rec| rec.body.natural())
        .and_then(|n| resolve(world.tables, n.offspring))
        .filter(|&o| o != offspring);
    let first = world.accepts(tile, offspring);
    let second = other.filter(|&o| world.accepts(tile, o));
    let chosen = match (first, second) {
        (true, Some(o)) => {
            if world.state.rng.below(2) == 0 {
                offspring
            } else {
                o
            }
        }
        (true, None) => offspring,
        (false, Some(o)) => o,
        (false, None) => return,
    };
    let max = world.record(chosen).map_or(0, |rec| rec.common.max_health);
    if max <= 1 {
        return;
    }
    let Some(id) = world.spawn_creature(chosen, tile, OnAdded::Apply) else { return };
    let loss = world.state.rng.below(u32::from(max / 2) + 1);
    change_health(world, id, -i32::try_from(loss).unwrap_or(0), Removal::Died);
}

/// Pass D for one animal species: every individual ages a week; past its lifespan it dies
/// with chance 1/6.
pub fn age(world: &mut World<'_>, species: &Species) {
    let ids: Vec<ObjectId> = world.state.view.live_of_type(species.object_type).collect();
    for id in ids {
        let Some(individual) = world.state.individuals.get_mut(&id) else { continue };
        individual.age = individual.age.saturating_add(1);
        if individual.age > species.lifespan && world.state.rng.below(6) == 0 {
            world.kill(id, Removal::Died);
        }
    }
}

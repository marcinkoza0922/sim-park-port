//! Pass A for animals (`animals.md` §9, `objects.md` Health): the weekly health cases (weak,
//! overpopulation, cold, otherwise), the disturbance loss, fights, and feeding (flyers from
//! their prey table and the park-wide pools, non-flyers by local foraging, `forage.rs`).

use std::collections::BTreeMap;

use super::census::FoodCensus;
use super::forage;
use super::species::{Species, food_groups};
use crate::command::Removal;
use crate::object::{ObjectId, ObjectType};
use crate::state::World;
use crate::tallies::Cause;
use crate::tile::Tile;

/// The type of an individual (creature or fixed object).
pub fn type_of(world: &World<'_>, id: ObjectId) -> Option<ObjectType> {
    let view = &world.state.view;
    view.creature(id).map(|c| c.object_type).or_else(|| view.object(id).map(|o| o.object_type))
}

/// An individual's health (0 if it has none).
pub fn health(world: &World<'_>, id: ObjectId) -> i32 {
    world.state.individuals.get(&id).map_or(0, |i| i32::from(i.health))
}

/// Changes an individual's health by `delta`, clamped to 0 … its type's maximum. A plant or
/// animal brought to 0 dies at once (`World::kill` with `death`); Garbage and the Garbage
/// Dump stay at 0 (`hazards.md` §3). Returns whether the individual is still there.
pub fn change_health(world: &mut World<'_>, id: ObjectId, delta: i32, death: Removal) -> bool {
    let Some(object_type) = type_of(world, id) else { return false };
    let record = world.record(object_type);
    let max = record.map_or(0, |r| i32::from(r.common.max_health));
    let natural = record.is_some_and(|r| r.body.natural().is_some());
    let Some(individual) = world.state.individuals.get_mut(&id) else { return false };
    let h = (i32::from(individual.health) + delta).clamp(0, max);
    individual.health = u8::try_from(h).unwrap_or(0);
    if h == 0 && natural {
        world.kill(id, death);
        return false;
    }
    true
}

/// A health loss with its cause recorded (the amount asked for, before clamping;
/// `animals.md` §13). Returns whether the individual is still there.
pub fn lose(
    world: &mut World<'_>,
    id: ObjectId,
    amount: i32,
    cause: Cause,
    death: Removal,
) -> bool {
    if let Some(t) = type_of(world, id) {
        world.record_loss(t, cause, u32::try_from(amount).unwrap_or(0));
    }
    change_health(world, id, -amount, death)
}

/// The flyers' prey table (`animals.md` §9): every other type with a census population whose
/// food groups meet the diet, weighted by that population, in type order.
pub fn prey_table(
    world: &World<'_>,
    census: &FoodCensus,
    species: &Species,
) -> Vec<(ObjectType, u32)> {
    let diet = species.low_diet();
    census
        .populations()
        .filter(|&(t, n)| {
            t != species.object_type && n > 0 && food_groups(world.tables, t) & diet != 0
        })
        .collect()
}

/// What pass A carries from one individual to the next.
#[derive(Debug)]
pub struct PassA<'a> {
    pub species: Species,
    /// *P*: the population lookup as of the last final pass.
    pub population: u32,
    pub prey: Vec<(ObjectType, u32)>,
    pub targets: &'a mut BTreeMap<ObjectId, Tile>,
    pub census: &'a mut FoodCensus,
}

/// Pass A for one animal species.
pub fn pass_a(
    world: &mut World<'_>,
    species: Species,
    targets: &mut BTreeMap<ObjectId, Tile>,
    census: &mut FoodCensus,
) {
    let population = world.population_lookup(species.object_type);
    let prey = if species.flyer { prey_table(world, census, &species) } else { Vec::new() };
    let mut pass = PassA { species, population, prey, targets, census };
    let ids: Vec<ObjectId> = world.state.view.live_of_type(species.object_type).collect();
    for id in ids {
        if world.state.view.creature(id).is_some() {
            update(world, &mut pass, id);
        }
    }
}

/// One individual's weekly health update: the first case that applies.
fn update(world: &mut World<'_>, pass: &mut PassA<'_>, id: ObjectId) {
    let sp = pass.species;
    let half = sp.vigor / 2;
    if health(world, id) < i32::from(sp.weak_below()) {
        change_health(world, id, -half, Removal::Died);
        return;
    }
    let (population, cap) = (u64::from(pass.population), u64::from(sp.cap()));
    // Chance (P − Q) / Q as a real number: rand(100) < 100 (P − Q) / Q.
    if population > cap && u64::from(world.state.rng.below(100)) * cap < 100 * (population - cap) {
        change_health(world, id, -half, Removal::Died);
        return;
    }
    let (temperature, limit) = (world.state.view.temperature, i32::from(sp.natural.cold_limit));
    if temperature < limit {
        // ⌊g · k⌋ with k = min(1, (c − T) / 16).
        let loss = sp.vigor * (limit - temperature).min(16) / 16;
        lose(world, id, loss, Cause::Climate, Removal::Died);
        return;
    }
    let Some(tile) = world.state.view.creature(id).map(|c| c.tile) else { return };
    if sp.natural.disturbance == 4
        && world.is_developed(tile)
        && !lose(world, id, half, Cause::Disturbance, Removal::Died)
    {
        return;
    }
    if sp.flyer {
        feed_flyer(world, pass, id);
    } else if !fight(world, &sp, id, tile) {
        forage::forage(world, pass, id, tile);
    }
}

/// The feeding formula (`objects.md`, Feeding): health changes by trunc((2e/a − 1) · g); no
/// change with appetite 0. A loss is starvation.
pub fn feed(world: &mut World<'_>, species: &Species, id: ObjectId, eaten: i32) {
    let a = species.appetite;
    if a == 0 {
        return;
    }
    // Exact in integers: (2e − a) · g / a, truncated toward zero.
    let delta = (2 * eaten - a) * species.vigor / a;
    if delta < 0 {
        lose(world, id, -delta, Cause::Starvation, Removal::Died);
    } else {
        change_health(world, id, delta, Removal::Died);
    }
}

/// A flyer eats one random prey individual, else from the park-wide pools.
fn feed_flyer(world: &mut World<'_>, pass: &mut PassA<'_>, id: ObjectId) {
    let sp = pass.species;
    let total: u32 = pass.prey.iter().map(|&(_, n)| n).fold(0, u32::saturating_add);
    let mut eaten = None;
    if total > 0 {
        // Only 15 random bits: with weights above 32 767 the later types are never drawn
        // (`animals.md`, quirks).
        let u = world.state.rng.below(total);
        let mut sum = 0u32;
        let prey_type = pass.prey.iter().find_map(|&(t, n)| {
            sum = sum.saturating_add(n);
            (sum > u).then_some(t)
        });
        let ids: Vec<ObjectId> =
            prey_type.map_or_else(Vec::new, |t| world.state.view.live_of_type(t).collect());
        if !ids.is_empty() {
            let pick = world.state.rng.index(ids.len());
            if let Some(&prey) = ids.get(pick) {
                let e = sp.appetite.min(health(world, prey));
                lose(world, prey, e, Cause::Predation, Removal::Eaten);
                eaten = Some(e);
            }
        }
    }
    let eaten = eaten.unwrap_or_else(|| pass.census.take_park_pool(&sp));
    feed(world, &sp, id, eaten);
}

/// A fight with the first creature on the tile whose food groups meet the animal's own
/// (`animals.md` §9, Fights). Returns true if damage was done (the animal then doesn't
/// forage this week).
fn fight(world: &mut World<'_>, species: &Species, id: ObjectId, tile: Tile) -> bool {
    if !species.fights() {
        return false;
    }
    let view = &world.state.view;
    let opponent = view.creatures_on(tile).iter().copied().find(|&o| {
        o != id
            && view.creature(o).is_some_and(|c| {
                !c.is_visitor() && food_groups(world.tables, c.object_type) & species.groups() != 0
            })
    });
    let Some(opponent) = opponent else { return false };
    let g = species.vigor;
    let roll = i32::try_from(world.state.rng.below(u32::try_from(g + 1).unwrap_or(1))).unwrap_or(0);
    let d = (g + roll).min(health(world, opponent) - 1).max(0);
    if d == 0 {
        return false;
    }
    lose(world, opponent, d, Cause::Starvation, Removal::Died);
    lose(world, id, d, Cause::Starvation, Removal::Died);
    true
}

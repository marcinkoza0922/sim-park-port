//! Pass A: the weekly health update (`plants.md` §2, `objects.md` "Health (weekly)").
//!
//! Trees: the climate step (gain *v*, or the cold loss), then disturbance, then water or
//! spacing. Shrubs, grasses and flowers: the first case that applies of weak, cold and
//! otherwise (gain, disturbance, water). Every gain or loss is clamped to 0…*h*<sub>max</sub>
//! on its own; a plant at 0 when its update ends dies at once. The climate, water and
//! disturbance losses go to the cause tallies (the amount asked for, before clamping); the
//! weak and spacing losses aren't attributed.
//!
//! "Developed land" is the core's derived tile state (a path or structure on the tile), and a
//! plant is its tile's fixed object, so in the port a plant is never on developed land and the
//! disturbance loss never applies to plants (as `objects.md` expects, "Disturbance on
//! plants"). The rule is kept for completeness and tested on the pure functions.

use park_formats::object_table::Category;

use crate::command::Removal;
use crate::object::{ObjectId, ObjectType};
use crate::plants::{Stats, for_each_live, is_mature_tree};
use crate::rng::Rng;
use crate::state::World;
use crate::tallies::Cause;
use crate::tile::Tile;

/// The cold stress divisor: the loss reaches *v* once the gap is 16 °F.
pub const COLD_DIVISOR: i32 = 16;
/// The spacing square's half side: a 5 × 5 square centred on the tree.
pub const SPACING_REACH: i32 = 2;
/// The disturbance value that makes developed land hurt.
pub const DISTURBED: u8 = 4;

/// What a plant's tile and the week are like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conditions {
    /// *T*, °F + 50.
    pub temperature: i32,
    /// The rainfall is tolerated (with moisture, [`tolerates`]).
    pub rain_ok: bool,
    /// The tile is developed land.
    pub developed: bool,
    /// Trees: a live mature tree stands on one of the other 24 tiles of the 5 × 5 square.
    pub crowded: bool,
}

/// The attributed losses of one update, as asked for (before clamping).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Losses {
    pub climate: u32,
    pub water: u32,
    pub disturbance: u32,
}

/// Whether a plant with rainfall classes `classes` tolerates the park's rainfall bit `rain`:
/// its classes contain it, or the tile is moist and its classes moved one step drier (wet →
/// moderate, moderate → dry) contain it (`plants.md` §7).
pub fn tolerates(classes: u8, rain: u8, moist: bool) -> bool {
    classes & rain != 0 || (moist && (classes >> 1) & rain != 0)
}

/// The cold loss ⌊*v* · min(1, (*c* − *T*) / 16)⌋ for a gap *c* − *T* > 0.
pub fn cold_loss(vigor: i32, gap: i32) -> i32 {
    vigor * gap.min(COLD_DIVISOR) / COLD_DIVISOR
}

/// One update's arithmetic: health kept in 0…max after every step.
struct Track {
    health: i32,
    max: i32,
    losses: Losses,
}

impl Track {
    fn new(health: u8, max: u8) -> Self {
        Self { health: i32::from(health), max: i32::from(max), losses: Losses::default() }
    }

    fn add(&mut self, amount: i32) {
        self.health = (self.health + amount).clamp(0, self.max);
    }

    fn lose(&mut self, amount: i32, cause: Option<Cause>) {
        self.add(-amount);
        let amount = u32::try_from(amount).unwrap_or(0);
        match cause {
            Some(Cause::Climate) => self.losses.climate += amount,
            Some(Cause::Water) => self.losses.water += amount,
            Some(Cause::Disturbance) => self.losses.disturbance += amount,
            _ => {}
        }
    }

    fn disturbance(&mut self, stats: &Stats, c: Conditions) {
        if stats.natural.disturbance == DISTURBED && c.developed {
            self.lose(i32::from(stats.vigor) / 2, Some(Cause::Disturbance));
        }
    }

    fn water(&mut self, vigor: i32, rng: &mut Rng) {
        let extra = rng.below(u32::try_from(vigor + 1).unwrap_or(1));
        self.lose(vigor + i32::try_from(extra).unwrap_or(0), Some(Cause::Water));
    }

    fn finish(self) -> (u8, Losses) {
        (u8::try_from(self.health).unwrap_or(0), self.losses)
    }
}

/// A tree's week: climate (gain *v*, or the cold loss), disturbance, then the water loss
/// *v* + rand(*v* + 1) if the rainfall isn't tolerated, else the spacing loss *v* or 2*v*
/// (even odds) if crowded.
pub fn tree_week(stats: &Stats, health: u8, c: Conditions, rng: &mut Rng) -> (u8, Losses) {
    let v = i32::from(stats.vigor);
    let cold = i32::from(stats.natural.cold_limit);
    let mut t = Track::new(health, stats.max_health);
    if c.temperature < cold {
        t.lose(cold_loss(v, cold - c.temperature), Some(Cause::Climate));
    } else {
        t.add(v);
    }
    t.disturbance(stats, c);
    if !c.rain_ok {
        t.water(v, rng);
    } else if c.crowded {
        let loss = if rng.below(2) == 0 { v } else { 2 * v };
        t.lose(loss, None);
    }
    t.finish()
}

/// A shrub's, grass's or flower's week: weak (health < ⌊*h*<sub>max</sub>/4⌋) loses ⌊*v*/2⌋
/// and nothing else; else cold loses the cold loss; else it gains *v*, then disturbance and
/// water.
pub fn small_plant_week(stats: &Stats, health: u8, c: Conditions, rng: &mut Rng) -> (u8, Losses) {
    let v = i32::from(stats.vigor);
    let cold = i32::from(stats.natural.cold_limit);
    let mut t = Track::new(health, stats.max_health);
    if health < stats.quarter() {
        t.lose(v / 2, None);
    } else if c.temperature < cold {
        t.lose(cold_loss(v, cold - c.temperature), Some(Cause::Climate));
    } else {
        t.add(v);
        t.disturbance(stats, c);
        if !c.rain_ok {
            t.water(v, rng);
        }
    }
    t.finish()
}

/// Whether a live mature tree (any species) stands on one of the other 24 tiles of the 5 × 5
/// square centred on `tile` (clipped at the map edge). Dead trees and younger stages don't
/// count.
pub fn crowded(world: &World<'_>, tile: Tile) -> bool {
    let view = &world.state.view;
    (-SPACING_REACH..=SPACING_REACH)
        .flat_map(|dy| (-SPACING_REACH..=SPACING_REACH).map(move |dx| (dx, dy)))
        .filter(|&d| d != (0, 0))
        .filter_map(|(dx, dy)| tile.offset(dx, dy))
        .filter_map(|t| view.object_at(t).and_then(|id| view.object(id)))
        .any(|o| !o.dead && is_mature_tree(world, o.object_type))
}

/// Pass A for one (non-kudzu) plant type: every live individual's update.
pub fn pass(world: &mut World<'_>, species: ObjectType, stats: &Stats) {
    for_each_live(world, species, |world, id| update(world, species, stats, id));
}

fn update(world: &mut World<'_>, species: ObjectType, stats: &Stats, id: ObjectId) {
    let Some(tile) = world.state.view.object(id).map(|o| o.anchor) else { return };
    let Some(health) = world.state.individuals.get(&id).map(|i| i.health) else { return };
    let view = &world.state.view;
    let rain = view.climate.rainfall().bit();
    let rain_ok = tolerates(stats.natural.rainfall_classes, rain, view.terrain(tile).moist);
    let tree = stats.category == Category::Tree;
    let conditions = Conditions {
        temperature: view.temperature,
        rain_ok,
        developed: world.is_developed(tile),
        crowded: tree && rain_ok && crowded(world, tile),
    };
    let rng = &mut world.state.rng;
    let (health, losses) = if tree {
        tree_week(stats, health, conditions, rng)
    } else {
        small_plant_week(stats, health, conditions, rng)
    };
    world.record_loss(species, Cause::Climate, losses.climate);
    world.record_loss(species, Cause::Water, losses.water);
    world.record_loss(species, Cause::Disturbance, losses.disturbance);
    if let Some(i) = world.state.individuals.get_mut(&id) {
        i.health = health;
    }
    if health == 0 {
        world.kill(id, Removal::Died);
    }
}

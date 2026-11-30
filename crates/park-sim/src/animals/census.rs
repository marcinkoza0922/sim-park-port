//! The weekly food census (`animals.md` §10, §11, §14; `plants.md` §10), taken in the second
//! park-wide update: each natural type's census population (what flyers' prey tables read
//! during the next week), food supply and demand per group, and the insect and fish pools the
//! next week's pass A eats from (cell pools for foragers, park-wide totals for flyers).

use std::collections::BTreeMap;

use park_formats::object_table::food_group;

use super::species::{LOW_GROUPS, Species};
use crate::LoadError;
use crate::object::ObjectType;
use crate::save::{Reader, Writer};
use crate::state::World;
use crate::tile::{TILE_COUNT, Tile};

/// The map is pooled in 32 × 32 cells of 4 × 4 tiles.
const CELLS_PER_ROW: usize = 32;
const CELLS: usize = CELLS_PER_ROW * CELLS_PER_ROW;
/// Food groups that make a tile insect habitat: berries, browsing deer, fruit, foliage, tree,
/// nuts, seeds and cones, leaves and bark.
pub const INSECT_HABITAT: u32 = food_group::BERRIES
    | food_group::BROWSING_DEER
    | food_group::FRUIT
    | food_group::FOLIAGE
    | food_group::TREE
    | food_group::NUTS
    | food_group::SEEDS
    | food_group::LEAVES;

/// Which pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    Fish,
    Insects,
}

/// The last census. Empty until the first one (a new park's first week finds no prey and
/// empty pools).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FoodCensus {
    /// Live count per natural type, non-zero only.
    populations: BTreeMap<ObjectType, u32>,
    /// Per food group 0–15: Σ vigor · population over the types in it.
    supply: [u64; 16],
    /// Per food group 0–15: Σ appetite · population over the animals eating it.
    demand: [u64; 16],
    /// Per cell (32 · ⌊y/4⌋ + ⌊x/4⌋), what remains this week; empty before the first census.
    insect_cells: Vec<u8>,
    fish_cells: Vec<u8>,
    /// The park-wide totals flyers eat from.
    insects: u32,
    fish: u32,
}

fn cell_of(tile: Tile) -> usize {
    usize::try_from(tile.y() / 4).unwrap_or(0) * CELLS_PER_ROW
        + usize::try_from(tile.x() / 4).unwrap_or(0)
}

impl FoodCensus {
    /// Takes the census of the park as it is now.
    pub fn take(world: &World<'_>) -> Self {
        let mut census = Self::default();
        let view = &world.state.view;
        for t in world.tables.types() {
            let Some(record) = world.record(t) else { continue };
            let Some(natural) = record.body.natural() else { continue };
            let n = u32::try_from(view.live_count(t)).unwrap_or(u32::MAX);
            if n == 0 {
                continue;
            }
            census.populations.insert(t, n);
            let supply = u64::from(record.common.vigor) * u64::from(n);
            let demand = u64::from(record.common.appetite) * u64::from(n);
            let diet = record.body.animal().map_or(0, |a| a.diet);
            for (g, (s, d)) in census.supply.iter_mut().zip(census.demand.iter_mut()).enumerate() {
                let bit = 1u32 << g;
                if natural.food_groups & bit != 0 {
                    *s += supply;
                }
                if diet & bit != 0 {
                    *d += demand;
                }
            }
        }
        let mut habitat = vec![0u32; CELLS];
        let mut water = vec![0u32; CELLS];
        let (mut habitat_tiles, mut water_tiles) = (0u32, 0u32);
        for i in 0..TILE_COUNT {
            let Some(tile) = Tile::from_index(i) else { continue };
            let cell = cell_of(tile);
            if world.food_marks(tile) & LOW_GROUPS & INSECT_HABITAT != 0 {
                habitat_tiles += 1;
                if let Some(h) = habitat.get_mut(cell) {
                    *h += 1;
                }
            }
            if view.level(tile).is_water() {
                water_tiles += 1;
                if let Some(w) = water.get_mut(cell) {
                    *w += 1;
                }
            }
        }
        let small = |n: u32| u8::try_from(n).unwrap_or(u8::MAX);
        census.insect_cells = habitat.iter().map(|&n| small(n / 2 + 2)).collect();
        census.fish_cells = water.iter().map(|&n| small(n / 4)).collect();
        census.insects = habitat_tiles / 8;
        census.fish = water_tiles;
        census
    }

    /// The census populations, non-zero ones, in type order.
    pub fn populations(&self) -> impl Iterator<Item = (ObjectType, u32)> + '_ {
        self.populations.iter().map(|(&t, &n)| (t, n))
    }

    /// A type's census population.
    pub fn population(&self, object_type: ObjectType) -> u32 {
        self.populations.get(&object_type).copied().unwrap_or(0)
    }

    /// Food supply of group `g` (0–15).
    pub fn supply(&self, g: usize) -> u64 {
        self.supply.get(g).copied().unwrap_or(0)
    }

    /// Food demand on group `g` (0–15).
    pub fn demand(&self, g: usize) -> u64 {
        self.demand.get(g).copied().unwrap_or(0)
    }

    /// Σ (supply − demand) over the diet's groups 0–15: the census balance of a diet.
    pub fn balance(&self, diet: u32) -> i64 {
        (0..16)
            .filter(|g| diet & (1 << g) != 0)
            .map(|g| {
                let s = i64::try_from(self.supply(g)).unwrap_or(i64::MAX);
                let d = i64::try_from(self.demand(g)).unwrap_or(i64::MAX);
                s.saturating_sub(d)
            })
            .fold(0, i64::saturating_add)
    }

    /// Whether a type whose diet is `diet` and which has `live` individuals is short of food
    /// for breeding (`animals.md` question 1, R13): the diet's balance kept as an unsigned
    /// 32-bit number (wrapping), divided, unsigned, by the live count, and the quotient read as
    /// signed is negative. So only a lone individual with a negative balance is short.
    pub fn short_of_food(&self, diet: u32, live: usize) -> bool {
        let Ok(live) = u32::try_from(live) else { return false };
        if live == 0 {
            return false;
        }
        let low = |v: u64| u32::try_from(v & u64::from(u32::MAX)).unwrap_or(0);
        let wrapped = (0..16).filter(|g| diet & (1 << g) != 0).fold(0u32, |sum, g| {
            sum.wrapping_add(low(self.supply(g)).wrapping_sub(low(self.demand(g))))
        });
        (wrapped / live).cast_signed() < 0
    }

    /// What remains of the park-wide insect and fish totals.
    pub fn park_pools(&self) -> (u32, u32) {
        (self.insects, self.fish)
    }

    /// What remains in the cell of `tile`: (insects, fish).
    pub fn cell(&self, tile: Tile) -> (u8, u8) {
        let i = cell_of(tile);
        let get = |cells: &[u8]| cells.get(i).copied().unwrap_or(0);
        (get(&self.insect_cells), get(&self.fish_cells))
    }

    /// A flyer with no prey (`animals.md` §10): fish if it eats fish and any are left, else
    /// insects; up to its appetite. Returns the amount eaten.
    pub fn take_park_pool(&mut self, species: &Species) -> i32 {
        let appetite = u32::try_from(species.appetite).unwrap_or(0);
        let pool = if species.eats_fish() && self.fish > 0 {
            &mut self.fish
        } else if species.eats_insects() {
            &mut self.insects
        } else {
            return 0;
        };
        let e = appetite.min(*pool);
        *pool -= e;
        i32::try_from(e).unwrap_or(0)
    }

    /// A forager at `at` takes up to `wanted` from the cells of `pool` around it: its own
    /// cell, up (−32), down (+32), left (−1), right (+1), skipping numbers outside the map's
    /// 1 024 (so left and right wrap to the neighbouring cell row). Returns the amount taken.
    pub fn take_cells(&mut self, pool: Pool, at: Tile, wanted: i32) -> i32 {
        let cells = match pool {
            Pool::Fish => &mut self.fish_cells,
            Pool::Insects => &mut self.insect_cells,
        };
        let c = isize::try_from(cell_of(at)).unwrap_or(0);
        let row = isize::try_from(CELLS_PER_ROW).unwrap_or(32);
        let mut taken = 0;
        for n in [c, c - row, c + row, c - 1, c + 1] {
            if taken >= wanted {
                break;
            }
            let Some(cell) = usize::try_from(n).ok().and_then(|n| cells.get_mut(n)) else {
                continue;
            };
            let take = (wanted - taken).min(i32::from(*cell));
            *cell -= u8::try_from(take).unwrap_or(0);
            taken += take;
        }
        taken
    }

    pub fn write(&self, out: &mut Writer) {
        out.len(self.populations.len());
        for (&t, &n) in &self.populations {
            out.u16(t.0);
            out.u32(n);
        }
        for &v in self.supply.iter().chain(&self.demand) {
            out.u64(v);
        }
        out.bool(!self.insect_cells.is_empty());
        if !self.insect_cells.is_empty() {
            out.bytes(&self.insect_cells);
            out.bytes(&self.fish_cells);
        }
        out.u32(self.insects);
        out.u32(self.fish);
    }

    pub fn read(input: &mut Reader<'_>) -> Result<Self, LoadError> {
        let mut census = Self::default();
        let n = input.len(6)?;
        let mut last = 0;
        for _ in 0..n {
            let t = input.u16()?;
            let count = input.u32()?;
            if t <= last || count == 0 {
                return Err(LoadError::Corrupt(format!("animal census entry {t}")));
            }
            last = t;
            census.populations.insert(ObjectType(t), count);
        }
        for v in census.supply.iter_mut().chain(census.demand.iter_mut()) {
            *v = input.u64()?;
        }
        if input.bool()? {
            census.insect_cells = input.bytes(CELLS)?.to_vec();
            census.fish_cells = input.bytes(CELLS)?.to_vec();
        }
        census.insects = input.u32()?;
        census.fish = input.u32()?;
        Ok(census)
    }
}

//! Population histories (`pda.md` §9): five rings of weekly samples per object type, the
//! values the Population Graphs plot, and the population lookups built on them.
//!
//! Every type records once in the final pass of each week (`plants.md` §1): the sample
//! counter *n* goes up by 1, the coarser rings take averages of the finer ones' oldest
//! entries, and ring *A* takes the type's own live count. The PDA, the census (*Y*, *D*, *Z*),
//! overpopulation and the attraction rule read them.

use std::collections::BTreeMap;

use crate::object::ObjectType;
use crate::tables::Tables;

/// Entries per ring: *A* 50, *B* 40, *C* 25, *D* 40, *E* 25.
pub const RING_LENS: [usize; 5] = [50, 40, 25, 40, 25];
/// Values a graph plots.
pub const GRAPH_POINTS: usize = 50;

/// One type's five rings, each newest first.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct History {
    rings: [Vec<u32>; 5],
}

impl Default for History {
    fn default() -> Self {
        Self { rings: RING_LENS.map(|n| vec![0; n]) }
    }
}

/// The graph's time scale (the Population Graphs' years buttons).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GraphYears {
    One,
    Five,
    Ten,
    Fifty,
    Hundred,
}

impl GraphYears {
    pub const ALL: [Self; 5] = [Self::One, Self::Five, Self::Ten, Self::Fifty, Self::Hundred];

    pub fn years(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Five => 5,
            Self::Ten => 10,
            Self::Fifty => 50,
            Self::Hundred => 100,
        }
    }
}

/// Pushes `value` as the newest entry, dropping the oldest.
fn push(ring: &mut Vec<u32>, value: u32) {
    ring.pop();
    ring.insert(0, value);
}

/// The integer average (rounded down) of entries `range` of `ring` (newest first).
fn avg(ring: &[u32], range: std::ops::Range<usize>) -> u32 {
    let n = range.len();
    let sum: u64 = ring.get(range).unwrap_or(&[]).iter().map(|&v| u64::from(v)).sum();
    u32::try_from(sum / u64::try_from(n.max(1)).unwrap_or(1)).unwrap_or(u32::MAX)
}

impl History {
    /// Ring *k* (0 = *A* … 4 = *E*), newest first.
    pub fn ring(&self, k: usize) -> &[u32] {
        self.rings.get(k).map_or(&[], Vec::as_slice)
    }

    /// The newest sample of ring *A*: the type's graph population.
    pub fn latest(&self) -> u32 {
        self.ring(0).first().copied().unwrap_or(0)
    }

    /// Whether every entry is 0 (such histories aren't saved).
    pub fn is_empty(&self) -> bool {
        self.rings.iter().flatten().all(|&v| v == 0)
    }

    /// Records sample number `n` (already incremented): the coarse rings first, so they see
    /// the values about to drop out of the finer ones (`pda.md` §9).
    pub fn record(&mut self, n: u32, live: u32) {
        let oldest = |ring: &[u32], k: usize| avg(ring, ring.len().saturating_sub(k)..ring.len());
        let [ring_a, ring_b, ring_c, ring_d, ring_e] = &mut self.rings;
        if n.is_multiple_of(100) {
            push(ring_e, oldest(ring_d, 2));
        }
        if n.is_multiple_of(50) {
            push(ring_d, oldest(ring_c, 5));
        }
        if n.is_multiple_of(10) {
            push(ring_c, oldest(ring_b, 2));
        }
        if n.is_multiple_of(5) {
            push(ring_b, oldest(ring_a, 5));
        }
        push(ring_a, live);
    }

    /// The 50 values *v*₀ … *v*₄₉ (newest first) the graph plots at `years` (`pda.md` §9's
    /// table, the 100-year view's skipped entries included).
    pub fn values(&self, years: GraphYears) -> [u32; GRAPH_POINTS] {
        let [ra, rb, rc, rd, re] = &self.rings;
        let mut out = Vec::with_capacity(GRAPH_POINTS);
        let blocks = |ring: &[u32], size: usize, count: usize, out: &mut Vec<u32>| {
            out.extend((0..count).map(|j| avg(ring, j * size..j * size + size)));
        };
        match years {
            GraphYears::One => out.extend_from_slice(ra),
            GraphYears::Five => {
                blocks(ra, 5, 10, &mut out);
                out.extend_from_slice(rb);
            }
            GraphYears::Ten => {
                blocks(ra, 10, 5, &mut out);
                blocks(rb, 2, 20, &mut out);
                out.extend_from_slice(rc);
            }
            GraphYears::Fifty => {
                out.push(avg(ra, 0..50));
                blocks(rb, 10, 4, &mut out);
                blocks(rc, 5, 5, &mut out);
                out.extend_from_slice(rd);
            }
            GraphYears::Hundred => {
                out.push(avg(ra, 0..50));
                out.push(avg(rb, 10..30));
                out.push(avg(rb, 30..40));
                out.push(avg(rc, 5..15));
                out.push(avg(rc, 15..25));
                blocks(rd, 2, 20, &mut out);
                out.extend_from_slice(re);
            }
        }
        let mut values = [0; GRAPH_POINTS];
        for (v, x) in values.iter_mut().zip(out) {
            *v = x;
        }
        values
    }

    /// Rebuilds a history from its rings (loading).
    pub(crate) fn from_rings(rings: [Vec<u32>; 5]) -> Option<Self> {
        rings.iter().zip(RING_LENS).all(|(r, n)| r.len() == n).then_some(Self { rings })
    }
}

/// Every type's history and the shared sample counter *n* (all types sample together, so
/// one counter serves them all).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Histories {
    /// Samples taken so far.
    pub samples: u32,
    /// Types with any non-zero entry; a missing type reads as all zeros.
    by_type: BTreeMap<ObjectType, History>,
}

impl Histories {
    /// A type's history, all zeros if it has none.
    pub fn get(&self, object_type: ObjectType) -> History {
        self.by_type.get(&object_type).cloned().unwrap_or_default()
    }

    /// A type's graph population: its newest sample.
    pub fn latest(&self, object_type: ObjectType) -> u32 {
        self.by_type.get(&object_type).map_or(0, History::latest)
    }

    /// Starts a new sample: the counter goes up by 1. Then [`Self::record`] each type.
    pub fn begin_sample(&mut self) {
        self.samples = self.samples.wrapping_add(1);
    }

    /// Records the current sample for one type.
    pub fn record(&mut self, object_type: ObjectType, live: u32) {
        let n = self.samples;
        let history = self.by_type.entry(object_type).or_default();
        history.record(n, live);
        if history.is_empty() {
            self.by_type.remove(&object_type);
        }
    }

    /// The types with a non-empty history, in type order.
    pub fn iter(&self) -> impl Iterator<Item = (ObjectType, &History)> {
        self.by_type.iter().map(|(&t, h)| (t, h))
    }

    pub(crate) fn insert(&mut self, object_type: ObjectType, history: History) {
        if !history.is_empty() {
            self.by_type.insert(object_type, history);
        }
    }

    /// The types a type's graph sums (`pda.md` § Game state): a mature tree all its stages,
    /// a sapling or pole nothing (it reads 0), a land form with a water form both forms,
    /// anything else itself.
    pub fn graph_members(tables: &Tables, object_type: ObjectType) -> Vec<ObjectType> {
        match tables.mature_stage(object_type) {
            Some(m) if m == object_type => tables.stages(m),
            Some(_) => Vec::new(),
            None => std::iter::once(object_type).chain(tables.water_form(object_type)).collect(),
        }
    }

    /// The graph's 50 values for a type at `years`, summed entry by entry over its graph
    /// members (`pda.md` §9).
    pub fn graph_values(
        &self,
        tables: &Tables,
        object_type: ObjectType,
        years: GraphYears,
    ) -> [u32; GRAPH_POINTS] {
        let mut sum = [0u32; GRAPH_POINTS];
        for t in Self::graph_members(tables, object_type) {
            for (s, v) in sum.iter_mut().zip(self.get(t).values(years)) {
                *s = s.saturating_add(v);
            }
        }
        sum
    }

    /// The population the PDA shows for a type (Identa-Species, the checklist, the census
    /// page): the newest graph value, summed over its graph members.
    pub fn graph_population(&self, tables: &Tables, object_type: ObjectType) -> u32 {
        Self::graph_members(tables, object_type)
            .into_iter()
            .fold(0, |s, t| s.saturating_add(self.latest(t)))
    }

    /// The population lookup of overpopulation and attraction (`animals.md` §11 and §14,
    /// `objects.md` Attraction): the graph population as of the last final pass; an animal
    /// type without a card looks up as 0, and a land form adds its water form. Plants look up
    /// their own graph population.
    pub fn lookup(&self, tables: &Tables, object_type: ObjectType) -> u32 {
        let animal = tables.record(object_type).is_some_and(|r| r.category.is_animal());
        if !animal {
            return self.latest(object_type);
        }
        if !tables.art(object_type).card {
            return 0;
        }
        let water = tables.water_form(object_type).map_or(0, |w| self.latest(w));
        self.latest(object_type).saturating_add(water)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_cascade_into_the_coarse_rings() {
        let mut h = History::default();
        for n in 1..=5 {
            h.record(n, n * 10);
        }
        assert_eq!(&h.ring(0)[..5], [50, 40, 30, 20, 10]);
        // At n = 5, B took the average of A's five oldest *before* the push: all zeros.
        assert_eq!(h.ring(1)[0], 0);
        for n in 6..=50 {
            h.record(n, 7);
        }
        // Before the push at n = 50, A held samples 49 … 1 and one initial 0: B took the
        // average of its five oldest, (40 + 30 + 20 + 10 + 0) / 5.
        assert_eq!(h.ring(1)[0], 20);
        assert_eq!(h.ring(0)[49], 10, "sample 1 is now the oldest entry");
        h.record(51, 7);
        assert_eq!(h.ring(0)[49], 20);
        assert_eq!(h.ring(2)[..2], [0, 0], "C took B's two oldest: zeros");
        assert_eq!(h.latest(), 7);
    }

    #[test]
    fn rings_keep_their_lengths_and_averages_round_down() {
        let mut h = History::default();
        for n in 1..=1000 {
            h.record(n, n % 7);
        }
        for (k, &len) in RING_LENS.iter().enumerate() {
            assert_eq!(h.ring(k).len(), len);
        }
        assert_eq!(avg(&[1, 2], 0..2), 1);
        assert_eq!(avg(&[], 0..0), 0);
    }

    #[test]
    fn graph_values_follow_the_table() {
        let mut h = History::default();
        // A distinct value per ring entry: A = 0..50, B = 100.., C = 200.., D = 300.., E = 400..
        for (k, base) in [0u32, 100, 200, 300, 400].into_iter().enumerate() {
            let ring = h.rings.get_mut(k).unwrap();
            for (i, v) in ring.iter_mut().enumerate() {
                *v = base + u32::try_from(i).unwrap();
            }
        }
        let one = h.values(GraphYears::One);
        assert_eq!(one[0], 0);
        assert_eq!(one[49], 49);
        let five = h.values(GraphYears::Five);
        assert_eq!(five[0], 2, "avg A[0..5]");
        assert_eq!(five[9], 47, "avg A[45..50]");
        assert_eq!(five[10], 100);
        assert_eq!(five[49], 139);
        let ten = h.values(GraphYears::Ten);
        assert_eq!(ten[..2], [4, 14]);
        assert_eq!(ten[5], 100, "avg B[0, 1] = 100.5 → 100");
        assert_eq!(ten[24], 138);
        assert_eq!(ten[25], 200);
        assert_eq!(ten[49], 224);
        let fifty = h.values(GraphYears::Fifty);
        assert_eq!(fifty[0], 24);
        assert_eq!(fifty[1..5], [104, 114, 124, 134]);
        assert_eq!(fifty[5..10], [202, 207, 212, 217, 222]);
        assert_eq!(fifty[10], 300);
        assert_eq!(fifty[49], 339);
        let hundred = h.values(GraphYears::Hundred);
        assert_eq!(hundred[..5], [24, 119, 134, 209, 219], "B[0..10] and C[0..5] skipped");
        assert_eq!(hundred[5], 300);
        assert_eq!(hundred[24], 338);
        assert_eq!(hundred[25], 400);
        assert_eq!(hundred[49], 424);
    }

    #[test]
    fn empty_histories_are_not_stored() {
        let mut all = Histories::default();
        all.begin_sample();
        all.record(ObjectType(5), 0);
        assert_eq!(all.iter().count(), 0);
        all.record(ObjectType(6), 3);
        assert_eq!(all.latest(ObjectType(6)), 3);
        assert_eq!(all.samples, 1);
    }
}

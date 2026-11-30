//! Cause tallies (`plants.md` §11, `animals.md` §13): health lost per cause, summed per type
//! over the week and folded into decayed running values in the final pass.
//!
//! Losses are recorded on the type the player sees: a tree stage on its mature stage, a water
//! form on its land form ([`Tables::report_type`]), and only for available types (with a
//! card). The weekly sums are whole numbers; the running values are single-precision floats,
//! as the specs define them (their slow underflow is behaviour: a value that was ever
//! non-zero halves for about 150 weeks before it reads 0 again). Only basic IEEE operations
//! are used, so they are the same on every target (`docs/design/sim.md`, Floats).

use std::collections::BTreeMap;

use crate::object::ObjectType;
use crate::tables::Tables;

/// What a health loss is attributed to. Untagged losses (weakness, overpopulation, spacing,
/// old age) are not recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cause {
    /// Cold stress.
    Climate,
    /// Rainfall not tolerated (plants only).
    Water,
    /// Disturbance-4 losses on developed land.
    Disturbance,
    /// Being eaten (animals and plants).
    Predation,
    /// The feeding formula's losses and fight damage (animals only).
    Starvation,
}

impl Cause {
    pub const ALL: [Self; 5] =
        [Self::Climate, Self::Water, Self::Disturbance, Self::Predation, Self::Starvation];

    fn index(self) -> usize {
        match self {
            Self::Climate => 0,
            Self::Water => 1,
            Self::Disturbance => 2,
            Self::Predation => 3,
            Self::Starvation => 4,
        }
    }
}

/// One type's tallies.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Tally {
    /// *L*<sub>c</sub>: the losses recorded since the last final pass, per cause.
    pub weekly: [u32; 5],
    /// *u*<sub>c</sub>: the running values, per cause.
    pub running: [f32; 5],
    /// *U*: the running total, folded from the sum of the weekly losses.
    pub total: f32,
}

// The running values are only ever produced by `decay` from finite inputs, so equality on
// their bits is equality.
impl Eq for Tally {}

impl Tally {
    /// The running value of `cause`.
    pub fn running(&self, cause: Cause) -> f32 {
        self.running.get(cause.index()).copied().unwrap_or(0.0)
    }

    /// The losses recorded for `cause` this week.
    pub fn weekly(&self, cause: Cause) -> u32 {
        self.weekly.get(cause.index()).copied().unwrap_or(0)
    }

    /// The final pass: *u* ← *L* + ½ *u* for every cause and for the total, then *L* ← 0.
    pub fn decay(&mut self) {
        let mut sum = 0u32;
        for (u, l) in self.running.iter_mut().zip(&mut self.weekly) {
            sum = sum.saturating_add(*l);
            *u = *l as f32 + *u * 0.5;
            *l = 0;
        }
        self.total = sum as f32 + self.total * 0.5;
    }

    /// Whether everything is 0 (such tallies aren't stored).
    pub fn is_zero(&self) -> bool {
        self.weekly.iter().all(|&l| l == 0)
            && self.running.iter().all(|&u| u.to_bits() == 0)
            && self.total.to_bits() == 0
    }
}

/// The tallies of every type that has any.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tallies {
    by_type: BTreeMap<ObjectType, Tally>,
}

impl Tallies {
    /// A type's tally (all zeros if it has none). Read it on the report type.
    pub fn get(&self, object_type: ObjectType) -> Tally {
        self.by_type.get(&object_type).copied().unwrap_or_default()
    }

    /// Records a loss of `amount` health (the loss asked for, before clamping) to `cause`
    /// for an individual of `object_type`: on its report type, if that type is available.
    pub fn record(&mut self, tables: &Tables, object_type: ObjectType, cause: Cause, amount: u32) {
        let t = tables.report_type(object_type);
        if amount == 0 || !tables.art(t).card {
            return;
        }
        let tally = self.by_type.entry(t).or_default();
        if let Some(l) = tally.weekly.get_mut(cause.index()) {
            *l = l.saturating_add(amount);
        }
    }

    /// The final pass's decay for one type.
    pub fn decay(&mut self, object_type: ObjectType) {
        if let Some(tally) = self.by_type.get_mut(&object_type) {
            tally.decay();
            if tally.is_zero() {
                self.by_type.remove(&object_type);
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (ObjectType, &Tally)> {
        self.by_type.iter().map(|(&t, tally)| (t, tally))
    }

    /// What a load leaves: every running total *U* at 0 (it isn't saved, `animals.md` §13,
    /// R13), the other values kept.
    #[cfg(test)]
    pub(crate) fn clear_totals(&mut self) {
        self.by_type.values_mut().for_each(|t| t.total = 0.0);
        self.by_type.retain(|_, t| !t.is_zero());
    }

    pub(crate) fn insert(&mut self, object_type: ObjectType, tally: Tally) {
        if !tally.is_zero() {
            self.by_type.insert(object_type, tally);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decay_halves_and_adds_the_week() {
        let mut t = Tally { weekly: [4, 0, 0, 2, 0], ..Tally::default() };
        t.decay();
        assert_eq!(t.running(Cause::Climate).to_bits(), 4.0f32.to_bits());
        assert_eq!(t.total.to_bits(), 6.0f32.to_bits());
        assert_eq!(t.weekly, [0; 5]);
        t.weekly[0] = 1;
        t.decay();
        assert_eq!(t.running(Cause::Climate).to_bits(), 3.0f32.to_bits());
        assert_eq!(t.running(Cause::Predation).to_bits(), 1.0f32.to_bits());
        assert_eq!(t.total.to_bits(), 4.0f32.to_bits());
    }

    #[test]
    fn a_loss_lingers_until_it_underflows() {
        let mut t = Tally::default();
        t.weekly[0] = 1;
        let mut weeks = 0;
        loop {
            t.decay();
            weeks += 1;
            if t.running(Cause::Climate).to_bits() == 0 {
                break;
            }
        }
        // 1, ½, ¼ … down through the subnormals: 2⁻¹⁴⁹ is the last non-zero value.
        assert_eq!(weeks, 151);
        assert!(t.is_zero());
    }
}

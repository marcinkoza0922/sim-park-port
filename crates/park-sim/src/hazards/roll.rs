//! The disaster roll (`hazards.md` §1): the four pressures and the case roll.
//!
//! The pressures are double precision, as the spec defines them (`docs/design/sim.md`,
//! Floats): each growth line is separate additions in the written order (the constant, then
//! each product), the counts converted exactly; then the clamps, in the order fire, kudzu,
//! aliens, dump. The roll draws the case `rand(4)`, then the case's test; the dump case also
//! makes the alien test, whatever its outcome. A pressure goes back to 0 when its test
//! succeeds, even if the disaster then finds nowhere to happen.

use crate::LoadError;
use crate::object::ObjectType;
use crate::save::{Reader, Writer};
use crate::session::DisasterKind;
use crate::state::World;

use super::{CAMPFIRE, PELICAN, start};

/// The fire pressure's cap.
pub const FIRE_CAP: f64 = 950.0;
/// Above this the kudzu pressure jumps to [`KUDZU_JUMP`].
pub const KUDZU_LIMIT: f64 = 750.0;
pub const KUDZU_JUMP: f64 = 800.0;
pub const DUMP_CAP: f64 = 1000.0;
pub const ALIEN_CAP: f64 = 2200.0;

/// The tests: the disaster starts if `rand(base − ⌊pressure⌋)` is 0.
pub const FIRE_BASE: u32 = 1001;
pub const KUDZU_BASE: u32 = 801;
pub const DUMP_BASE: u32 = 1201;
pub const ALIEN_BASE: u32 = 2501;

/// *A* (fire), *B* (kudzu), *C* (dump) and *D* (aliens).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pressures {
    pub fire: f64,
    pub kudzu: f64,
    pub dump: f64,
    pub aliens: f64,
}

/// What the pressures grow with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// *V*: visitors walking the park.
    pub visitors: u32,
    pub campfires: u32,
    /// Garbage (litter) objects.
    pub garbage: u32,
    /// Live Pelicans.
    pub pelicans: u32,
}

impl Counts {
    pub fn of(world: &World<'_>) -> Self {
        let view = &world.state.view;
        let n = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        Self {
            visitors: crate::visitors::count(view),
            campfires: n(view.live_count(CAMPFIRE)),
            garbage: n(view.live_count(ObjectType::GARBAGE)),
            pelicans: n(view.live_count(PELICAN)),
        }
    }
}

impl Pressures {
    /// One roll's growth and clamps.
    pub fn grow(&mut self, counts: Counts) {
        let v = f64::from(counts.visitors);
        self.fire += 0.1;
        self.fire += 0.2 * v;
        self.fire += 0.3 * f64::from(counts.campfires);
        self.kudzu += 0.02;
        self.kudzu += 0.02 * v;
        self.dump += 0.2;
        self.dump += 0.2 * f64::from(counts.garbage);
        self.aliens += 0.7;
        self.aliens += 0.7 * f64::from(counts.pelicans);
        if self.fire > FIRE_CAP {
            self.fire = FIRE_CAP;
        }
        if self.kudzu > KUDZU_LIMIT {
            self.kudzu = KUDZU_JUMP;
        }
        if self.aliens > ALIEN_CAP {
            self.aliens = ALIEN_CAP;
        }
        if self.dump > DUMP_CAP {
            self.dump = DUMP_CAP;
        }
    }

    /// The session bytes: the four values' bits.
    pub fn write(&self, out: &mut Writer) {
        for p in [self.fire, self.kudzu, self.dump, self.aliens] {
            out.u64(p.to_bits());
        }
    }

    /// Reads [`Self::write`]; a NaN, an infinity or a negative value is refused.
    pub fn read(input: &mut Reader<'_>) -> Result<Self, LoadError> {
        let mut one = || -> Result<f64, LoadError> {
            let p = f64::from_bits(input.u64()?);
            if p.is_finite() && p >= 0.0 {
                Ok(p)
            } else {
                Err(LoadError::Corrupt(format!("disaster pressure {p}")))
            }
        };
        Ok(Self { fire: one()?, kudzu: one()?, dump: one()?, aliens: one()? })
    }
}

/// ⌊`p`⌋ of a pressure (non-negative and capped, so exact).
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a pressure is a finite value in 0 … 2200: truncation is its floor"
)]
pub fn whole(p: f64) -> u32 {
    p as u32
}

/// The test `rand(base − ⌊pressure⌋) = 0`.
fn test(world: &mut World<'_>, base: u32, pressure: f64) -> bool {
    let n = base.saturating_sub(whole(pressure)).max(1);
    world.state.rng.below(n) == 0
}

/// One disaster roll (the core has checked No Disasters and that none is in progress).
pub fn roll(world: &mut World<'_>, pressures: &mut Pressures) {
    pressures.grow(Counts::of(world));
    let case = world.state.rng.below(4);
    match case {
        0 => attempt(world, DisasterKind::Fire, FIRE_BASE, &mut pressures.fire),
        1 => attempt(world, DisasterKind::Kudzu, KUDZU_BASE, &mut pressures.kudzu),
        _ => {
            if case == 2 {
                attempt(world, DisasterKind::GarbageDump, DUMP_BASE, &mut pressures.dump);
            }
            // Case 3, and case 2 after the dump's test whatever its outcome.
            attempt(world, DisasterKind::Aliens, ALIEN_BASE, &mut pressures.aliens);
        }
    }
}

/// One case's test; on success the disaster starts and its pressure goes back to 0.
fn attempt(world: &mut World<'_>, kind: DisasterKind, base: u32, pressure: &mut f64) {
    if test(world, base, *pressure) {
        start(world, kind);
        *pressure = 0.0;
    }
}

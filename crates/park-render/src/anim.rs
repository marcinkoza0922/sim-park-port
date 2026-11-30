//! Animation frames from the type-1 definitions, chosen by [`RenderTime`]. The renderer owns
//! these frames (`docs/design/sim.md`, Who owns what); the timing rules below are this port's
//! decisions where the specs are silent (`docs/design/renderer.md`, Animation).

use park_formats::anim_def::{AnimDef, Frames, Kind};
use park_sim::{Creature, Motion, ObjectId};

use crate::RenderTime;

/// Milliseconds per animation tick: one 125 ms frame, the sim's tick.
pub const TICK_MS: u32 = 125;

/// A definition with its frame lists expanded to sprite IDs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anim {
    pub building: bool,
    /// `AltBase`'s still sprite (its frame 0), drawn under in-use frames instead of 5000 + *N*.
    pub alt_still: Option<u32>,
    /// `Simple 1`: drawn whole, not in strips.
    pub simple: bool,
    /// Ticks per frame, at least 1 (`Speed`; 1 when absent).
    pub speed: u32,
    pub toward: Vec<u32>,
    pub away: Vec<u32>,
    pub looping: Vec<u32>,
    pub turn: Vec<u32>,
}

impl Anim {
    pub fn new(def: &AnimDef) -> Self {
        let ids = |frames: Option<&Frames>| -> Vec<u32> {
            frames.map_or_else(Vec::new, |f| {
                f.iter().map(|n| def.base_id.saturating_add(n)).collect()
            })
        };
        Self {
            building: def.kind == Kind::Building,
            alt_still: def.alt_base,
            simple: def.simple.is_some_and(|s| s != 0),
            speed: def.speed.unwrap_or(1).max(1),
            toward: ids(def.toward.as_ref()),
            away: ids(def.away.as_ref()),
            looping: ids(def.loop_frames.as_ref()),
            turn: ids(def.turn.as_ref()),
        }
    }

    /// The frames a visitor using the structure shows: `Loop`, or `Toward` then `Away` for the
    /// two structures without one (slide, hot-dog stand).
    pub fn in_use_frames(&self) -> Vec<u32> {
        if self.looping.is_empty() {
            self.toward.iter().chain(&self.away).copied().collect()
        } else {
            self.looping.clone()
        }
    }

    /// The frames an animal-kind definition plays on a fixed object (fires): `Loop`, else
    /// `Toward`, else `Away`.
    pub fn idle_frames(&self) -> &[u32] {
        [&self.looping, &self.toward, &self.away]
            .into_iter()
            .find(|l| !l.is_empty())
            .map_or(&[], Vec::as_slice)
    }

    /// The creature's sprite for its motion at `time`. `always_animate` keeps standing
    /// creatures cycling (the jumping fish).
    pub fn creature_frame(
        &self,
        creature: &Creature,
        id: ObjectId,
        time: RenderTime,
        always_animate: bool,
    ) -> Option<u32> {
        let (toward, away) = (self.toward.as_slice(), self.away.as_slice());
        match creature.motion {
            Motion::Walking { toward: true, .. } => {
                cycle(either(toward, away), self.speed, id, time)
            }
            Motion::Walking { toward: false, .. } => {
                cycle(either(away, toward), self.speed, id, time)
            }
            Motion::Turning if !self.turn.is_empty() => {
                let i = usize::from(creature.facing.0.saturating_sub(1)) % self.turn.len();
                self.turn.get(i).copied()
            }
            Motion::Standing | Motion::Turning if always_animate => {
                cycle(either(toward, away), self.speed, id, time)
            }
            Motion::Standing | Motion::Turning => either(toward, away).first().copied(),
        }
    }
}

/// `first`, or `second` when `first` is empty.
fn either<'a>(first: &'a [u32], second: &'a [u32]) -> &'a [u32] {
    if first.is_empty() { second } else { first }
}

/// The frame of a looping list at `time`, offset per object so that equal types don't move
/// in lockstep.
pub fn cycle(frames: &[u32], speed: u32, id: ObjectId, time: RenderTime) -> Option<u32> {
    if frames.is_empty() {
        return None;
    }
    let ticks = time.0 / TICK_MS;
    let phase = id.0.wrapping_mul(7);
    let step = ticks.wrapping_add(phase) / speed.max(1);
    let len = u32::try_from(frames.len()).unwrap_or(u32::MAX);
    frames.get(usize::try_from(step % len).unwrap_or(0)).copied()
}

//! Animation frames from the type-1 definitions.
//!
//! Two clocks drive them (`docs/design/renderer.md`, Animation):
//! - **sim state**: a creature's walking and turning frames come from its progress and
//!   motion (`animals.md` §6), and an in-use facility's frame from its phase and position
//!   (`visitors.md` §5). Nothing here counts time for them.
//! - **[`RenderTime`]**: only what the specs leave to idle animation, the fires' loop.

use park_formats::anim_def::{AnimDef, Frames, Kind};
use park_sim::{Creature, Dir, InUse, Motion, ObjectId, UsePhase};

use crate::RenderTime;

/// Milliseconds per animation tick: one 125 ms frame, the sim's tick.
pub const TICK_MS: u32 = 125;

/// A definition with its frame lists expanded to sprite IDs (`BaseID` + frame). An ID of 0
/// (frame 0 with `BaseID 0`) is "no frame".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anim {
    pub building: bool,
    /// `AltBase v`: sprite *v*, an absolute ID (not added to `BaseID`), drawn under the in-use
    /// frames instead of the seasonal still while the structure is in use (R12). Idle, the
    /// structure shows 5000 + *N* as usual.
    pub alt_still: Option<u32>,
    /// `Simple 1`: drawn whole, not in strips.
    pub simple: bool,
    /// *S*: progress per tick and the walking frame divisor (`Speed`; 1 when absent).
    pub speed: u32,
    pub toward: Vec<u32>,
    pub away: Vec<u32>,
    /// The third list, filled by `Turn` or `Loop` (the same list in the original,
    /// `animals.md` §7): turning frames for animals, the in-use loop for structures.
    pub third: Vec<u32>,
}

/// What a creature shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureFrame {
    /// A sprite from the definition (nothing is drawn if it doesn't exist).
    Sprite(u32),
    /// The still image 5000 + *N* in the season's look: the list the frame comes from is
    /// empty.
    Still,
}

impl Anim {
    pub fn new(def: &AnimDef) -> Self {
        let ids = |frames: Option<&Frames>| -> Vec<u32> {
            frames.map_or_else(Vec::new, |f| {
                f.iter().map(|n| def.base_id.saturating_add(n)).collect()
            })
        };
        // The parser refuses a definition with both keys, so at most one is set.
        let third = def.turn.as_ref().or(def.loop_frames.as_ref());
        Self {
            building: def.kind == Kind::Building,
            alt_still: def.alt_base,
            simple: def.simple.is_some_and(|s| s != 0),
            speed: def.speed.unwrap_or(1).max(1),
            toward: ids(def.toward.as_ref()),
            away: ids(def.away.as_ref()),
            third: ids(third),
        }
    }

    /// The frame an in-use facility shows (`visitors.md` §5): entry `frame` of `Toward`
    /// while arriving, of `Loop` while in use, of `Away` while leaving. `None` (nothing over
    /// the still) past the end of the list, or for "no frame".
    pub fn use_frame(&self, use_: InUse) -> Option<u32> {
        let list = match use_.phase {
            UsePhase::Arriving => &self.toward,
            UsePhase::Using => &self.third,
            UsePhase::Leaving => &self.away,
        };
        list.get(usize::from(use_.frame)).copied().filter(|&id| id != 0)
    }

    /// The frames an animal-kind definition plays on a fixed object (the fires): `Loop`,
    /// else `Toward`, else `Away`.
    pub fn idle_frames(&self) -> &[u32] {
        [&self.third, &self.toward, &self.away]
            .into_iter()
            .find(|l| !l.is_empty())
            .map_or(&[], Vec::as_slice)
    }

    /// The creature's frame for its motion and progress (`animals.md` §6, `visitors.md` §6).
    /// Mirroring is the motion's ([`Motion::mirrored`]).
    ///
    /// - Walking: phase *p* = *v* going SE or NE, 48 − *v* going SW or NW; the frame is
    ///   `Toward` (SE, SW) or `Away` (NE, NW) entry ⌊*p* / *S*⌋ mod length, or the still if
    ///   that list is empty.
    /// - Turning in state *s* at tick *c*, with *n* `Turn` entries and *m* = ⌊*n* / 4⌋:
    ///   entry *c* + group(*s*) · *m*. Without a `Turn` list (or if that entry names no
    ///   frame), the first entry of the list for the direction the turn ends in (`Toward`
    ///   ending SE or SW, else `Away`), or the still if that list is empty.
    pub fn creature_frame(&self, creature: &Creature) -> CreatureFrame {
        match creature.motion {
            Motion::Walking(dir) => {
                let v = u32::from(creature.progress);
                let back = 48u32.saturating_sub(v);
                let (list, p) = match dir {
                    Dir::Se => (&self.toward, v),
                    Dir::Sw => (&self.toward, back),
                    Dir::Nw => (&self.away, back),
                    Dir::Ne => (&self.away, v),
                };
                let len = u32::try_from(list.len()).unwrap_or(u32::MAX).max(1);
                let i = usize::try_from(p / self.speed % len).unwrap_or(0);
                list.get(i).map_or(CreatureFrame::Still, |&id| CreatureFrame::Sprite(id))
            }
            Motion::Turning { state, tick } => {
                let m = self.third.len() / 4;
                // The sim keeps the tick below max(m, 1); clamp so a stray value can't reach
                // the next group.
                let c = usize::from(tick).min(m.max(1) - 1);
                let turn = c + usize::from(state.group()) * m;
                if let Some(&id) = self.third.get(turn).filter(|&&id| id != 0) {
                    return CreatureFrame::Sprite(id);
                }
                let end =
                    if matches!(state.to(), Dir::Se | Dir::Sw) { &self.toward } else { &self.away };
                end.first().map_or(CreatureFrame::Still, |&id| CreatureFrame::Sprite(id))
            }
        }
    }
}

/// The frame of a looping list at `time`: one entry per `speed` ticks, offset per object so
/// that equal types don't move in lockstep. Only for idle animation the sim doesn't drive.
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

#[cfg(test)]
mod tests;

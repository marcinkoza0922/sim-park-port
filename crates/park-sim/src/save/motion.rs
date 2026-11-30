//! The encodings of creature motion and facility use in the save (layout in
//! `docs/design/sim.md`, Save format).

use super::{Reader, Writer, corrupt};
use crate::LoadError;
use crate::motion::{Motion, TurnState};
use crate::object::{ColourSet, InUse, UsePhase};
use crate::tile::Dir;

/// Motion u8 (0 walking, 1 turning), then the direction (0–3: NE, SE, SW, NW) or turning
/// state (1–8), then the tick within the turn (0 when walking).
pub fn write_motion(w: &mut Writer, motion: Motion) {
    let (kind, value, tick) = match motion {
        Motion::Walking(dir) => (0, dir_code(dir), 0),
        Motion::Turning { state, tick } => (1, state.number(), tick),
    };
    w.u8(kind);
    w.u8(value);
    w.u8(tick);
}

pub fn read_motion(r: &mut Reader<'_>) -> Result<Motion, LoadError> {
    let (kind, value, tick) = (r.u8()?, r.u8()?, r.u8()?);
    let bad = || corrupt(format!("creature motion {kind}/{value}/{tick}"));
    match kind {
        0 if tick == 0 => Dir::ALL.get(usize::from(value)).map(|&d| Motion::Walking(d)),
        1 => TurnState::new(value).map(|state| Motion::Turning { state, tick }),
        _ => None,
    }
    .ok_or_else(bad)
}

fn dir_code(dir: Dir) -> u8 {
    match dir {
        Dir::Ne => 0,
        Dir::Se => 1,
        Dir::Sw => 2,
        Dir::Nw => 3,
    }
}

/// A colour set u8, checked against [`ColourSet::COUNT`] on loading.
pub fn read_colours(r: &mut Reader<'_>) -> Result<ColourSet, LoadError> {
    let n = r.u8()?;
    if n < ColourSet::COUNT { Ok(ColourSet(n)) } else { Err(corrupt(format!("colour set {n}"))) }
}

/// In use u8, then colour set u8, phase u8 (0 arriving, 1 in use, 2 leaving, 3 reserved)
/// and frame u8, all 0 when free.
pub fn write_in_use(w: &mut Writer, in_use: Option<InUse>) {
    w.bool(in_use.is_some());
    let (colours, phase, frame) = in_use.map_or((0, 0, 0), |u| {
        let phase = match u.phase {
            UsePhase::Arriving => 0,
            UsePhase::Using => 1,
            UsePhase::Leaving => 2,
            UsePhase::Reserved => 3,
        };
        (u.colours.0, phase, u.frame)
    });
    w.u8(colours);
    w.u8(phase);
    w.u8(frame);
}

pub fn read_in_use(r: &mut Reader<'_>) -> Result<Option<InUse>, LoadError> {
    let in_use = r.bool()?;
    let colours = read_colours(r)?;
    let (phase, frame) = (r.u8()?, r.u8()?);
    let phase = match phase {
        0 => UsePhase::Arriving,
        1 => UsePhase::Using,
        2 => UsePhase::Leaving,
        3 => UsePhase::Reserved,
        v => return Err(corrupt(format!("use phase {v}"))),
    };
    if !in_use && (colours.0, phase, frame) != (0, UsePhase::Arriving, 0) {
        return Err(corrupt("use state on a free object"));
    }
    Ok(in_use.then_some(InUse { colours, phase, frame }))
}

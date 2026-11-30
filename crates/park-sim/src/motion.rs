//! What a creature is doing at a tick: walking in one of four directions or turning
//! (`animals.md` §2 and §5, `visitors.md` §3). There is no standing state: animals and
//! visitors are always walking or turning.

use crate::tile::Dir;

/// One of the eight turning states (R2's "facing values"; `animals.md` §5). Each is a
/// quarter turn from one walking direction to a perpendicular one; states 5–8 are the mirror
/// images of 4, 1, 2 and 3 and are drawn mirrored.
///
/// | State | From → to | Turn group |
/// |---|---|---|
/// | 1 | NE → SE | 0 |
/// | 2 | SE → SW | 1 |
/// | 3 | SW → NW | 2 |
/// | 4 | NW → NE | 3 |
/// | 5 | NE → NW | 3 |
/// | 6 | NW → SW | 0 |
/// | 7 | SW → SE | 1 |
/// | 8 | SE → NE | 2 |
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TurnState(u8);

/// (from, to, turn group) for states 1–8.
const TURNS: [(Dir, Dir, u8); 8] = [
    (Dir::Ne, Dir::Se, 0),
    (Dir::Se, Dir::Sw, 1),
    (Dir::Sw, Dir::Nw, 2),
    (Dir::Nw, Dir::Ne, 3),
    (Dir::Ne, Dir::Nw, 3),
    (Dir::Nw, Dir::Sw, 0),
    (Dir::Sw, Dir::Se, 1),
    (Dir::Se, Dir::Ne, 2),
];

impl TurnState {
    /// The eight states in order.
    pub const ALL: [Self; 8] =
        [Self(1), Self(2), Self(3), Self(4), Self(5), Self(6), Self(7), Self(8)];

    /// State `n`, 1–8.
    pub const fn new(n: u8) -> Option<Self> {
        if matches!(n, 1..=8) { Some(Self(n)) } else { None }
    }

    /// The state that turns from walking `from` to walking `to`; `None` unless they are
    /// perpendicular.
    pub fn between(from: Dir, to: Dir) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.from() == from && s.to() == to)
    }

    /// 1–8.
    pub const fn number(self) -> u8 {
        self.0
    }

    fn row(self) -> (Dir, Dir, u8) {
        let i = usize::from(self.0.saturating_sub(1));
        TURNS.get(i).copied().unwrap_or(TURNS[0])
    }

    /// The direction walked before the turn.
    pub fn from(self) -> Dir {
        self.row().0
    }

    /// The direction walked after the turn.
    pub fn to(self) -> Dir {
        self.row().1
    }

    /// The block of the `Turn` list the turn shows: 0 east, 1 south sweep, 2 west, 3 north
    /// sweep (`animals.md` §6).
    pub fn group(self) -> u8 {
        self.row().2
    }

    /// States 5–8 are drawn mirrored (side 1, `park-rendering.md` §8).
    pub const fn mirrored(self) -> bool {
        self.0 >= 5
    }
}

/// A creature's motion state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Motion {
    /// Walking in a direction: NE (−y), SE (+x), SW (+y) or NW (−x).
    Walking(Dir),
    /// Turning, `tick` ticks into the turn (from 0). A turn lasts max(*m*, 1) ticks, *m* the
    /// frames per turn of the species' `Turn` list (`animals.md` §5).
    Turning { state: TurnState, tick: u8 },
}

impl Motion {
    /// 0 or 1: walking along x is side 0, along y side 1; turning states 5–8 are side 1
    /// (`park-rendering.md` §8). Side-1 creatures are drawn mirrored.
    pub fn side(self) -> u8 {
        u8::from(self.mirrored())
    }

    pub fn mirrored(self) -> bool {
        match self {
            Self::Walking(dir) => matches!(dir, Dir::Ne | Dir::Sw),
            Self::Turning { state, .. } => state.mirrored(),
        }
    }

    /// The walking direction, or the one a turn ends in.
    pub fn heading(self) -> Dir {
        match self {
            Self::Walking(dir) => dir,
            Self::Turning { state, .. } => state.to(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_are_quarter_turns_with_r6s_groups() {
        let groups: Vec<u8> = TurnState::ALL.iter().map(|s| s.group()).collect();
        assert_eq!(groups, [0, 1, 2, 3, 3, 0, 1, 2]);
        for s in TurnState::ALL {
            assert_eq!(TurnState::between(s.from(), s.to()), Some(s));
            assert_ne!(s.from(), s.to());
            assert_ne!(s.from().opposite(), s.to(), "state {} is a quarter turn", s.number());
            assert_eq!(s.mirrored(), s.number() >= 5);
        }
        assert_eq!(TurnState::between(Dir::Ne, Dir::Sw), None);
        assert_eq!(TurnState::new(0), None);
        assert_eq!(TurnState::new(9), None);
        // Every ordered pair of perpendicular directions has exactly one state.
        let pairs = Dir::ALL
            .into_iter()
            .flat_map(|a| Dir::ALL.into_iter().map(move |b| (a, b)))
            .filter(|&(a, b)| a != b && a.opposite() != b);
        assert_eq!(pairs.filter_map(|(a, b)| TurnState::between(a, b)).count(), 8);
    }

    #[test]
    fn side_follows_the_axis_or_the_state() {
        assert_eq!(Motion::Walking(Dir::Se).side(), 0);
        assert_eq!(Motion::Walking(Dir::Nw).side(), 0);
        assert_eq!(Motion::Walking(Dir::Ne).side(), 1);
        assert_eq!(Motion::Walking(Dir::Sw).side(), 1);
        let turning = |n| Motion::Turning { state: TurnState::new(n).unwrap(), tick: 0 };
        assert_eq!(turning(4).side(), 0);
        assert_eq!(turning(5).side(), 1);
        assert_eq!(turning(2).heading(), Dir::Sw);
    }
}

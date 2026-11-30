//! Object types, instances, placed objects and creatures.

use crate::clock::Vegetation;
use crate::motion::Motion;
use crate::tile::Tile;

/// An object type: the object-table type number *N* (1–207). 0 is the built-in visitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectType(pub u16);

impl ObjectType {
    /// The visitor: not in the object table; animation definition group 30000.
    pub const VISITOR: Self = Self(0);
    /// "Dirt Path", special kind 1.
    pub const PATH: Self = Self(173);
    /// "Packed Earth": plain People Stuff in the table, but a ground covering.
    pub const PACKED_EARTH: Self = Self(174);
    /// The Water terrain tool, special kind 7.
    pub const WATER: Self = Self(175);
    /// Litter, special kind 8.
    pub const GARBAGE: Self = Self(188);
    /// The Garbage Dump, special kind 2 (5 × 5).
    pub const GARBAGE_DUMP: Self = Self(189);
    /// Fire (ground), (shrub) and (tree), special kind 3.
    pub const FIRE_GROUND: Self = Self(190);
    pub const FIRE_SHRUB: Self = Self(191);
    pub const FIRE_TREE: Self = Self(192);
    /// "Charred Ground": always drawn, even when its layer is hidden.
    pub const CHARRED_GROUND: Self = Self(193);
    /// Kudzu (ground) and (shrub), special kind 4.
    pub const KUDZU_GROUND: Self = Self(194);
    pub const KUDZU_SHRUB: Self = Self(195);
    /// The alien invasion's tile, special kind 5.
    pub const ALIEN_TILE: Self = Self(196);
    /// The three fire types, in table (visiting) order.
    pub const FIRES: [Self; 3] = [Self::FIRE_GROUND, Self::FIRE_SHRUB, Self::FIRE_TREE];

    /// One of the three fire types (190–192).
    pub fn is_fire(self) -> bool {
        Self::FIRES.contains(&self)
    }

    /// Dirt Path, Packed Earth and Garbage are ground coverings (`objects.md`, People Stuff
    /// step 4): they make a land tile developed but not occupied, placing one removes nothing
    /// standing on the tile, and creatures walk on them.
    pub fn is_ground_covering(self) -> bool {
        matches!(self, Self::PATH | Self::PACKED_EARTH | Self::GARBAGE)
    }
}

/// An instance handle for a placed object or a creature. Handles come from one counter,
/// increase in creation order and are never reused, so ordered collections keyed by them
/// iterate deterministically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(pub u32);

/// Which image set an object is drawn with (`park-rendering.md` §4). The renderer resolves
/// fallbacks (no autumn sprite → summer, and so on).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Look {
    /// 5000 + *N*.
    Green,
    /// 6000 + *N*.
    Autumn,
    /// 7000 + *N*.
    Winter,
    /// 4000 + *N*: a dead plant left on the map.
    Dead,
}

/// A fixed object: a plant, path, structure or special occupying a square footprint.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlacedObject {
    pub object_type: ObjectType,
    /// The footprint's west (left-hand on screen) corner: the footprint covers
    /// x = anchor.x … anchor.x + n − 1 and y = anchor.y − n + 1 … anchor.y.
    pub anchor: Tile,
    /// Side length *n* of the square footprint, at least 1.
    pub footprint: u8,
    /// A dead plant, drawn with its dead image.
    pub dead: bool,
    /// Paths only: the join mask ([`crate::Dir`] bits) choosing the path or bridge sprite.
    pub joins: u8,
    /// A facility animating a visit (arriving, in use or leaving; `visitors.md` §5): the
    /// renderer draws the phase's frame on top of the still.
    pub in_use: Option<InUse>,
}

impl PlacedObject {
    /// The image set for the park's vegetation state.
    pub fn look(&self, vegetation: Vegetation) -> Look {
        if self.dead {
            return Look::Dead;
        }
        match vegetation {
            Vegetation::Green => Look::Green,
            Vegetation::Autumn => Look::Autumn,
            Vegetation::Winter => Look::Winter,
        }
    }

    /// The footprint's tiles that are on the map.
    pub fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        let n = i32::from(self.footprint.max(1));
        let (ax, ay) = (self.anchor.x(), self.anchor.y());
        (0..n).flat_map(move |dy| (0..n).filter_map(move |dx| Tile::new(ax + dx, ay - dy)))
    }
}

/// A facility's visit in progress (`visitors.md` §5), or a fire's loop (`hazards.md` §2).
/// While a visitor is inside it is not in the park; the facility keeps its colour set and
/// puts a visitor back on its exit tile when the leaving frames end. "Free" is
/// `in_use: None`.
///
/// Fires use `Using` with `frame` the entry of their `Loop` list (one per tick, set by the
/// hazards subsystem); the renderer draws it without colour substitution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InUse {
    /// The colours of the visitor inside; set 0 for a rented Gazebo, which has no one inside,
    /// and for fires. While `Reserved`, the colours of the visitor walking in.
    pub colours: ColourSet,
    pub phase: UsePhase,
    /// The entry of the phase's frame list shown now, from 0. It advances one entry per tick
    /// (the type's `Speed` is not used). 0 while `Reserved`.
    pub frame: u8,
}

/// The states of a facility other than free (`visitors.md` §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UsePhase {
    /// A visitor at the entrance has set off into the footprint: drawn as the still, and
    /// blocked to other visitors.
    Reserved,
    /// The `Toward` frames, played once.
    Arriving,
    /// "In use": the `Loop` frames, repeated until the visitor leaves.
    Using,
    /// The `Away` frames, played once.
    Leaving,
}

/// A visitor's colour set *n* = 18 *a* + 3 *b* + *c*, 0–107 (`park-rendering.md` §9). Set 0
/// is special: a walking visitor with set 0 is drawn without colour substitution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColourSet(pub u8);

impl ColourSet {
    /// The number of sets; new visitors draw one uniformly (`visitors.md` §1).
    pub const COUNT: u8 = 108;
}

/// Progress along the track through a tile: 0 = centre of the NW neighbour, 24 = this tile's
/// centre, 48 = centre of the NE neighbour (`park-rendering.md` §8).
pub const PROGRESS_CENTRE: u8 = 24;
pub const PROGRESS_MAX: u8 = 48;

/// An animal or visitor.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Creature {
    /// [`ObjectType::VISITOR`] for visitors.
    pub object_type: ObjectType,
    pub tile: Tile,
    /// 0–48, see [`PROGRESS_CENTRE`].
    pub progress: u8,
    pub motion: Motion,
    /// Visitors only.
    pub colours: Option<ColourSet>,
}

impl Creature {
    /// 0 or 1; side-1 creatures are drawn mirrored (`park-rendering.md` §8).
    pub fn side(&self) -> u8 {
        self.motion.side()
    }

    pub fn is_visitor(&self) -> bool {
        self.object_type == ObjectType::VISITOR
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footprint_extends_toward_plus_x_and_minus_y() {
        let o = PlacedObject {
            object_type: ObjectType(176),
            anchor: Tile::new(10, 20).unwrap(),
            footprint: 2,
            dead: false,
            joins: 0,
            in_use: None,
        };
        let tiles: Vec<_> = o.tiles().map(|t| (t.x(), t.y())).collect();
        assert_eq!(tiles, [(10, 20), (11, 20), (10, 19), (11, 19)]);
        assert_eq!(o.look(Vegetation::Autumn), Look::Autumn);
    }

    #[test]
    fn ground_coverings_are_the_path_packed_earth_and_garbage() {
        let coverings: Vec<u16> =
            (0..=207).filter(|&n| ObjectType(n).is_ground_covering()).collect();
        assert_eq!(coverings, [173, 174, 188]);
    }
}

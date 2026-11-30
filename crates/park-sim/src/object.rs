//! Object types, instances, placed objects and creatures.

use crate::clock::Vegetation;
use crate::tile::Tile;

/// An object type: the object-table type number *N* (1–207). 0 is the built-in visitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectType(pub u16);

impl ObjectType {
    /// The visitor: not in the object table; animation definition group 30000.
    pub const VISITOR: Self = Self(0);
    /// "Dirt Path", special kind 1.
    pub const PATH: Self = Self(173);
    /// The Water terrain tool, special kind 7.
    pub const WATER: Self = Self(175);
    /// "Charred Ground": always drawn, even when its layer is hidden.
    pub const CHARRED_GROUND: Self = Self(193);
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
    /// A visitor is using it (wave 3): the renderer draws the in-use frame on top.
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

/// A visitor using a structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InUse {
    pub visitor: ObjectId,
    pub colours: ColourSet,
}

/// A visitor's colour set, 0–65 (`park-rendering.md` §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColourSet(pub u8);

impl ColourSet {
    pub const COUNT: u8 = 66;
}

/// Progress along the track through a tile: 0 = centre of the NW neighbour, 24 = this tile's
/// centre, 48 = centre of the NE neighbour (`park-rendering.md` §8).
pub const PROGRESS_CENTRE: u8 = 24;
pub const PROGRESS_MAX: u8 = 48;

/// Facing 1–8. 1–4 are side 0, 5–8 side 1 (drawn mirrored). What each value looks like is
/// R6's to settle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Facing(pub u8);

/// The axis a walking creature moves along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Axis {
    /// ±x: up-left or down-right on screen. Side 0.
    X,
    /// ±y: up-right or down-left. Side 1.
    Y,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Motion {
    Standing,
    Turning,
    /// Walking along an axis; `toward` is true when moving toward the viewer (+x or +y), which
    /// picks the `Toward` rather than the `Away` frame list.
    Walking {
        axis: Axis,
        toward: bool,
    },
}

/// An animal or visitor.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Creature {
    /// [`ObjectType::VISITOR`] for visitors.
    pub object_type: ObjectType,
    pub tile: Tile,
    /// 0–48, see [`PROGRESS_CENTRE`].
    pub progress: u8,
    pub facing: Facing,
    pub motion: Motion,
    /// Visitors only.
    pub colours: Option<ColourSet>,
}

impl Creature {
    /// 0 or 1; side-1 creatures are drawn mirrored (`park-rendering.md` §8).
    pub fn side(&self) -> u8 {
        match self.motion {
            Motion::Walking { axis: Axis::X, .. } => 0,
            Motion::Walking { axis: Axis::Y, .. } => 1,
            Motion::Standing | Motion::Turning => u8::from(self.facing.0 >= 5),
        }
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
    fn side_follows_axis_or_facing() {
        let mut c = Creature {
            object_type: ObjectType(110),
            tile: Tile::new(1, 1).unwrap(),
            progress: PROGRESS_CENTRE,
            facing: Facing(6),
            motion: Motion::Standing,
            colours: None,
        };
        assert_eq!(c.side(), 1);
        c.motion = Motion::Walking { axis: Axis::X, toward: true };
        assert_eq!(c.side(), 0);
    }
}

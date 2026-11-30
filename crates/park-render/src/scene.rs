//! The painter (`park-rendering.md` §5, §7, §8): every sprite of a region in drawing order,
//! as a list of [`Op`]s. Drawing runs the list forwards; picking runs it backwards, so both
//! agree on what is in front.

use park_sim::{
    Creature, Layers, Look, ObjectId, ObjectType, ParkView, PlacedObject, Tile, UsePhase,
    Vegetation,
};

use crate::anim::CreatureFrame;
use crate::art::{ArtTable, TypeArt};
use crate::blit::Rect;
use crate::camera::{Camera, HALF_TILE_H, HALF_TILE_W};
use crate::colours::Remap;
use crate::ids;

/// What a drawn sprite belongs to, for picking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    /// Terrain, map edge and hidden-layer markers: never picked.
    Ground,
    Object {
        id: ObjectId,
        category_byte: u8,
    },
    Creature {
        id: ObjectId,
        category_byte: u8,
        visitor: bool,
    },
}

/// One sprite to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Op {
    pub sprite: u32,
    pub x: i32,
    pub y: i32,
    pub mirrored: bool,
    /// Already intersected with the region being drawn.
    pub clip: Rect,
    pub remap: Remap,
    pub owner: Owner,
}

/// The creature's neighbour tiles in painting order, relative to the tile being painted.
const NEIGHBOURS: [(i32, i32); 5] = [(-1, 0), (0, -1), (0, 0), (1, 0), (0, 1)];

/// Everything the painter reads.
#[derive(Debug, Clone, Copy)]
pub struct Scene<'a> {
    pub art: &'a ArtTable,
    pub view: &'a ParkView,
    pub camera: &'a Camera,
}

impl Scene<'_> {
    /// Appends the ops for `region` (framebuffer pixels) to `out`, in painter order. The
    /// region is clipped to the viewport; tiles are covered with R2's margins.
    pub fn build(&self, region: Rect, out: &mut Vec<Op>) {
        let vp = self.camera.viewport;
        let clip = region.intersect(vp);
        if clip.is_empty() {
            return;
        }
        let (left, top) = (clip.x - vp.x, clip.y - vp.y);
        let (right, bottom) = (clip.right() - vp.x, clip.bottom() - vp.y);
        let (ox, oy) = self.camera.origin;
        let rows = top.div_euclid(HALF_TILE_H) - 3..=bottom.div_euclid(HALF_TILE_H) + 22;
        for r in rows {
            let cols = left.div_euclid(HALF_TILE_W) - 8..=right.div_euclid(HALF_TILE_W) + 5;
            for c in cols.filter(|c| (r + c).rem_euclid(2) == 0) {
                let (x, y) = (ox + i32::midpoint(r, c), oy + (r - c) / 2);
                self.tile(x, y, clip, out);
            }
        }
    }

    fn tile(&self, x: i32, y: i32, clip: Rect, out: &mut Vec<Op>) {
        let (ax, ay) = self.camera.anchor(x, y);
        let ground = |sprite, mirrored| Op {
            sprite,
            x: ax,
            y: ay,
            mirrored,
            clip,
            remap: Remap::None,
            owner: Owner::Ground,
        };
        match Tile::new(x, y) {
            None => {
                // Off-map positions get the filler and edge sprites only: creatures are
                // gathered only when an on-map tile is painted, so a creature's pieces that
                // belong to an off-map tile are never drawn (§8; R12).
                let (sprite, mirrored) = ids::edge(x, y);
                out.push(ground(sprite, mirrored));
                return;
            }
            Some(tile) => {
                let occupant = self.view.object_at(tile);
                let terrain = self.view.terrain(tile);
                if let Some(sprite) =
                    ids::terrain(terrain, self.view.cold_level, occupant.is_none())
                {
                    out.push(ground(sprite, false));
                }
                if let Some(id) = occupant {
                    self.fixed_object(tile, id, clip, out);
                }
            }
        }
        for (dx, dy) in NEIGHBOURS {
            let Some(source) = Tile::new(x + dx, y + dy) else { continue };
            for &id in self.view.creatures_on(source) {
                if let Some(creature) = self.view.creature(id) {
                    self.creature(id, creature, (dx, dy), clip, out);
                }
            }
        }
    }

    fn fixed_object(&self, tile: Tile, id: ObjectId, clip: Rect, out: &mut Vec<Op>) {
        let Some(object) = self.view.object(id) else { return };
        let art = self.art.get(object.object_type);
        let category_byte = art.category_byte;
        let always = object.object_type == ObjectType::CHARRED_GROUND;
        if !always && !shown_object(self.view.layers, category_byte) {
            if let Some(marker) = ids::marker(category_byte) {
                let (x, y) = self.camera.anchor(tile.x(), tile.y());
                out.push(Op {
                    sprite: marker,
                    x,
                    y,
                    mirrored: false,
                    clip,
                    remap: Remap::None,
                    owner: Owner::Ground,
                });
            }
            return;
        }
        if tile != object.anchor {
            return;
        }
        let (x, y) = object_position(self.camera, object, art);
        let owner = Owner::Object { id, category_byte };
        let op = |sprite, remap| Op { sprite, x, y, mirrored: false, clip, remap, owner };
        if art.is_path() {
            out.push(op(ids::path(self.view.level(object.anchor), object.joins), Remap::None));
            return;
        }
        let still = art.still(object.look(self.view.vegetation));
        match (&art.anim, object.in_use) {
            // Reserved: a visitor is walking in, the facility still shows its still.
            (_, Some(use_)) if use_.phase == UsePhase::Reserved => {
                out.push(op(still, Remap::None));
            }
            // A visit in progress: the still (or the `AltBase` sprite), then the
            // phase's frame in the visitor's colours (`visitors.md` §5). A fire: its loop
            // entry, uncoloured.
            (Some(anim), Some(use_)) if !object.dead => {
                out.push(op(anim.alt_still.unwrap_or(still), Remap::None));
                if let Some(frame) = anim.use_frame(use_) {
                    let remap = if art.is_fire() {
                        Remap::None
                    } else {
                        Remap::Visitor { set: use_.colours, cheat: self.view.beauregard }
                    };
                    out.push(op(frame, remap));
                }
            }
            // Animal-kind definitions on fixed objects (the fires) not yet animated by the
            // sim: the loop's first entry.
            (Some(anim), None) if !anim.building && !object.dead => {
                out.push(op(still, Remap::None));
                if let Some(frame) = anim.first_idle_frame() {
                    out.push(op(frame, Remap::None));
                }
            }
            _ => out.push(op(still, Remap::None)),
        }
    }

    fn creature(
        &self,
        id: ObjectId,
        creature: &Creature,
        rel: (i32, i32),
        clip: Rect,
        out: &mut Vec<Op>,
    ) {
        let art = self.art.get(creature.object_type);
        let visitor = creature.is_visitor();
        if !shown_creature(self.view.layers, visitor, art.category_byte) {
            return;
        }
        let side = creature.side();
        let (tx, ty) = self.camera.anchor(creature.tile.x(), creature.tile.y());
        let band = if art.simple() || visitor {
            (rel == (0, 0)).then_some(clip)
        } else {
            band(rel, side).map(|(lo, hi)| Rect::new(tx + lo, clip.y, hi - lo + 1, clip.height))
        };
        let Some(band) = band.map(|b| b.intersect(clip)).filter(|b| !b.is_empty()) else {
            return;
        };
        let sprite = creature_sprite(art, creature, self.view.vegetation);
        let (dx, dy) = progress_offset(creature.progress);
        let remap = if visitor {
            Remap::for_walker(creature.colours, self.view.beauregard)
        } else {
            Remap::None
        };
        out.push(Op {
            sprite,
            x: tx + dx,
            y: ty + dy,
            mirrored: creature.motion.mirrored(),
            clip: band,
            remap,
            owner: Owner::Creature { id, category_byte: art.category_byte, visitor },
        });
    }
}

/// No category bit set (the low seven bits are clear): the visitor, or a type missing from
/// the object table.
fn uncategorised(category_byte: u8) -> bool {
    category_byte.trailing_zeros() >= 7
}

/// Whether a fixed object is drawn under `layers`. Types without a category are always shown.
pub fn shown_object(layers: Layers, category_byte: u8) -> bool {
    uncategorised(category_byte) || layers.shows(category_byte)
}

/// Whether a creature is drawn under `layers`. Types without a category are always shown.
pub fn shown_creature(layers: Layers, visitor: bool, category_byte: u8) -> bool {
    if visitor {
        layers.shows_visitors()
    } else {
        uncategorised(category_byte) || layers.shows(category_byte)
    }
}

/// Where a fixed object is drawn: its anchor tile's anchor, plus (40(*n* − 1), 21(*n* − 1))
/// for a multi-tile facility (`park-rendering.md` §7).
pub fn object_position(camera: &Camera, object: &PlacedObject, art: &TypeArt) -> (i32, i32) {
    let (x, y) = camera.anchor(object.anchor.x(), object.anchor.y());
    let n = i32::from(object.footprint.max(1));
    if art.is_plant() || n == 1 {
        (x, y)
    } else {
        (x + HALF_TILE_W * (n - 1), y + HALF_TILE_H * (n - 1))
    }
}

/// The sub-tile offset for progress *v* (`park-rendering.md` §8).
pub fn progress_offset(progress: u8) -> (i32, i32) {
    let v = i32::from(progress);
    ((5 * v - 120) / 3, -(7 * (v - 24).abs() / 8))
}

/// The strip of a side-`side` creature drawn with a neighbouring tile: inclusive screen
/// columns relative to the creature's tile anchor x (`park-rendering.md` §8). `rel` is the
/// creature's tile minus the painted tile; `None` where nothing is drawn.
pub fn band(rel: (i32, i32), side: u8) -> Option<(i32, i32)> {
    match (rel, side) {
        // Painted with (x + 1, y): the creature is at the painted tile's (−1, 0).
        ((-1, 0), 0) => Some((0, 119)),
        // Painted with (x, y + 1).
        ((0, -1), 1) => Some((-120, -1)),
        ((0, 0), 0) => Some((-40, -1)),
        ((0, 0), _) => Some((0, 39)),
        // Painted with (x − 1, y).
        ((1, 0), 0) => Some((-120, -41)),
        // Painted with (x, y − 1).
        ((0, 1), 1) => Some((40, 119)),
        _ => None,
    }
}

/// The creature's sprite: its frame for its motion and progress (`animals.md` §6), or the
/// season's still image without a definition or when the list it needs is empty.
fn creature_sprite(art: &TypeArt, creature: &Creature, vegetation: Vegetation) -> u32 {
    let look = match vegetation {
        Vegetation::Green => Look::Green,
        Vegetation::Autumn => Look::Autumn,
        Vegetation::Winter => Look::Winter,
    };
    match art.anim.as_ref().map(|a| a.creature_frame(creature)) {
        Some(CreatureFrame::Sprite(id)) => id,
        Some(CreatureFrame::Still) | None => art.still(look),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_track_hits_the_neighbour_anchors() {
        assert_eq!(progress_offset(0), (-40, -21));
        assert_eq!(progress_offset(24), (0, 0));
        assert_eq!(progress_offset(48), (40, -21));
        assert_eq!(progress_offset(12), (-20, -10));
        assert_eq!(progress_offset(13), (-18, -9));
    }

    #[test]
    fn bands_cover_240_pixels_per_side() {
        for side in [0, 1] {
            let mut covered: Vec<(i32, i32)> =
                NEIGHBOURS.iter().filter_map(|&rel| band(rel, side)).collect();
            covered.sort_unstable();
            assert_eq!(covered.len(), 3, "side {side}");
            assert_eq!(covered[0].0, -120);
            assert_eq!(covered[2].1, 119);
            for pair in covered.windows(2) {
                assert_eq!(pair[0].1 + 1, pair[1].0, "contiguous for side {side}");
            }
        }
    }
}

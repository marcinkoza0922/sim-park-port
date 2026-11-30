//! A hand-built showcase park for examples and golden tests, until the sim's map generator
//! lands: ponds with shallow and deep water, paths with a bridge and a joined entrance,
//! plants of every category (some dead), structures in each phase of a visit, fires, animals
//! and visitors walking and turning, and visitors in several colour sets (set 0 among them).
//!
//! Also the two terrain-and-path rules the showcase needs, written the way R2 §3 and R4
//! describe them. The sim owns the real versions; these are for hand-built views.

use park_assets::GameData;
use park_sim::{
    ColourSet, Creature, Dir, InUse, Level, Motion, ObjectId, ObjectType, ParkView, PlacedObject,
    TILE_COUNT, Terrain, Tile, TurnState, UsePhase,
};

/// The showcase is laid out around this tile.
pub const CENTRE: (i32, i32) = (64, 64);

/// The view origin that centres the showcase in a 640 × 480 view.
pub const ORIGIN: (i32, i32) = (CENTRE.0 - 9, CENTRE.1 - 2);

/// Recomputes every water edge mask (`park-rendering.md` §3): on deep water, sides whose
/// neighbour isn't deep; on shallow water, sides whose neighbour is land. Neighbours are
/// taken in storage order, so the west and east edges wrap to the previous and next row, as
/// the original's generator does; nothing is set past the first and last rows.
pub fn compute_edges(view: &mut ParkView) {
    for tile in Tile::all() {
        let level = view.level(tile);
        let i = tile.index();
        let neighbours = [i.checked_sub(128), Some(i + 1), Some(i + 128), i.checked_sub(1)];
        let mut edges = 0;
        for (bit, n) in [1u8, 2, 4, 8].into_iter().zip(neighbours) {
            let Some(n) = n.filter(|&n| n < TILE_COUNT).and_then(Tile::from_index) else {
                continue;
            };
            let other = view.level(n);
            let set = match level {
                Level::Deep => other != Level::Deep,
                Level::Shallow => other == Level::Land,
                Level::Land => false,
            };
            if set {
                edges |= bit;
            }
        }
        let terrain = view.terrain(tile);
        view.set_terrain(tile, Terrain { edges, ..terrain });
    }
}

/// The entrance tile of a structure: its `EntryTile` (or the object table's entrance) from
/// the footprint anchor.
pub fn entrance(data: &GameData, object: &PlacedObject) -> Option<Tile> {
    let n = object.object_type.0;
    let offset =
        data.anim_def_for(n).and_then(|d| d.entry_tile).map(|e| (e.x, e.y)).or_else(|| {
            let s = data.objects().get(n)?.body.structure()?.entrance()?;
            Some((i32::from(s.0), i32::from(s.1)))
        })?;
    object.anchor.offset(offset.0, offset.1)
}

/// Recomputes every path's join mask (`objects.md`, Paths and bridges): a side joins when
/// its neighbour is a path, or a structure whose entrance is this tile.
pub fn compute_joins(view: &mut ParkView, data: &GameData) {
    let paths: Vec<(ObjectId, Tile)> = view
        .objects()
        .filter(|(_, o)| o.object_type == ObjectType::PATH)
        .map(|(id, o)| (id, o.anchor))
        .collect();
    for (id, tile) in paths {
        let mut joins = 0;
        for dir in Dir::ALL {
            let Some(other) = tile.neighbour(dir).and_then(|t| view.object_at(t)) else { continue };
            let Some(o) = view.object(other) else { continue };
            if o.object_type == ObjectType::PATH || entrance(data, o) == Some(tile) {
                joins |= dir.bit();
            }
        }
        view.edit_object(id, |s| s.joins = joins);
    }
}

fn at(u: i32, v: i32) -> Option<Tile> {
    Tile::new(CENTRE.0 + u, CENTRE.1 + v)
}

/// Places type `n` with its footprint from the object table; returns its handle if it fits.
fn place(view: &mut ParkView, data: &GameData, n: u16, u: i32, v: i32) -> Option<ObjectId> {
    let footprint = data
        .objects()
        .get(n)
        .and_then(|r| r.body.structure())
        .map_or(1, park_formats::object_table::Structure::side);
    let object = PlacedObject {
        object_type: ObjectType(n),
        anchor: at(u, v)?,
        footprint,
        dead: false,
        joins: 0,
        in_use: None,
    };
    view.insert_object(object).ok()
}

fn creature(n: u16, u: i32, v: i32, progress: u8, motion: Motion) -> Option<Creature> {
    Some(Creature {
        object_type: ObjectType(n),
        tile: at(u, v)?,
        progress,
        motion,
        colours: (n == 0).then_some(ColourSet(0)),
    })
}

const fn walk(dir: Dir) -> Motion {
    Motion::Walking(dir)
}

fn turn(state: u8, tick: u8) -> Motion {
    let state = TurnState::new(state).unwrap_or(TurnState::ALL[0]);
    Motion::Turning { state, tick }
}

/// The showcase park. Seasons, cold level and layers are left at their defaults; set them
/// on the result.
pub fn showcase(data: &GameData) -> ParkView {
    let mut view = ParkView::new();
    view.name = "Showcase".into();
    view.start_origin = ORIGIN;
    // Screen layout: tile (u, v) from the centre is at column u − v, row u + v (40 and
    // 21 px). The view shows columns −7…9 and rows −11…11.
    // A pond: a deep 3 × 3 core in a shallow ring, and a one-tile deep hole by the fires.
    for (u0, u1, v0, v1, level) in [
        (-5, -1, 1, 5, Level::Shallow),
        (-4, -2, 2, 4, Level::Deep),
        (2, 4, -7, -5, Level::Shallow),
        (3, 3, -6, -6, Level::Deep),
    ] {
        for (u, v) in (u0..=u1).flat_map(|u| (v0..=v1).map(move |v| (u, v))) {
            if let Some(t) = at(u, v) {
                view.set_terrain(t, Terrain { level, moist: true, edges: 0 });
            }
        }
    }
    compute_edges(&mut view);
    // Paths: one crossing the pond on a bridge, one along v = −1 past the swingset's
    // entrance (its EntryTile (0, 1) lands on (1, −1)) to the hot-dog stand's.
    for v in -1..=7 {
        place(&mut view, data, ObjectType::PATH.0, -3, v);
    }
    for u in -2..=4 {
        place(&mut view, data, ObjectType::PATH.0, u, -1);
    }
    let swings = place(&mut view, data, 177, 1, -2);
    let hot_dog = place(&mut view, data, 180, 5, -1);
    let carousel = place(&mut view, data, 181, 0, 5);
    let gazebo = place(&mut view, data, 178, 6, 2);
    place(&mut view, data, 187, -1, -2);
    // Visits in each phase, one in a shirt from the sets past 65, and a rented gazebo (set
    // 0, still substituted).
    for (id, set, phase, frame) in [
        (swings, 7, UsePhase::Using, 2),
        (carousel, 94, UsePhase::Using, 5),
        (hot_dog, 61, UsePhase::Arriving, 1),
        (gazebo, 0, UsePhase::Leaving, 2),
    ] {
        let Some(id) = id else { continue };
        let use_ = InUse { colours: ColourSet(set), phase, frame };
        view.edit_object(id, |s| s.in_use = Some(use_));
    }
    // Fires (at two positions of their loop) and their aftermath.
    for (n, u, frame) in [(190, 4, 0), (192, 5, 2)] {
        if let Some(id) = place(&mut view, data, n, u, -4) {
            let use_ = InUse { colours: ColourSet(0), phase: UsePhase::Using, frame };
            view.edit_object(id, |s| s.in_use = Some(use_));
        }
    }
    place(&mut view, data, 193, 6, -3);
    // Plants in screen rows: shrubs at the back, trees (every third dead), flowers in
    // front, water plants in the pond.
    let rows: [(i32, &[u16]); 3] = [
        (-10, &[58, 60, 62, 64, 66, 68, 70, 72]),
        (-7, &[3, 6, 9, 12, 15, 18, 21, 24, 27]),
        (10, &[77, 78, 80, 81, 83, 85, 87, 89]),
    ];
    for (row, types) in rows {
        let first = if row % 2 == 0 { -6 } else { -7 };
        for (i, &n) in types.iter().enumerate() {
            let col = first + 2 * i32::try_from(i).unwrap_or(0);
            let id = place(&mut view, data, n, i32::midpoint(row, col), (row - col) / 2);
            if let Some(id) = id.filter(|_| n < 58 && i % 3 == 1) {
                view.edit_object(id, |s| s.dead = true);
            }
        }
    }
    place(&mut view, data, 79, -5, 3);
    place(&mut view, data, 100, -4, 2);
    compute_joins(&mut view, data);
    // Creatures: visitors on the paths, animals among the trees and in the pond.
    // The first visitor has colour set 0, drawn without substitution.
    let creatures = [
        creature(0, -3, 3, 30, walk(Dir::Sw)),
        creature(0, -3, 6, 30, walk(Dir::Ne)),
        creature(0, 0, -1, 9, walk(Dir::Se)),
        creature(0, 3, -1, 24, walk(Dir::Nw)),
        creature(0, -2, -1, 24, turn(2, 0)),
        creature(101, -4, -2, 24, walk(Dir::Se)),
        creature(101, 0, -6, 40, walk(Dir::Ne)),
        creature(110, 2, -4, 24, turn(3, 1)),
        creature(123, -3, -3, 24, turn(7, 0)),
        creature(130, -1, -5, 24, walk(Dir::Se)),
        creature(144, 5, -6, 30, walk(Dir::Sw)),
        creature(157, -5, 2, 24, walk(Dir::Nw)),
        creature(206, -2, 4, 34, walk(Dir::Ne)),
        creature(171, 7, 0, 24, turn(5, 0)),
    ];
    for (i, c) in creatures.into_iter().flatten().enumerate() {
        let set = |_| ColourSet(u8::try_from(i * 25 % usize::from(ColourSet::COUNT)).unwrap_or(0));
        let colours = c.colours.map(set);
        view.insert_creature(Creature { colours, ..c });
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_follow_the_rule_and_wrap_rows() {
        let mut view = ParkView::new();
        let deep =
            |x, y| (Tile::new(x, y).unwrap(), Terrain { level: Level::Deep, ..Terrain::default() });
        for (t, terrain) in [deep(0, 5), deep(10, 10), deep(11, 10)] {
            view.set_terrain(t, terrain);
        }
        let shallow = Tile::new(10, 11).unwrap();
        view.set_terrain(shallow, Terrain { level: Level::Shallow, ..Terrain::default() });
        compute_edges(&mut view);
        let edges = |x, y| view.terrain(Tile::new(x, y).unwrap()).edges;
        // (10, 10): deep to the SE, so NE, SW (shallow, not deep) and NW are edges.
        assert_eq!(edges(10, 10), 1 | 4 | 8);
        assert_eq!(edges(11, 10), 1 | 2 | 4);
        // Shallow next to deep (NE) and land elsewhere.
        assert_eq!(edges(10, 11), 2 | 4 | 8);
        // x = 0: the NW neighbour is (127, 4), land, so the bit is set by the wrap.
        assert_eq!(edges(0, 5), 15);
        assert_eq!(edges(5, 5), 0);
    }

    #[test]
    fn showcase_builds_on_synthetic_data() {
        let data = crate::synthetic::game_data().unwrap();
        let view = showcase(&data);
        assert!(view.objects().count() > 50);
        assert!(view.creatures().count() >= 12);
        let bridge = view.object_at(at(-3, 3).unwrap()).and_then(|id| view.object(id)).unwrap();
        assert_eq!(bridge.joins, 1 | 4, "a straight bridge along y");
        let entrance = view.object_at(at(1, -1).unwrap()).and_then(|id| view.object(id)).unwrap();
        assert_eq!(entrance.joins, 2 | 8 | 1, "path joins both neighbours and the swingset");
    }
}

//! Random terrain ("New map", `park-rendering.md` §13) and a new park's start origin (§11).

use crate::rng::Rng;
use crate::tile::{Dir, Level, MAP_SIZE, TILE_COUNT, Terrain, Tile};

const N: usize = 128;
/// Below this height a tile is deep water.
const DEEP_BELOW: u8 = 60;
/// Below this (and not deep) a tile is shallow water.
const SHALLOW_BELOW: u8 = 75;
/// Land below this height starts moist (R2's "soil bit", `plants.md` §7).
const MOIST_BELOW: u8 = 110;

/// A new random map: midpoint-displacement heights, classified into land, shallow and deep
/// water, with the stored edge masks (including the generator's row-wrap quirk). Water and
/// land below height 110 start moist (`plants.md` §7).
pub fn generate(rng: &mut Rng) -> Vec<Terrain> {
    let heights = heights(rng);
    classify(&heights)
}

/// Heights 1–255 for every tile, in row-major order.
pub fn heights(rng: &mut Rng) -> Vec<u8> {
    let mut h = vec![0u8; TILE_COUNT];
    let last = N - 1;
    for (x, y) in [(0, 0), (last, 0), (0, last), (last, last)] {
        let v = 98 + rng.below(61);
        set(&mut h, x, y, i32::try_from(v).unwrap_or(98));
    }
    refine(&mut h, rng, 0, 0, last, last);
    h
}

fn get(h: &[u8], x: usize, y: usize) -> i32 {
    i32::from(h.get(y * N + x).copied().unwrap_or(0))
}

fn set(h: &mut [u8], x: usize, y: usize, v: i32) {
    if let Some(slot) = h.get_mut(y * N + x) {
        *slot = u8::try_from(v.clamp(1, 255)).unwrap_or(1);
    }
}

/// Sets (`x`, `y`) to `base` + 2 · (rand(2·`span` + 1) − `span`), only if it is still 0.
fn displace(h: &mut [u8], rng: &mut Rng, x: usize, y: usize, base: i32, span: usize) {
    if get(h, x, y) != 0 {
        return;
    }
    let span = i32::try_from(span).unwrap_or(0);
    let r = i32::try_from(rng.below(u32::try_from(2 * span + 1).unwrap_or(1))).unwrap_or(0);
    set(h, x, y, base + 2 * (r - span));
}

fn refine(h: &mut [u8], rng: &mut Rng, x0: usize, y0: usize, x1: usize, y1: usize) {
    let (sx, sy) = (x1 - x0, y1 - y0);
    let (mx, my) = (usize::midpoint(x0, x1), usize::midpoint(y0, y1));
    let (tl, tr, bl, br) = (get(h, x0, y0), get(h, x1, y0), get(h, x0, y1), get(h, x1, y1));
    displace(h, rng, x0, my, (tl + bl).div_euclid(2), sx);
    displace(h, rng, x1, my, (tr + br).div_euclid(2), sx);
    displace(h, rng, mx, y0, (tl + tr).div_euclid(2), sy);
    displace(h, rng, mx, y1, (bl + br).div_euclid(2), sy);
    displace(h, rng, mx, my, (tl + tr + bl + br).div_euclid(4), sx);
    if sx >= 3 || sy >= 3 {
        refine(h, rng, x0, y0, mx, my);
        refine(h, rng, mx, y0, x1, my);
        refine(h, rng, x0, my, mx, y1);
        refine(h, rng, mx, my, x1, y1);
    }
}

/// Classifies heights tile by tile in row order. "Previous" is the tile before in storage
/// order, so at x = 0 it is the last tile of the row above.
pub fn classify(heights: &[u8]) -> Vec<Terrain> {
    let mut levels = vec![Level::Land; TILE_COUNT];
    let mut moist = vec![false; TILE_COUNT];
    for i in 0..TILE_COUNT {
        let height = heights.get(i).copied().unwrap_or(0);
        let prev = i.checked_sub(1);
        let above = i.checked_sub(N);
        let level_of = |levels: &[Level], j: Option<usize>| j.and_then(|j| levels.get(j).copied());
        let level = if height < DEEP_BELOW {
            for j in [prev, above].into_iter().flatten() {
                if let Some(l) = levels.get_mut(j).filter(|l| **l == Level::Land) {
                    *l = Level::Shallow;
                    if let Some(s) = moist.get_mut(j) {
                        *s = true;
                    }
                }
            }
            Level::Deep
        } else if height < SHALLOW_BELOW
            || [prev, above].into_iter().any(|j| level_of(&levels, j) == Some(Level::Deep))
        {
            Level::Shallow
        } else {
            Level::Land
        };
        if let (Some(l), Some(s)) = (levels.get_mut(i), moist.get_mut(i)) {
            *l = level;
            *s = level != Level::Land || height < MOIST_BELOW;
        }
    }
    (0..TILE_COUNT)
        .map(|i| {
            let level = levels.get(i).copied().unwrap_or_default();
            Terrain {
                level,
                edges: generator_edges(&levels, i),
                moist: moist.get(i).copied().unwrap_or(false),
            }
        })
        .collect()
}

/// The edge mask as the generator stores it: NE and SW sides off the map are never set, and
/// the NW and SE neighbours are the previous and next tiles in storage order (so they wrap
/// between rows at x = 0 and x = 127).
fn generator_edges(levels: &[Level], i: usize) -> u8 {
    let Some(&level) = levels.get(i) else { return 0 };
    let neighbour = |dir: Dir| -> Option<Level> {
        let j = match dir {
            Dir::Ne => i.checked_sub(N)?,
            Dir::Sw => i + N,
            Dir::Nw => i.checked_sub(1)?,
            Dir::Se => i + 1,
        };
        levels.get(j).copied()
    };
    edge_mask(level, neighbour)
}

/// The edge mask of a tile at `level` given its neighbours' levels (`None` = no neighbour):
/// on deep water the sides whose neighbour isn't deep, on shallow water the sides whose
/// neighbour is land, 0 on land.
pub fn edge_mask(level: Level, neighbour: impl Fn(Dir) -> Option<Level>) -> u8 {
    Dir::ALL
        .into_iter()
        .filter(|&d| match (level, neighbour(d)) {
            (Level::Deep, Some(n)) => n != Level::Deep,
            (Level::Shallow, Some(n)) => n == Level::Land,
            _ => false,
        })
        .fold(0, |m, d| m | d.bit())
}

/// The view origin for a new park (§11): up to 100 random candidates, scored by how many
/// of four probe tiles are land; the first strictly best wins, and a perfect score stops the
/// search. (60, 60) if no candidate sees any land.
pub fn start_origin(rng: &mut Rng, level: impl Fn(Tile) -> Level) -> (i32, i32) {
    let span = u32::try_from(MAP_SIZE - 24).unwrap_or(104);
    let mut best: Option<(u32, (i32, i32))> = None;
    for _ in 0..100 {
        let x = i32::try_from(rng.below(span)).unwrap_or(0);
        let y = i32::try_from(rng.below(span)).unwrap_or(0);
        let probes = [(x, y + 12), (x + 12, y), (x + 12, y + 24), (x + 24, y + 12)];
        let count = probes
            .into_iter()
            .filter(|&(px, py)| Tile::new(px, py).is_some_and(|t| level(t) == Level::Land))
            .count();
        let count = u32::try_from(count).unwrap_or(0);
        if count > best.map_or(0, |b| b.0) {
            best = Some((count, (x, y + 12)));
        }
        if count == 4 {
            break;
        }
    }
    best.map_or((60, 60), |b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(x: i32, y: i32) -> Tile {
        Tile::new(x, y).unwrap()
    }

    #[test]
    fn every_height_is_set_and_corners_in_range() {
        for seed in [0, 1, 12_345, u32::MAX] {
            let h = heights(&mut Rng::new(seed));
            assert!(h.iter().all(|&v| v >= 1), "seed {seed}");
            for i in [0, 127, 127 * 128, TILE_COUNT - 1] {
                assert!((98..=158).contains(&h[i]), "corner {i} = {}", h[i]);
            }
        }
    }

    #[test]
    fn generation_is_deterministic_per_seed() {
        let a = generate(&mut Rng::new(5));
        assert_eq!(a, generate(&mut Rng::new(5)));
        assert_ne!(a, generate(&mut Rng::new(6)));
    }

    #[test]
    fn classification_thresholds_and_neighbour_rules() {
        let mut h = vec![200u8; TILE_COUNT];
        h[0] = 100; // land below 110: moist
        h[1] = 70; // shallow
        h[3] = 50; // deep: its previous tile (2) and nothing above become shallow
        h[128 + 3] = 90; // land below deep → shallow
        h[128 + 4] = 120; // land, previous is shallow → stays land, dry
        h[128 + 6] = 109; // the last moist height
        h[128 + 7] = 110; // the first dry one
        let t = classify(&h);
        assert_eq!((t[0].level, t[0].moist), (Level::Land, true));
        assert_eq!((t[1].level, t[1].moist), (Level::Shallow, true));
        assert_eq!((t[2].level, t[2].moist), (Level::Shallow, true), "high land made shallow");
        assert_eq!((t[3].level, t[3].moist), (Level::Deep, true));
        assert_eq!(t[4].level, Level::Shallow, "next to deep");
        assert_eq!(t[128 + 3].level, Level::Shallow);
        assert_eq!((t[128 + 4].level, t[128 + 4].moist), (Level::Land, false));
        assert_eq!((t[128 + 6].level, t[128 + 6].moist), (Level::Land, true));
        assert_eq!((t[128 + 7].level, t[128 + 7].moist), (Level::Land, false));
        assert!(!t[5].moist, "height 200");
        // Deep at 3: NE off the map (never set); SE (4) shallow, SW (131) shallow, NW (2)
        // shallow.
        assert_eq!(t[3].edges, 2 | 4 | 8);
        // Shallow at 2: land on the SW side only (tile 1 is shallow, 130 is land).
        assert_eq!(t[2].edges, 4);
    }

    #[test]
    fn generated_maps_are_moist_on_water_and_low_land() {
        for seed in [3, 99, 2024] {
            let h = heights(&mut Rng::new(seed));
            let t = classify(&h);
            let (mut moist_land, mut dry_land) = (0, 0);
            for (terrain, &height) in t.iter().zip(&h) {
                if terrain.level.is_water() {
                    assert!(terrain.moist, "seed {seed}: water is moist");
                } else if terrain.moist {
                    assert!(height < 110, "seed {seed}: moist land at height {height}");
                    moist_land += 1;
                } else {
                    assert!(height >= 110, "seed {seed}: dry land at height {height}");
                    dry_land += 1;
                }
            }
            assert!(moist_land > 0 && dry_land > 0, "seed {seed}: {moist_land} / {dry_land}");
        }
    }

    #[test]
    fn deep_never_touches_land_along_an_edge() {
        for seed in [3, 99, 2024] {
            let t = classify(&heights(&mut Rng::new(seed)));
            for a in Tile::all() {
                for d in Dir::ALL {
                    let Some(b) = a.neighbour(d) else { continue };
                    let pair = (t[a.index()].level, t[b.index()].level);
                    assert_ne!(pair, (Level::Deep, Level::Land), "seed {seed} at {a:?} {d:?}");
                }
            }
        }
    }

    #[test]
    fn row_wrap_quirk_in_generator_edges() {
        let mut h = vec![200u8; TILE_COUNT];
        h[127] = 50; // deep at the end of row 0, its "next" tile is (0, 1)
        h[128] = 70; // shallow at the start of row 1
        let t = classify(&h);
        assert_eq!(t[127].level, Level::Deep);
        assert_eq!(t[127].edges & Dir::Se.bit(), Dir::Se.bit(), "wraps to (0, 1)");
        assert_eq!(t[128].edges & Dir::Nw.bit(), 0, "NW of (0, 1) is (127, 0): deep, not land");
    }

    #[test]
    fn start_origin_prefers_the_first_best_candidate() {
        let all_land = start_origin(&mut Rng::new(1), |_| Level::Land);
        let mut rng = Rng::new(1);
        let (x, y) = (rng.below(104), rng.below(104));
        assert_eq!(all_land, (i32::try_from(x).unwrap(), i32::try_from(y).unwrap() + 12));
        assert_eq!(start_origin(&mut Rng::new(1), |_| Level::Deep), (60, 60));
        // Only one land tile: the origin must see it.
        let target = tile(40, 52);
        let (ox, oy) =
            start_origin(
                &mut Rng::new(9),
                |t| {
                    if t == target { Level::Land } else { Level::Shallow }
                },
            );
        let y = oy - 12;
        let probes = [(ox, y + 12), (ox + 12, y), (ox + 12, y + 24), (ox + 24, y + 12)];
        assert!(probes.contains(&(40, 52)) || (ox, oy) == (60, 60));
    }
}

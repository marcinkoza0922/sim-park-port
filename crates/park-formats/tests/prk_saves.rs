//! Checks real saved parks against the spec (`docs/formats/prk.md`). Saves are made by the
//! game and are not in the repository: point `SIMPARK_PRK_DIR` at a directory of `.prk`
//! files. Skipped when it is unset or holds none.

use std::path::PathBuf;

use park_formats::prk::{ChunkId, Level, Park, Terrain};

#[expect(clippy::unwrap_used, reason = "test helper: failing is the point")]
fn saves() -> Vec<PathBuf> {
    let Some(dir) = std::env::var_os("SIMPARK_PRK_DIR") else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("prk")))
        .collect();
    files.sort();
    files
}

#[test]
fn every_save_parses_and_matches_the_spec() {
    let files = saves();
    if files.is_empty() {
        eprintln!("skipped: set SIMPARK_PRK_DIR to a directory of saved parks");
        return;
    }
    for path in &files {
        let at = path.display().to_string();
        let data = std::fs::read(path).unwrap();
        let park = Park::parse(&data).unwrap_or_else(|e| panic!("{at}: {e}"));
        assert_eq!(park.to_bytes(), data, "{at}: round trip");

        let bodies: usize = park.chunks.iter().map(|c| c.body.len()).sum();
        assert_eq!(park.form_size as usize, bodies, "{at}: form size");

        // Terrain: stored edge masks follow R2's rule; land flags only use bits 4-5.
        let map = &park.map;
        for (i, &byte) in map.terrain.iter().enumerate() {
            let t = Terrain(byte);
            match t.level() {
                Some(Level::Land) => assert_eq!(byte & 0xc0, 0, "{at}: tile {i} {byte:#04x}"),
                Some(_) => {
                    assert!(t.moist(), "{at}: dry water at tile {i}");
                    let expected = map.expected_edge_mask(i).unwrap();
                    let got = t.edge_mask().unwrap();
                    let mut diff = got ^ expected;
                    // Across the row wrap at x = 0 / x = width - 1, retail pre-built saves
                    // (`LONGISLE.PRK`, `MEDPARK.PRK`, `OLD.PRK`) leave the wrapped deep-water
                    // bit clear when the wrapped neighbour is land.
                    if t.level() == Some(Level::Deep) {
                        let w = usize::from(map.width);
                        let x = i % w;
                        if x == 0
                            && i > 0
                            && Terrain(map.terrain[i - 1]).level() == Some(Level::Land)
                        {
                            diff &= !8;
                        }
                        if x + 1 == w
                            && i + 1 < map.terrain.len()
                            && Terrain(map.terrain[i + 1]).level() == Some(Level::Land)
                        {
                            diff &= !2;
                        }
                    }
                    assert_eq!(diff, 0, "{at}: tile {i} got {got:#x}, expected {expected:#x}");
                }
                None => panic!("{at}: tile {i} kind {byte:#04x}"),
            }
        }

        // Individuals: the living sorted by type, then the dead; inside the map; visitors are
        // type 0.
        let dead = |i: &park_formats::prk::Individual| i.dead();
        let first_dead = park.individuals.iter().position(dead).unwrap_or(park.individuals.len());
        let (living, dead_ones) = park.individuals.split_at(first_dead);
        assert!(dead_ones.iter().all(dead), "{at}: living after dead");
        assert!(living.windows(2).all(|w| w[0].kind <= w[1].kind), "{at}: order");
        for d in dead_ones {
            assert_eq!(d.health, 0, "{at}: {d:?}");
        }
        for ind in park.individuals.iter().chain(&park.visitors) {
            assert!(ind.x < map.width && ind.y < map.height, "{at}: {ind:?}");
            assert!(ind.kind <= 207, "{at}: {ind:?}");
            assert!(ind.colour_set < 108, "{at}: {ind:?}");
        }
        for v in &park.visitors {
            assert_eq!(v.kind, 0, "{at}: {v:?}");
        }
        // Developed land (bit 5) under every path on land.
        for ind in park.individuals.iter().filter(|i| i.kind == 173) {
            let t = map.tile(ind.x, ind.y).unwrap();
            if t.level() == Some(Level::Land) {
                assert_ne!(t.0 & Terrain::DEVELOPED, 0, "{at}: path at ({}, {})", ind.x, ind.y);
            }
            assert_eq!(ind.flags, 0, "{at}: {ind:?}");
        }

        // Species: sorted by type (`Species::parse` checks ring capacities and positions). The
        // `weeks` counter can differ widely between species in multi-session or retail pre-built
        // saves.
        assert!(park.species.windows(2).all(|w| w[0].kind < w[1].kind), "{at}: species order");
        // The cause tallies (R13): nothing feeds old age, and the week's total is the 16-bit
        // wrapping sum of the five causes (seen wrapping in retail `OLD.PRK`).
        for s in &park.species {
            assert_eq!(s.running[5], 0, "{at}: {s:?}");
            let sum: u16 = s.week[..5].iter().copied().fold(0, u16::wrapping_add);
            assert_eq!(sum, s.week[5], "{at}: {s:?}");
            assert!(s.running.iter().all(|&b| f32::from_bits(b).is_finite()), "{at}");
        }

        for e in &park.emails {
            assert!(e.entry().is_some(), "{at}: {e:?}");
        }
        assert!(park.chunks.iter().any(|c| c.id == ChunkId::GRAF));
    }
    eprintln!("{} saved parks checked", files.len());
}

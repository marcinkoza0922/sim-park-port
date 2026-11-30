//! Creatures: sub-tile positions, strips, mirroring, frames, layers and visitor colours.

use park_sim::{ColourSet, Creature, Dir, Layers, Motion, ParkView};

use super::{T, WALK_SE, camera, creature, data, ops, owned, render, turning};
use crate::RenderTime;
use crate::colours::Remap;
use crate::scene::{Owner, progress_offset};

fn creatures_only(o: Owner) -> bool {
    matches!(o, Owner::Creature { .. })
}

/// Walking along x (side 0) and along y (side 1), toward the viewer.
const WALK_X: Motion = WALK_SE;
const WALK_Y: Motion = Motion::Walking(Dir::Sw);

/// Inclusive column ranges of the creature's pieces, relative to its tile anchor x.
fn pieces(view: &ParkView) -> Vec<(i32, i32)> {
    let (ax, _) = camera().anchor(T.0, T.1);
    owned(&ops(view, RenderTime(0)), creatures_only)
        .iter()
        .map(|op| (op.clip.x - ax, op.clip.right() - 1 - ax))
        .collect()
}

#[test]
fn strips_follow_the_side() {
    let mut view = ParkView::new();
    let id = view.insert_creature(creature(101, T, 24, WALK_X));
    // Side 0: with (x − 1, y), then its own tile, then (x + 1, y).
    assert_eq!(pieces(&view), [(-120, -41), (-40, -1), (0, 119)]);
    view.update_creature(id, creature(101, T, 24, WALK_Y));
    // Side 1: with (x, y − 1), its own tile, then (x, y + 1); mirrored.
    assert_eq!(pieces(&view), [(40, 119), (0, 39), (-120, -1)]);
    let o = owned(&ops(&view, RenderTime(0)), creatures_only);
    assert!(o.iter().all(|op| op.mirrored));
    // Every piece is drawn at the creature's own position, not the painted tile's.
    let (ax, ay) = camera().anchor(T.0, T.1);
    assert!(o.iter().all(|op| (op.x, op.y) == (ax, ay)));
}

#[test]
fn pieces_of_off_map_tiles_are_never_drawn() {
    // R12 (§8): creatures are gathered only when an on-map tile is painted, so the piece an
    // off-map tile would paint is lost and the creature is cut at the map edge.
    let pieces_at = |at: (i32, i32), motion| {
        // The camera puts `at` where `T` is in the default view.
        let camera = crate::Camera::new(
            (at.0 - (T.0 - 50), at.1 - (T.1 - 50)),
            crate::Rect::new(0, 0, 640, 480),
        );
        let mut view = ParkView::new();
        view.insert_creature(creature(101, at, 24, motion));
        let art = crate::art::ArtTable::new(&data());
        let mut out = Vec::new();
        let scene =
            crate::scene::Scene { art: &art, view: &view, camera: &camera, time: RenderTime(0) };
        scene.build(camera.viewport, &mut out);
        let (ax, _) = camera.anchor(at.0, at.1);
        owned(&out, creatures_only)
            .iter()
            .map(|op| (op.clip.x - ax, op.clip.right() - 1 - ax))
            .collect::<Vec<_>>()
    };
    assert_eq!(pieces_at((5, 20), WALK_X), [(-120, -41), (-40, -1), (0, 119)], "inside");
    assert_eq!(pieces_at((0, 20), WALK_X), [(-40, -1), (0, 119)], "x = 0 loses X − 120 … X − 41");
    assert_eq!(pieces_at((20, 0), WALK_Y), [(0, 39), (-120, -1)], "y = 0 loses X + 40 … X + 119");
    assert_eq!(pieces_at((127, 20), WALK_X), [(-120, -41), (-40, -1)], "x = 127");
    assert_eq!(pieces_at((20, 127), WALK_Y), [(40, 119), (0, 39)], "y = 127");
}

#[test]
fn simple_creatures_and_visitors_draw_whole_once() {
    let mut view = ParkView::new();
    view.insert_creature(creature(130, T, 24, WALK_X));
    view.insert_creature(creature(0, T, 24, WALK_Y));
    let o = owned(&ops(&view, RenderTime(0)), creatures_only);
    assert_eq!(o.len(), 2);
    assert!(o.iter().all(|op| op.clip == camera().viewport));
    assert_eq!(o.iter().map(|op| op.mirrored).collect::<Vec<_>>(), [false, true]);
}

#[test]
fn progress_moves_the_sprite_along_the_track() {
    let mut view = ParkView::new();
    let (ax, ay) = camera().anchor(T.0, T.1);
    for v in [0, 7, 24, 31, 48] {
        let id = view.insert_creature(creature(0, T, v, WALK_X));
        let o = owned(&ops(&view, RenderTime(0)), creatures_only);
        let (dx, dy) = progress_offset(v);
        assert_eq!((o[0].x, o[0].y), (ax + dx, ay + dy), "v = {v}");
        view.remove_creature(id);
    }
}

#[test]
fn side_one_is_the_mirror_image() {
    let mut view = ParkView::new();
    // At the centre, SE and SW both show `Toward`[0]; SW is mirrored.
    let id = view.insert_creature(creature(0, T, 24, WALK_SE));
    let a = render(&view, RenderTime(0));
    view.update_creature(id, creature(0, T, 24, WALK_Y));
    let b = render(&view, RenderTime(0));
    let (x, y) = camera().anchor(T.0, T.1);
    assert_ne!(a, b);
    for k in -40..40 {
        for row in y - 90..y {
            assert_eq!(a.get(x + k, row), b.get(x - 1 - k, row), "column {k}, row {row}");
        }
    }
}

/// The sprite and mirroring of the only creature in `view` at `ms`.
fn frame(view: &ParkView, ms: u32) -> (u32, bool) {
    let o = owned(&ops(view, RenderTime(ms)), creatures_only);
    (o[0].sprite, o[0].mirrored)
}

#[test]
fn walking_frames_come_from_progress_not_time() {
    let mut view = ParkView::new();
    let walker = view.insert_creature(creature(0, T, 24, WALK_X));
    // The visitor: Speed 3, `Toward` 30001…30008, `Away` 30009…30016.
    for (dir, toward, mirrored) in [
        (Dir::Se, true, false),
        (Dir::Sw, true, true),
        (Dir::Nw, false, false),
        (Dir::Ne, false, true),
    ] {
        for v in 0..=48u8 {
            view.update_creature(walker, creature(0, T, v, Motion::Walking(dir)));
            let p = u32::from(if matches!(dir, Dir::Se | Dir::Ne) { v } else { 48 - v });
            let base = if toward { 30001 } else { 30009 };
            let want = (base + p / 3 % 8, mirrored);
            for ms in [0, 125, 1000, 7000] {
                assert_eq!(frame(&view, ms), want, "{dir:?} v {v} at {ms} ms");
            }
        }
    }
}

#[test]
fn turning_frames_come_from_the_state_and_tick() {
    let mut view = ParkView::new();
    // Type 101: `Turn 9,9,10,10,11,11,12,12` (m = 2), BaseID 35050.
    let turner = view.insert_creature(creature(101, T, 24, turning(1, 0)));
    let groups = [0, 1, 2, 3, 3, 0, 1, 2];
    for (s, group) in (1..=8).zip(groups) {
        for tick in 0..2 {
            view.update_creature(turner, creature(101, T, 24, turning(s, tick)));
            let want = 35059 + group;
            assert_eq!(frame(&view, 0), (want, s >= 5), "state {s} tick {tick}");
            assert_eq!(frame(&view, 3000), (want, s >= 5), "not on the clock");
        }
    }
    // Type 110: a 12-entry list (m = 3), BaseID 35500, `Turn` 7, 7, 8, 9, 9, 10, …
    view.remove_creature(turner);
    let turner = view.insert_creature(creature(110, T, 24, turning(3, 2)));
    assert_eq!(frame(&view, 0), (35500 + 12, false), "group 2, entry 2 of it: list index 8");
    // The visitor has no `Turn` list: `Toward`[0] for states 1, 2, 6, 7, else `Away`[0].
    view.remove_creature(turner);
    let visitor = view.insert_creature(creature(0, T, 24, turning(1, 0)));
    let shown: Vec<(u32, bool)> = (1..=8)
        .map(|s| {
            view.update_creature(visitor, creature(0, T, 24, turning(s, 0)));
            frame(&view, 0)
        })
        .collect();
    let (t, a) = (30001, 30009);
    assert_eq!(
        shown,
        [
            (t, false),
            (t, false),
            (a, false),
            (a, false),
            (a, true),
            (t, true),
            (t, true),
            (a, true)
        ]
    );
}

#[test]
fn jumping_fish_and_empty_lists() {
    let mut view = ParkView::new();
    // Fish: `Away` 1…12 at Speed 2, no `Toward`, no still image. Going up the screen it
    // shows a new frame every tick as its progress changes.
    let fish = view.insert_creature(creature(206, T, 26, Motion::Walking(Dir::Ne)));
    let frames: Vec<u32> = (26..48)
        .step_by(2)
        .map(|v| {
            view.update_creature(fish, creature(206, T, v, Motion::Walking(Dir::Ne)));
            frame(&view, 0).0
        })
        .collect();
    assert_eq!(frames, (40302..=40312).collect::<Vec<_>>());
    // Going down it would need `Toward`: the still, which the fish doesn't have.
    view.update_creature(fish, creature(206, T, 30, Motion::Walking(Dir::Sw)));
    assert_eq!(frame(&view, 0).0, 5206);
    assert!(!data().has_sprite(5206));
    // A turn ending down the screen likewise; one ending up shows `Away`[0].
    view.update_creature(fish, creature(206, T, 24, turning(6, 0)));
    assert_eq!(frame(&view, 0), (5206, true));
    view.update_creature(fish, creature(206, T, 24, turning(4, 0)));
    assert_eq!(frame(&view, 0), (40301, false));
    // A creature type without a definition shows its seasonal still.
    view.remove_creature(fish);
    view.insert_creature(creature(123, T, 24, WALK_X));
    assert_eq!(frame(&view, 0).0, 5123);
}

#[test]
fn hidden_layers_skip_creatures_entirely() {
    let mut view = ParkView::new();
    view.insert_creature(creature(101, T, 24, WALK_X));
    view.insert_creature(creature(0, (T.0 + 1, T.1), 24, WALK_X));
    view.layers = Layers(0x7F & !0x10);
    assert_eq!(owned(&ops(&view, RenderTime(0)), creatures_only).len(), 1);
    view.layers = Layers(0x7F & !0x08);
    assert_eq!(owned(&ops(&view, RenderTime(0)), creatures_only).len(), 3);
    view.layers = Layers::NONE;
    assert_eq!(owned(&ops(&view, RenderTime(0)), creatures_only), []);
}

#[test]
fn visitor_colours_and_the_cheat() {
    let mut view = ParkView::new();
    let mut c = creature(0, T, 24, WALK_SE);
    c.colours = Some(ColourSet(25));
    view.insert_creature(c);
    let count = |fb: &park_platform::Framebuffer, index: u8| -> usize {
        fb.pixels().iter().map(|&p| usize::from(p == index)).sum()
    };
    let fb = render(&view, RenderTime(0));
    // Shirt family 1 replaces 144 → 149; trousers family 2 replaces 210 → 236.
    assert!(count(&fb, 149) > 0 && count(&fb, 236) > 0);
    assert_eq!(count(&fb, 144) + count(&fb, 210), 0);
    view.beauregard = true;
    let fb = render(&view, RenderTime(0));
    assert!(count(&fb, 237) > 0 && count(&fb, 240) > 0);
    assert_eq!(count(&fb, 149), 0);
}

#[test]
fn set_zero_walkers_keep_the_art_colours() {
    let mut view = ParkView::new();
    let mut c = creature(0, T, 24, WALK_SE);
    c.colours = Some(ColourSet(0));
    let id = view.insert_creature(c.clone());
    let count = |fb: &park_platform::Framebuffer, index: u8| -> usize {
        fb.pixels().iter().map(|&p| usize::from(p == index)).sum()
    };
    let remap = |view: &ParkView| owned(&ops(view, RenderTime(0)), creatures_only)[0].remap;
    // Set 0 would turn trousers 210 into 244 and hair 57 into 55: neither happens.
    assert_eq!(remap(&view), Remap::None);
    let fb = render(&view, RenderTime(0));
    assert!(count(&fb, 210) > 0 && count(&fb, 57) > 0);
    // Not even under the cheat (an open question; our choice).
    view.beauregard = true;
    assert_eq!(remap(&view), Remap::None);
    // A turning set-0 visitor is a walker too.
    view.update_creature(id, creature(0, T, 24, turning(6, 0)));
    assert_eq!(remap(&view), Remap::None);
    // Sets past 65 draw shirt rows 4 and 5: 72 and 107.
    view.beauregard = false;
    for (set, shirt) in [(72, 155), (107, 179)] {
        view.update_creature(id, Creature { colours: Some(ColourSet(set)), ..c.clone() });
        let fb = render(&view, RenderTime(0));
        assert!(count(&fb, shirt) > 0 && count(&fb, 144) == 0, "set {set}");
    }
}

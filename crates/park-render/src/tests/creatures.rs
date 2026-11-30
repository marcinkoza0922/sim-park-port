//! Creatures: sub-tile positions, strips, mirroring, frames, layers and visitor colours.

use park_sim::{Axis, ColourSet, Layers, Motion, ParkView};

use super::{T, camera, creature, ops, owned, render};
use crate::RenderTime;
use crate::anim::TICK_MS;
use crate::scene::{Owner, progress_offset};

fn creatures_only(o: Owner) -> bool {
    matches!(o, Owner::Creature { .. })
}

const WALK_X: Motion = Motion::Walking { axis: Axis::X, toward: true };
const WALK_Y: Motion = Motion::Walking { axis: Axis::Y, toward: true };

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
    let id = view.insert_creature(creature(101, T, 24, 1, WALK_X));
    // Side 0: with (x − 1, y), then its own tile, then (x + 1, y).
    assert_eq!(pieces(&view), [(-120, -41), (-40, -1), (0, 119)]);
    view.update_creature(id, creature(101, T, 24, 1, WALK_Y));
    // Side 1: with (x, y − 1), its own tile, then (x, y + 1); mirrored.
    assert_eq!(pieces(&view), [(40, 119), (0, 39), (-120, -1)]);
    let o = owned(&ops(&view, RenderTime(0)), creatures_only);
    assert!(o.iter().all(|op| op.mirrored));
    // Every piece is drawn at the creature's own position, not the painted tile's.
    let (ax, ay) = camera().anchor(T.0, T.1);
    assert!(o.iter().all(|op| (op.x, op.y) == (ax, ay)));
}

#[test]
fn simple_creatures_and_visitors_draw_whole_once() {
    let mut view = ParkView::new();
    view.insert_creature(creature(130, T, 24, 1, WALK_X));
    view.insert_creature(creature(0, T, 24, 5, WALK_Y));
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
        let id = view.insert_creature(creature(0, T, v, 1, WALK_X));
        let o = owned(&ops(&view, RenderTime(0)), creatures_only);
        let (dx, dy) = progress_offset(v);
        assert_eq!((o[0].x, o[0].y), (ax + dx, ay + dy), "v = {v}");
        view.remove_creature(id);
    }
}

#[test]
fn side_one_is_the_mirror_image() {
    let mut view = ParkView::new();
    let id = view.insert_creature(creature(0, T, 24, 1, Motion::Standing));
    let a = render(&view, RenderTime(0));
    view.update_creature(id, creature(0, T, 24, 5, Motion::Standing));
    let b = render(&view, RenderTime(0));
    let (x, y) = camera().anchor(T.0, T.1);
    assert_ne!(a, b);
    for k in -40..40 {
        for row in y - 90..y {
            assert_eq!(a.get(x + k, row), b.get(x - 1 - k, row), "column {k}, row {row}");
        }
    }
}

#[test]
fn frames_follow_motion_and_time() {
    let mut view = ParkView::new();
    let walker = view.insert_creature(creature(0, T, 24, 1, WALK_X));
    let frame =
        |view: &ParkView, ms: u32| owned(&ops(view, RenderTime(ms)), creatures_only)[0].sprite;
    for ms in (0..4000).step_by(125) {
        let step = (ms / TICK_MS + walker.0 * 7) / 3 % 8;
        assert_eq!(frame(&view, ms), 30001 + step, "toward at {ms} ms");
    }
    let away = Motion::Walking { axis: Axis::X, toward: false };
    view.update_creature(walker, creature(0, T, 24, 1, away));
    assert!((30009..=30016).contains(&frame(&view, 500)));
    view.update_creature(walker, creature(0, T, 24, 1, Motion::Standing));
    assert!((0..4000).step_by(125).all(|ms| frame(&view, ms) == 30001), "standing still");
    // Turning picks the Turn entry for the facing: 9, 9, 10, 10, 11, 11, 12, 12.
    view.remove_creature(walker);
    let turner = view.insert_creature(creature(101, T, 24, 4, Motion::Turning));
    assert!(owned(&ops(&view, RenderTime(0)), creatures_only).iter().all(|op| op.sprite == 35060));
    // The jumping fish animates even standing.
    view.remove_creature(turner);
    view.insert_creature(creature(206, T, 24, 1, Motion::Standing));
    let fish: Vec<u32> = (0..12).map(|i| frame(&view, i * 250)).collect();
    assert!(fish.windows(2).all(|w| w[0] != w[1]));
}

#[test]
fn hidden_layers_skip_creatures_entirely() {
    let mut view = ParkView::new();
    view.insert_creature(creature(101, T, 24, 1, WALK_X));
    view.insert_creature(creature(0, (T.0 + 1, T.1), 24, 1, WALK_X));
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
    let mut c = creature(0, T, 24, 1, Motion::Standing);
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

//! Fixed objects: looks, markers, placement, paths, in-use and idle animation.

use park_sim::{ColourSet, InUse, Layers, Level, Look, ObjectId, ObjectType, ParkView, Vegetation};

use super::{T, camera, data, object, ops, owned, set_level};
use crate::art::ArtTable;
use crate::colours::Remap;
use crate::scene::{Owner, object_position};
use crate::{RenderTime, ids};

fn objects_only(o: Owner) -> bool {
    matches!(o, Owner::Object { .. })
}

#[test]
fn looks_fall_back_like_the_original() {
    let art = ArtTable::new(&data());
    let looks = |n: u16| {
        let a = art.get(ObjectType(n));
        [Look::Green, Look::Autumn, Look::Winter, Look::Dead].map(|l| a.still(l))
    };
    // Deciduous tree (synthetic: odd types have autumn and winter art).
    assert_eq!(looks(3), [5003, 6003, 7003, 7003]);
    // Evergreen: dead art only.
    assert_eq!(looks(4), [5004, 5004, 5004, 4004]);
    // Shrub with winter art only: autumn stays green; dead uses the winter image.
    assert_eq!(looks(60), [5060, 5060, 7060, 7060]);
    // Flower with autumn art only: winter falls back to autumn; dead to green.
    assert_eq!(looks(80), [5080, 6080, 6080, 5080]);
}

#[test]
fn seasons_and_death_pick_the_still() {
    let mut view = ParkView::new();
    let id = view.insert_object(object(3, T.0, T.1)).unwrap();
    for (vegetation, sprite) in
        [(Vegetation::Green, 5003), (Vegetation::Autumn, 6003), (Vegetation::Winter, 7003)]
    {
        view.vegetation = vegetation;
        let o = owned(&ops(&view, RenderTime(0)), objects_only);
        assert_eq!(o.iter().map(|op| op.sprite).collect::<Vec<_>>(), [sprite]);
    }
    view.vegetation = Vegetation::Green;
    view.edit_object(id, |s| s.dead = true);
    let evergreen = view.insert_object(object(4, T.0 + 1, T.1)).unwrap();
    view.edit_object(evergreen, |s| s.dead = true);
    let o = owned(&ops(&view, RenderTime(0)), objects_only);
    assert_eq!(o.iter().map(|op| op.sprite).collect::<Vec<_>>(), [7003, 4004]);
}

#[test]
fn hidden_layers_draw_markers_on_every_footprint_tile() {
    let mut view = ParkView::new();
    let (x, y) = T;
    view.insert_object(object(3, x, y)).unwrap();
    view.insert_object(object(177, x + 2, y)).unwrap();
    view.insert_object(object(193, x + 5, y)).unwrap();
    view.insert_object(object(80, x + 6, y)).unwrap();
    view.layers = Layers(0x7F & !0x01 & !0x08 & !0x04);
    let all = ops(&view, RenderTime(0));
    let markers: Vec<u32> = all
        .iter()
        .filter(|op| (ids::MARKER..ids::MARKER + 4).contains(&op.sprite))
        .map(|op| op.sprite)
        .collect();
    // One tree, four tiles of the 2 × 2 swingset, one flower; Charred Ground still drawn.
    let (tree, facility, flower) = (ids::MARKER, ids::MARKER + 3, ids::MARKER + 2);
    assert_eq!(markers, [tree, facility, facility, facility, facility, flower]);
    let o = owned(&all, objects_only);
    assert_eq!(o.iter().map(|op| op.sprite).collect::<Vec<_>>(), [5193]);
}

#[test]
fn facilities_sit_on_their_footprints_bottom_vertex() {
    let art = ArtTable::new(&data());
    let cam = camera();
    let (ax, ay) = cam.anchor(T.0, T.1);
    for (n, offset) in
        [(3, (0, 0)), (187, (0, 0)), (177, (40, 21)), (186, (80, 42)), (181, (120, 63))]
    {
        let o = object(n, T.0, T.1);
        let at = object_position(&cam, &o, art.get(o.object_type));
        assert_eq!(at, (ax + offset.0, ay + offset.1), "type {n}");
    }
    // Drawn once, during the anchor tile's turn.
    let mut view = ParkView::new();
    view.insert_object(object(181, T.0, T.1)).unwrap();
    let o = owned(&ops(&view, RenderTime(0)), objects_only);
    assert_eq!(o.len(), 1);
    assert_eq!((o[0].x, o[0].y), (ax + 120, ay + 63));
}

#[test]
fn paths_show_their_joins_or_a_bridge() {
    let mut view = ParkView::new();
    let (x, y) = T;
    set_level(&mut view, x + 1, y, Level::Deep, 0);
    set_level(&mut view, x + 2, y, Level::Shallow, 0);
    for (dx, joins) in [(0, 2 | 4), (1, 2 | 8), (2, 1 | 4), (3, 0)] {
        let id = view.insert_object(object(173, x + dx, y)).unwrap();
        view.edit_object(id, |s| s.joins = joins);
    }
    let o = owned(&ops(&view, RenderTime(0)), objects_only);
    let sprites: Vec<u32> = o.iter().map(|op| op.sprite).collect();
    assert_eq!(sprites, [ids::PATH + 6, ids::BRIDGE + 1, ids::BRIDGE, ids::PATH]);
}

#[test]
fn in_use_draws_the_still_then_a_recoloured_frame() {
    let mut view = ParkView::new();
    let (x, y) = T;
    let set = ColourSet(25);
    let use_ = Some(InUse { visitor: ObjectId(999), colours: set });
    for (n, dx) in [(177, 0), (178, 3), (180, 6), (186, 8), (187, 12)] {
        let id = view.insert_object(object(n, x + dx, y)).unwrap();
        view.edit_object(id, |s| s.in_use = use_);
    }
    let remap = Remap::Visitor { set, cheat: false };
    for t in 0..24 {
        let time = RenderTime(t * 125);
        let o = owned(&ops(&view, time), objects_only);
        let pairs: Vec<(u32, Remap)> = o.iter().map(|op| (op.sprite, op.remap)).collect();
        let [swing, swing_frame, gazebo, gazebo_frame, stand, stand_frame, tent, tent_frame, bench] =
            pairs[..]
        else {
            panic!("{pairs:?}");
        };
        // AltBase: the alternative still (frame 0) under the Loop frames 5…8.
        assert_eq!(swing, (38850, Remap::None));
        assert!((38855..=38858).contains(&swing_frame.0) && swing_frame.1 == remap);
        assert_eq!(gazebo, (5178, Remap::None));
        assert!((38901..=38904).contains(&gazebo_frame.0) && gazebo_frame.1 == remap);
        // No Loop: Toward then Away.
        assert_eq!(stand, (5180, Remap::None));
        assert!((39001..=39005).contains(&stand_frame.0));
        // `Loop 0` names a missing sprite: nothing is drawn over the tent.
        assert_eq!((tent, tent_frame.0), ((5186, Remap::None), 39300));
        // Not animated: the bench is just its still.
        assert_eq!(bench, (5187, Remap::None));
    }
}

#[test]
fn fires_loop_without_colour_substitution() {
    let mut view = ParkView::new();
    view.insert_object(object(190, T.0, T.1)).unwrap();
    let frame = |ms| {
        let o = owned(&ops(&view, RenderTime(ms)), objects_only);
        assert_eq!((o[0].sprite, o.len()), (5190, 2));
        assert_eq!(o[1].remap, Remap::None);
        o[1].sprite
    };
    // Speed 6: a new frame every 6 ticks (750 ms), cycling through five.
    let frames: Vec<u32> = (0..10).map(|i| frame(i * 750)).collect();
    assert!(frames.iter().all(|f| (39501..=39505).contains(f)));
    assert_eq!(frames[0], frames[5]);
    assert_ne!(frames[0], frames[1]);
    assert_eq!(frame(0), frame(125 * 5 / 2), "steady within a frame");
}

//! Fixed objects: looks, markers, placement, paths, in-use and idle animation.

use park_sim::{
    ColourSet, InUse, Layers, Level, Look, ObjectId, ObjectType, ParkView, UsePhase, Vegetation,
};

use super::{T, camera, data, object, ops, owned, set_level};
use crate::art::ArtTable;
use crate::colours::Remap;
use crate::ids;
use crate::scene::{Owner, object_position};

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
        let o = owned(&ops(&view), objects_only);
        assert_eq!(o.iter().map(|op| op.sprite).collect::<Vec<_>>(), [sprite]);
    }
    view.vegetation = Vegetation::Green;
    view.edit_object(id, |s| s.dead = true);
    let evergreen = view.insert_object(object(4, T.0 + 1, T.1)).unwrap();
    view.edit_object(evergreen, |s| s.dead = true);
    let o = owned(&ops(&view), objects_only);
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
    let all = ops(&view);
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
    let o = owned(&ops(&view), objects_only);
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
    let o = owned(&ops(&view), objects_only);
    let sprites: Vec<u32> = o.iter().map(|op| op.sprite).collect();
    assert_eq!(sprites, [ids::PATH + 6, ids::BRIDGE + 1, ids::BRIDGE, ids::PATH]);
}

#[test]
fn in_use_draws_the_still_then_the_phases_frame() {
    let mut view = ParkView::new();
    let (x, y) = T;
    // Swingset (AltBase, Toward 1..2, Away 3..4, Loop 5..8), gazebo (Toward, Away and Loop
    // 1..4), hot-dog stand (Toward 1..3, Away 4,5, no Loop), tent (`Loop 0`), bench (no
    // definition).
    let ids: Vec<ObjectId> = [(177, 0), (178, 3), (180, 6), (186, 8), (187, 12)]
        .into_iter()
        .map(|(n, dx)| view.insert_object(object(n, x + dx, y)).unwrap())
        .collect();
    let set = ColourSet(25);
    let r = Remap::Visitor { set, cheat: false };
    let none = Remap::None;
    let shown = |view: &ParkView| -> Vec<(u32, Remap)> {
        owned(&ops(view), objects_only).iter().map(|o| (o.sprite, o.remap)).collect()
    };
    let cases = [
        (UsePhase::Arriving, 0, vec![38851, 38901, 39001, 39301]),
        (UsePhase::Arriving, 1, vec![38852, 38902, 39002, 39302]),
        // The stand has no Loop list; the tent's `Loop 0` names sprite 39300, which doesn't
        // exist, so nothing shows over its still.
        (UsePhase::Using, 0, vec![38855, 38901, 0, 39300]),
        (UsePhase::Using, 3, vec![38858, 38904, 0, 0]),
        (UsePhase::Leaving, 1, vec![38854, 38902, 39005, 39304]),
        // Past the end of a list: only the still.
        (UsePhase::Leaving, 4, vec![0, 0, 0, 0]),
    ];
    for (phase, frame, overlays) in cases {
        for &id in &ids {
            view.edit_object(id, |s| s.in_use = Some(InUse { colours: set, phase, frame }));
        }
        // AltBase: sprite 38850 (the AltBase value) under the swingset's frames.
        let stills = [38850, 5178, 5180, 5186, 5187];
        let mut want = Vec::new();
        for (i, still) in stills.into_iter().enumerate() {
            want.push((still, none));
            if let Some(&overlay) = overlays.get(i).filter(|&&o| o != 0) {
                want.push((overlay, r));
            }
        }
        assert_eq!(shown(&view), want, "{phase:?} frame {frame}");
    }
    // Facilities always substitute, set 0 included (a rented gazebo).
    let use_ = InUse { colours: ColourSet(0), phase: UsePhase::Using, frame: 0 };
    view.edit_object(ids[1], |s| s.in_use = Some(use_));
    let gazebo = shown(&view)[2];
    assert_eq!(gazebo, (38901, Remap::Visitor { set: ColourSet(0), cheat: false }));
    // Free: the usual still.
    view.edit_object(ids[0], |s| s.in_use = None);
    assert_eq!(shown(&view)[0], (5177, none));
}

#[test]
fn reserved_facilities_show_their_still() {
    let mut view = ParkView::new();
    // The swingset has an AltBase sprite: not used while reserved, nothing on top.
    let id = view.insert_object(object(177, T.0, T.1)).unwrap();
    let use_ = InUse { colours: ColourSet(9), phase: UsePhase::Reserved, frame: 0 };
    view.edit_object(id, |s| s.in_use = Some(use_));
    let o = owned(&ops(&view), objects_only);
    assert_eq!(o.iter().map(|o| (o.sprite, o.remap)).collect::<Vec<_>>(), [(5177, Remap::None)]);
}

#[test]
fn fires_show_the_sims_loop_entry_without_colour_substitution() {
    let mut view = ParkView::new();
    let id = view.insert_object(object(190, T.0, T.1)).unwrap();
    let shown = |view: &ParkView| {
        let o = owned(&ops(view), objects_only);
        assert_eq!(o[0].sprite, 5190);
        assert!(o.iter().all(|o| o.remap == Remap::None));
        o.get(1).map(|o| o.sprite)
    };
    // Not animated by the sim yet: the loop's first entry.
    assert_eq!(shown(&view), Some(39501));
    // The sim's entry, one per tick (`hazards.md` §2); past the end, only the still.
    for (frame, want) in [(0, Some(39501)), (3, Some(39504)), (4, Some(39505)), (5, None)] {
        let use_ = InUse { colours: ColourSet(0), phase: UsePhase::Using, frame };
        view.edit_object(id, |s| s.in_use = Some(use_));
        assert_eq!(shown(&view), want, "frame {frame}");
    }
}

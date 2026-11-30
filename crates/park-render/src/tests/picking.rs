//! Picking and the overview image.

use park_platform::{Framebuffer, Size};
use park_sim::{Layers, Level, Motion, ParkView};

use super::{T, WALK_SE, camera, creature, object, renderer, set_level, tile};
use crate::overview::colour;
use crate::{Camera, OVERVIEW_SIZE, Rect};

#[test]
fn picks_the_frontmost_opaque_pixel() {
    let mut view = ParkView::new();
    let back = view.insert_object(object(3, T.0, T.1)).unwrap();
    let front = view.insert_object(object(3, T.0 + 1, T.1 + 1)).unwrap();
    let r = renderer();
    let cam = camera();
    let (x, y) = cam.anchor(T.0, T.1);
    let pick = |px, py| r.pick(&view, &cam, px, py, Layers::ALL);
    // The synthetic tree's block is 40 px wide and rises 70 px above its diamond's middle.
    assert_eq!(pick(x, y - 60).object, Some(back));
    assert_eq!(pick(x, y - 40).object, Some(front), "the later tile covers the earlier");
    // A transparent pixel of the sprite falls through to the ground.
    let empty = pick(x - 35, y - 80);
    assert_eq!(empty.object, None);
    let (tx, ty) = cam.tile_at(x - 35, y - 80);
    assert_eq!(empty.tile, Some(tile(tx, ty)));
    assert_eq!(pick(x, y - 10).tile, Some(tile(T.0, T.1)));
}

#[test]
fn picking_tests_only_drawn_things_on_the_asked_layers() {
    let mut view = ParkView::new();
    let tree = view.insert_object(object(3, T.0, T.1)).unwrap();
    let visitor = view.insert_creature(creature(0, T, 24, WALK_SE));
    let r = renderer();
    let cam = camera();
    let (x, y) = cam.anchor(T.0, T.1);
    let all = r.pick(&view, &cam, x, y - 30, Layers::ALL);
    assert_eq!((all.object, all.creature), (Some(tree), Some(visitor)));
    let animals = r.pick(&view, &cam, x, y - 30, Layers(0x70));
    assert_eq!((animals.object, animals.creature), (None, None));
    let trees = r.pick(&view, &cam, x, y - 30, Layers(0x01));
    assert_eq!((trees.object, trees.creature), (Some(tree), None));
    // Hidden in the view: a marker is drawn instead, and it isn't picked.
    view.layers = Layers(0x7F & !0x01);
    assert_eq!(r.pick(&view, &cam, x, y - 30, Layers::ALL).object, None);
}

#[test]
fn creature_strips_are_picked_too() {
    let mut view = ParkView::new();
    let walk = Motion::Walking(park_sim::Dir::Se);
    let animal = view.insert_creature(creature(101, T, 24, walk));
    let r = renderer();
    let cam = camera();
    let (x, y) = cam.anchor(T.0, T.1);
    for dx in [-40, -10, 30] {
        assert_eq!(r.pick(&view, &cam, x + dx, y - 20, Layers::ALL).creature, Some(animal), "{dx}");
    }
    assert_eq!(r.pick(&view, &cam, x + 30, y - 20, Layers(0x0F)).creature, None);
}

#[test]
fn off_map_pixels_have_no_tile() {
    let view = ParkView::new();
    let cam = Camera::new((-6, 3), Rect::new(0, 0, 640, 480));
    let (x, y) = cam.anchor(-1, 5);
    let pick = renderer().pick(&view, &cam, x, y - 21, Layers::ALL);
    assert_eq!(pick, crate::Pick::default());
    let (x, y) = cam.anchor(0, 5);
    assert_eq!(renderer().pick(&view, &cam, x, y - 21, Layers::ALL).tile, Some(tile(0, 5)));
}

#[test]
fn picking_tests_the_frames_the_state_shows() {
    let mut view = ParkView::new();
    let fish = view.insert_creature(creature(206, T, 24, Motion::Walking(park_sim::Dir::Ne)));
    let fire = view.insert_object(object(190, T.0 + 3, T.1)).unwrap();
    let mut r = renderer();
    let cam = camera();
    let mut fb = Framebuffer::new(Size::new(640, 480));
    // Every synthetic frame is the same shape, so the hit doesn't depend on the frame; this
    // checks picking whatever the frame. The fish's frame comes from its progress, the
    // fire's from its loop position.
    let (x, y) = cam.anchor(T.0, T.1);
    let (fx, fy) = cam.anchor(T.0 + 3, T.1);
    for frame in [None, Some(0), Some(3)] {
        let in_use = frame.map(|frame| park_sim::InUse {
            colours: park_sim::ColourSet(0),
            phase: park_sim::UsePhase::Using,
            frame,
        });
        view.edit_object(fire, |s| s.in_use = in_use);
        r.draw(&mut fb, &view, &cam);
        assert_eq!(r.pick(&view, &cam, x, y - 30, Layers::ALL).creature, Some(fish));
        assert_eq!(r.pick(&view, &cam, fx, fy - 21, Layers::ALL).object, Some(fire));
    }
}

fn pixel(image: &[u8], x: i32, y: i32) -> u8 {
    let row = usize::try_from(x + y).unwrap();
    let col = usize::try_from(127 + x - y).unwrap();
    assert_eq!(image[row * OVERVIEW_SIZE + col], image[row * OVERVIEW_SIZE + col + 1]);
    image[row * OVERVIEW_SIZE + col]
}

#[test]
fn overview_colours_follow_the_priority_rules() {
    let mut view = ParkView::new();
    set_level(&mut view, 1, 0, Level::Shallow, 0);
    set_level(&mut view, 2, 0, Level::Deep, 0);
    for (n, x) in [(3, 10), (60, 11), (80, 12), (193, 13), (173, 14), (190, 15), (187, 16)] {
        view.insert_object(object(n, x, 5)).unwrap();
    }
    view.insert_object(object(177, 20, 5)).unwrap();
    view.insert_creature(creature(0, (30, 5), 24, WALK_SE));
    view.insert_creature(creature(101, (31, 5), 24, WALK_SE));
    view.insert_creature(creature(130, (32, 5), 24, WALK_SE));
    view.insert_creature(creature(157, (33, 5), 24, WALK_SE));
    // A mammal arrived first on the tree's tile, then a visitor.
    view.insert_creature(creature(101, (10, 5), 24, WALK_SE));
    view.insert_creature(creature(0, (10, 5), 24, WALK_SE));
    let r = renderer();
    let image = r.overview(&view, Layers::ALL, 93);
    assert_eq!(image.len(), OVERVIEW_SIZE * OVERVIEW_SIZE);
    assert_eq!((image[0], image[OVERVIEW_SIZE * 255 + 255]), (93, 93), "background corners");
    let expected = [
        ((0, 0), colour::LAND),
        ((1, 0), colour::SHALLOW),
        ((2, 0), colour::DEEP),
        ((10, 5), colour::MAMMAL),
        ((11, 5), colour::SHRUB),
        ((12, 5), colour::FLOWER),
        ((13, 5), colour::LAND),
        ((14, 5), colour::PATH),
        ((15, 5), colour::FIRE),
        ((16, 5), colour::FACILITY),
        ((21, 4), colour::FACILITY),
        ((30, 5), colour::VISITOR),
        ((31, 5), colour::MAMMAL),
        ((32, 5), colour::BIRD),
        ((33, 5), colour::REPTILE),
        ((127, 127), colour::LAND),
    ];
    for ((x, y), c) in expected {
        assert_eq!(pixel(&image, x, y), c, "tile ({x}, {y})");
    }
    // Only shown layers count: without mammals the visitor decides, without creatures the
    // tree, without trees the land.
    let image = r.overview(&view, Layers(0x7F & !0x10), 245);
    assert_eq!(pixel(&image, 10, 5), colour::VISITOR);
    assert_eq!(pixel(&image, 31, 5), colour::LAND);
    let image = r.overview(&view, Layers(0x07), 245);
    assert_eq!((pixel(&image, 10, 5), pixel(&image, 14, 5)), (colour::TREE, colour::LAND));
    let image = r.overview(&view, Layers(0x06), 245);
    assert_eq!(pixel(&image, 10, 5), colour::LAND);
    assert_eq!(r.overview_colour(&view, Layers::ALL, tile(2, 0)), colour::DEEP);
}

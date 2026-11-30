//! Terrain, the map edge and painter order.

use park_platform::{Framebuffer, Size};
use park_sim::{Level, ParkView};

use super::{T, camera, ops, owned, render, set_level};
use crate::scene::Owner;
use crate::synthetic::index;
use crate::{Camera, Rect, RenderTime, ids};

/// The colour at (`dx`, `dy`) from tile (`x`, `y`)'s anchor.
fn at(fb: &Framebuffer, cam: &Camera, (x, y): (i32, i32), dx: i32, dy: i32) -> u8 {
    let (ax, ay) = cam.anchor(x, y);
    fb.get(ax + dx, ay + dy).unwrap()
}

#[test]
fn land_snow_and_water_by_level_and_mask() {
    let mut view = ParkView::new();
    let (x, y) = T;
    set_level(&mut view, x + 1, y, Level::Shallow, 1 | 4);
    set_level(&mut view, x + 2, y, Level::Deep, 15);
    let cam = camera();
    for cold in 0..=3 {
        view.cold_level = cold;
        let fb = render(&view, RenderTime(0));
        let land = if cold == 0 { index::LAND } else { index::SNOW + cold - 1 };
        assert_eq!(at(&fb, &cam, T, 0, -21), land, "cold level {cold}");
        // Water doesn't freeze; rims follow the stored mask (NE and SW here).
        let shallow = (x + 1, y);
        assert_eq!(at(&fb, &cam, shallow, 0, -21), index::SHALLOW);
        assert_eq!(at(&fb, &cam, shallow, 30, -25), index::SHALLOW_RIM, "NE rim");
        assert_eq!(at(&fb, &cam, shallow, -30, -17), index::SHALLOW_RIM, "SW rim");
        assert_eq!(at(&fb, &cam, shallow, 30, -17), index::SHALLOW, "no SE rim");
        assert_eq!(at(&fb, &cam, (x + 2, y), -30, -25), index::DEEP_RIM, "NW rim");
    }
}

#[test]
fn map_edge_sprites_and_mirroring() {
    let view = ParkView::new();
    let cam = Camera::new((-6, 3), Rect::new(0, 0, 640, 480));
    let mut fb = Framebuffer::new(Size::new(640, 480));
    super::renderer().draw(&mut fb, &view, &cam, RenderTime(0));
    // Outside the NW edge (x = −1): the lighter half faces the map, to the right.
    assert_eq!(at(&fb, &cam, (-1, 5), 10, -21), index::EDGE_LIGHT);
    assert_eq!(at(&fb, &cam, (-1, 5), -10, -21), index::EDGE);
    // Outside the NE edge (y = −1): the same sprite mirrored, lighter on the left.
    assert_eq!(at(&fb, &cam, (5, -1), -10, -21), index::EDGE_LIGHT);
    assert_eq!(at(&fb, &cam, (5, -1), 10, -21), index::EDGE);
    // The corner is plain filler; the map starts at (0, 0).
    assert_eq!(at(&fb, &cam, (-1, -1), 10, -21), index::EDGE);
    assert_eq!(at(&fb, &cam, (0, 0), 0, -21), index::LAND);
}

#[test]
fn tiles_cover_the_view_without_gaps() {
    let view = ParkView::new();
    let mut fb = Framebuffer::new(Size::new(640, 480));
    fb.fill(7);
    super::renderer().draw(&mut fb, &view, &camera(), RenderTime(0));
    assert!(fb.pixels().iter().all(|&p| p == index::LAND));
}

#[test]
fn painter_goes_by_rows_then_columns_with_margins() {
    let view = ParkView::new();
    let ground = owned(&ops(&view, RenderTime(0)), |o| o == Owner::Ground);
    let rc: Vec<(i32, i32)> = ground.iter().map(|op| (op.y / 21 - 1, op.x / 40)).collect();
    assert!(rc.windows(2).all(|w| w[0] < w[1]), "strictly increasing (row, column)");
    // Rows −3 … ⌊480/21⌋ + 22, columns −8 … 640/40 + 5, one parity per row.
    assert_eq!(rc.first().map(|p| p.0), Some(-3));
    assert_eq!(rc.last().map(|p| p.0), Some(44));
    assert_eq!(rc.iter().map(|p| p.1).min(), Some(-8));
    assert_eq!(rc.iter().map(|p| p.1).max(), Some(21));
    assert!(rc.iter().all(|&(r, c)| (r + c) % 2 == 0));
    assert_eq!(rc.len(), 48 * 30 / 2);
}

#[test]
fn a_region_redraw_touches_only_the_region() {
    let mut view = ParkView::new();
    let cam = camera();
    let mut fb = Framebuffer::new(Size::new(640, 480));
    fb.fill(7);
    view.cold_level = 2;
    let region = Rect::new(100, 100, 50, 30);
    super::renderer().draw_region(&mut fb, &view, &cam, RenderTime(0), region);
    for (x, y) in [(99, 100), (150, 100), (100, 99), (100, 130)] {
        assert_eq!(fb.get(x, y), Some(7), "({x}, {y}) is outside");
    }
    assert!((100..150).all(|x| (100..130).all(|y| fb.get(x, y) == Some(index::SNOW + 1))));
}

#[test]
fn objects_hide_land_but_not_water() {
    let mut view = ParkView::new();
    let (x, y) = T;
    view.insert_object(super::object(3, x, y)).unwrap();
    set_level(&mut view, x + 1, y, Level::Shallow, 0);
    view.insert_object(super::object(79, x + 1, y)).unwrap();
    let all = ops(&view, RenderTime(0));
    let anchor = |t: (i32, i32)| camera().anchor(t.0, t.1);
    let ground_at = |t| {
        owned(&all, |o| o == Owner::Ground).iter().filter(|op| (op.x, op.y) == anchor(t)).count()
    };
    assert_eq!(ground_at(T), 0, "no land under the tree");
    assert_eq!(ground_at((x + 1, y)), 1, "water under the cattail");
    assert_eq!(ground_at((x, y + 1)), 1, "land elsewhere");
    let terrain = all.iter().find(|op| (op.x, op.y) == anchor((x + 1, y))).unwrap();
    assert_eq!(terrain.sprite, ids::SHALLOW);
}

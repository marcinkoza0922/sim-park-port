use super::*;
use crate::motion::Motion;
use crate::object::PROGRESS_CENTRE;
use crate::tile::Dir;

fn tile(x: i32, y: i32) -> Tile {
    Tile::new(x, y).unwrap()
}

fn object(object_type: u16, anchor: Tile, footprint: u8) -> PlacedObject {
    PlacedObject {
        object_type: ObjectType(object_type),
        anchor,
        footprint,
        dead: false,
        joins: 0,
        in_use: None,
    }
}

#[test]
fn footprints_index_every_tile_and_refuse_overlap() {
    let mut view = ParkView::new();
    let id = view.insert_object(object(178, tile(10, 10), 2)).unwrap();
    for t in [tile(10, 10), tile(11, 10), tile(10, 9), tile(11, 9)] {
        assert_eq!(view.object_at(t), Some(id));
        assert_eq!(view.object_type_at(t), Some(ObjectType(178)));
    }
    assert_eq!(view.live_count(ObjectType(178)), 1);
    assert_eq!(view.object_at(tile(10, 11)), None);
    assert_eq!(
        view.insert_object(object(1, tile(11, 9), 1)),
        Err(PlaceError::Occupied(tile(11, 9)))
    );
    assert_eq!(view.insert_object(object(178, tile(127, 0), 2)), Err(PlaceError::OffMap));
    assert!(view.is_occupied(tile(10, 9), |_| true));
    assert!(view.edit_object(id, |s| s.dead = true));
    assert!(view.object(id).unwrap().dead);
    assert_eq!(view.live_count(ObjectType(178)), 0);
    assert!(!view.has_live(ObjectType(178)));
    assert!(view.edit_object(id, |s| s.dead = false));
    assert_eq!(view.live_count(ObjectType(178)), 1);
    assert!(view.set_object_type(id, ObjectType(179)));
    assert_eq!(view.live_count(ObjectType(178)), 0);
    assert_eq!(view.live_count(ObjectType(179)), 1);
    assert_eq!(view.object_type_at(tile(10, 10)), Some(ObjectType(179)));
    view.remove_object(id);
    assert_eq!(view.object_at(tile(10, 10)), None);
    assert_eq!(view.live_count(ObjectType(179)), 0);
}

#[test]
fn creatures_keep_arrival_order_per_tile() {
    let mut view = ParkView::new();
    let c = |x| Creature {
        object_type: ObjectType::VISITOR,
        tile: tile(x, 5),
        progress: PROGRESS_CENTRE,
        motion: Motion::Walking(Dir::Se),
        colours: None,
    };
    let a = view.insert_creature(c(5));
    let b = view.insert_creature(c(6));
    let d = view.insert_creature(c(5));
    assert_eq!(view.creatures_on(tile(5, 5)), [a, d]);
    assert_eq!(view.live_count(ObjectType::VISITOR), 3);
    view.update_creature(b, c(5));
    assert_eq!(view.creatures_on(tile(5, 5)), [a, d, b]);
    assert_eq!(view.creatures_on(tile(6, 5)).len(), 0);
    view.remove_creature(a);
    assert_eq!(view.creatures_on(tile(5, 5)), [d, b]);
    assert_eq!(view.live_count(ObjectType::VISITOR), 2);
    assert!(a < b && b < d, "IDs increase");
}

#[test]
fn layers_ignore_the_fly_bit() {
    assert!(Layers(0x20).shows(0xA0));
    assert!(!Layers(0x10).shows(0xA0));
    assert!(Layers::ALL.shows_visitors());
}

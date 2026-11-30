//! The creature tick (`animals.md` §3–§5): walking, decisions, passability, turns, flyers,
//! the jumping fish.

use super::support::*;
use crate::animals::movement::{passable, step};
use crate::animals::species::Species;
use crate::motion::{Motion, TurnState};
use crate::object::{Creature, ObjectId, PROGRESS_CENTRE};
use crate::tile::{Dir, Level, Tile};

/// One tick of creature `id` with an optional target; false if it vanished.
fn tick(park: &mut Park, id: ObjectId, target: Option<Tile>) -> bool {
    let sp: Species = species(&park.tables, park.creature(id).object_type);
    let c = park.creature(id);
    let mut world = park.world();
    match step(&mut world, &sp, c, target) {
        Some(next) => {
            world.state.view.update_creature(id, next);
            true
        }
        None => false,
    }
}

fn at(c: &Creature) -> (i32, i32, u8) {
    (c.tile.x(), c.tile.y(), c.progress)
}

const STEP: &dyn Fn(u32) -> bool = &|d| d != 0;
const TURN: &dyn Fn(u32) -> bool = &|d| d == 0;

#[test]
fn walking_takes_24_over_s_ticks_per_tile_in_every_direction() {
    // Deer: Speed 3, so 8 ticks per tile; SE and SW change tile at the first tick.
    let cases = [
        (Dir::Se, (11, 10, 3), (11, 10)),
        (Dir::Sw, (10, 11, 45), (10, 11)),
        (Dir::Ne, (10, 10, 27), (10, 9)),
        (Dir::Nw, (10, 10, 21), (9, 10)),
    ];
    for (dir, first, end) in cases {
        let mut park = Park::new();
        let id = park.animal(DEER, tile(10, 10), dir);
        park.state.rng = rng_where(&[(3, STEP)]);
        assert!(tick(&mut park, id, None));
        assert_eq!(at(&park.creature(id)), first, "{dir:?}");
        for _ in 1..8 {
            tick(&mut park, id, None);
        }
        let c = park.creature(id);
        assert_eq!(at(&c), (end.0, end.1, PROGRESS_CENTRE), "{dir:?}");
        assert_eq!(c.motion, Motion::Walking(dir));
    }
}

#[test]
fn mid_step_ticks_draw_nothing() {
    let mut park = Park::new();
    let id = park.animal(DEER, tile(10, 10), Dir::Ne);
    park.set_motion(id, Motion::Walking(Dir::Ne), 30);
    let before = park.state.rng;
    tick(&mut park, id, None);
    assert_eq!(park.state.rng, before);
    assert_eq!(park.creature(id).progress, 33);
}

#[test]
fn a_third_of_centre_decisions_turn_without_moving() {
    let mut park = Park::new();
    let id = park.animal(DEER, tile(10, 10), Dir::Se);
    park.state.rng = rng_where(&[(3, TURN), (100, &|d| d < 50)]);
    tick(&mut park, id, None);
    let c = park.creature(id);
    assert_eq!(at(&c), (10, 10, 24), "no step on a turning tick");
    // Even odds with no target: "< 50" is the +y side, so SE turns to SW (state 2).
    assert_eq!(c.motion, Motion::Turning { state: TurnState::new(2).unwrap(), tick: 0 });
}

#[test]
fn a_turn_shows_m_frames_then_one_tick_facing_the_new_way() {
    // The deer's Turn list has 8 entries: m = 2.
    let mut park = Park::new();
    let id = park.animal(DEER, tile(10, 10), Dir::Se);
    let state = TurnState::new(2).unwrap();
    park.set_motion(id, Motion::Turning { state, tick: 0 }, PROGRESS_CENTRE);
    let before = park.state.rng;
    tick(&mut park, id, None);
    assert_eq!(park.creature(id).motion, Motion::Turning { state, tick: 1 });
    tick(&mut park, id, None);
    assert_eq!(park.creature(id).motion, Motion::Walking(Dir::Sw));
    assert_eq!(at(&park.creature(id)), (10, 10, 24));
    assert_eq!(park.state.rng, before, "turning ticks draw nothing");
    // The next tick is a decision again.
    park.state.rng = rng_where(&[(3, STEP)]);
    tick(&mut park, id, None);
    assert_eq!(at(&park.creature(id)), (10, 11, 45));

    // Without a Turn list a turn lasts one tick.
    let mut park = Park::new();
    let id = park.animal(HAWK, tile(10, 10), Dir::Se);
    park.set_motion(id, Motion::Turning { state, tick: 0 }, PROGRESS_CENTRE);
    tick(&mut park, id, None);
    assert_eq!(park.creature(id).motion, Motion::Walking(Dir::Sw));
}

#[test]
fn blocked_steps_turn_instead() {
    let mut park = Park::new();
    park.set_level(tile(10, 9), Level::Deep);
    park.fixed(SWINGSET, tile(12, 10)); // occupies (12..13, 9..10)
    park.set_level(tile(9, 11), Level::Shallow);
    let sp = species(&park.tables, DEER);
    let world = park.world();
    assert_eq!(passable(&world, &sp, tile(10, 10), Dir::Ne), None, "deep water");
    assert_eq!(passable(&world, &sp, tile(11, 10), Dir::Se), None, "occupied land");
    assert_eq!(passable(&world, &sp, tile(10, 0), Dir::Ne), None, "off the map");
    assert_eq!(passable(&world, &sp, tile(10, 10), Dir::Sw), Some(tile(10, 11)));
    // A path on land is fine for a land animal; a bridge stops a water animal.
    park.fixed(PATH, tile(10, 11));
    park.fixed(PATH, tile(9, 11));
    let otter = species(&park.tables, OTTER);
    let world = park.world();
    assert_eq!(passable(&world, &sp, tile(10, 10), Dir::Sw), Some(tile(10, 11)));
    assert_eq!(passable(&world, &otter, tile(9, 12), Dir::Ne), None, "under a bridge");

    let id = park.animal(DEER, tile(10, 10), Dir::Ne);
    park.state.rng = rng_where(&[(3, STEP), (100, &|d| d >= 50)]);
    tick(&mut park, id, None);
    // Blocked NE, even odds "≥ 50" is the −x side: NE → NW, state 5.
    let c = park.creature(id);
    assert_eq!(at(&c), (10, 10, 24));
    assert_eq!(c.motion, Motion::Turning { state: TurnState::new(5).unwrap(), tick: 0 });
}

#[test]
fn turns_lean_towards_the_target() {
    // Walking NE at (10, 10): the side is ±x.
    let cases: [(Tile, u8); 2] = [(tile(20, 3), 1), (tile(2, 30), 5)];
    for (target, state) in cases {
        let mut park = Park::new();
        let id = park.animal(DEER, tile(10, 10), Dir::Ne);
        park.state.rng = rng_where(&[(3, TURN), (100, &|d| d >= 10)]);
        tick(&mut park, id, Some(target));
        let expected = Motion::Turning { state: TurnState::new(state).unwrap(), tick: 0 };
        assert_eq!(park.creature(id).motion, expected, "target {target:?}");
    }
    // Level with the target: a coin.
    let mut park = Park::new();
    let id = park.animal(DEER, tile(10, 10), Dir::Se);
    park.state.rng = rng_where(&[(3, TURN), (100, &|d| d >= 10), (2, &|d| d == 0)]);
    tick(&mut park, id, Some(tile(40, 10)));
    let expected = Motion::Turning { state: TurnState::new(2).unwrap(), tick: 0 };
    assert_eq!(park.creature(id).motion, expected);
    // The 10 %: even odds regardless of the target.
    let mut park = Park::new();
    let id = park.animal(DEER, tile(10, 10), Dir::Ne);
    park.state.rng = rng_where(&[(3, TURN), (100, &|d| d < 10), (100, &|d| d >= 50)]);
    tick(&mut park, id, Some(tile(20, 10)));
    let expected = Motion::Turning { state: TurnState::new(5).unwrap(), tick: 0 };
    assert_eq!(park.creature(id).motion, expected, "away from the target");
}

#[test]
fn flyers_keep_their_vertical_heading_ignore_terrain_and_wrap() {
    let mut park = Park::new();
    for (dir, to) in [(Dir::Se, Dir::Sw), (Dir::Sw, Dir::Se), (Dir::Ne, Dir::Nw), (Dir::Nw, Dir::Ne)]
    {
        let id = park.animal(HAWK, tile(10, 10), dir);
        park.state.rng = rng_where(&[(3, TURN)]);
        let before = park.state.rng;
        tick(&mut park, id, None);
        let expected = Motion::Turning { state: TurnState::between(dir, to).unwrap(), tick: 0 };
        assert_eq!(park.creature(id).motion, expected);
        let mut one = before;
        one.below(3);
        assert_eq!(park.state.rng, one, "a flyer's turn uses one draw");
    }
    // Over deep water and a structure, and off the edges.
    park.set_level(tile(0, 5), Level::Deep);
    let id = park.animal(HAWK, tile(127, 5), Dir::Se);
    park.state.rng = rng_where(&[(3, STEP)]);
    tick(&mut park, id, None);
    assert_eq!(at(&park.creature(id)), (0, 5, 4), "x 128 wraps to 0");
    let id = park.animal(ROBIN, tile(7, 0), Dir::Ne);
    park.state.rng = rng_where(&[(3, STEP)]);
    for _ in 0..6 {
        tick(&mut park, id, None);
    }
    assert_eq!(at(&park.creature(id)), (7, 127, 24), "y −1 wraps to 127");
    let id = park.animal(ROBIN, tile(0, 9), Dir::Nw);
    park.state.rng = rng_where(&[(3, STEP)]);
    for _ in 0..6 {
        tick(&mut park, id, None);
    }
    assert_eq!(at(&park.creature(id)), (127, 9, 24), "x −1 wraps to 127");
}

#[test]
fn jumping_fish_swim_on_deep_water_heading_up_and_vanish_otherwise() {
    let mut park = Park::new();
    for x in 0..20 {
        for y in 0..20 {
            park.set_level(tile(x, y), Level::Deep);
        }
    }
    let fish = park.animal(FISH_A, tile(10, 10), Dir::Ne);
    park.state.rng = rng_where(&[(3, STEP)]);
    assert!(tick(&mut park, fish, None));
    assert_eq!(at(&park.creature(fish)), (10, 10, 26));
    // The 1/3.
    park.set_motion(fish, Motion::Walking(Dir::Nw), PROGRESS_CENTRE);
    park.state.rng = rng_where(&[(3, TURN)]);
    assert!(!tick(&mut park, fish, None));
    // Heading down, on shallow water, or with a fixed object: gone at the centre.
    let down = park.animal(FISH_B, tile(5, 5), Dir::Se);
    park.state.rng = rng_where(&[(3, STEP)]);
    assert!(!tick(&mut park, down, None));
    park.set_level(tile(3, 3), Level::Shallow);
    let shallow = park.animal(FISH_B, tile(3, 3), Dir::Ne);
    park.state.rng = rng_where(&[(3, STEP)]);
    assert!(!tick(&mut park, shallow, None));
    park.fixed(LILY, tile(4, 4));
    let lily = park.animal(FISH_B, tile(4, 4), Dir::Ne);
    park.state.rng = rng_where(&[(3, STEP)]);
    assert!(!tick(&mut park, lily, None));
    // Blocked by land: it turns (and a turn ending SE or SW dooms it).
    park.set_level(tile(8, 7), Level::Land);
    let blocked = park.animal(FISH_A, tile(8, 8), Dir::Ne);
    park.state.rng = rng_where(&[(3, STEP), (100, &|d| d < 50)]);
    assert!(tick(&mut park, blocked, None));
    let expected = Motion::Turning { state: TurnState::new(1).unwrap(), tick: 0 };
    assert_eq!(park.creature(blocked).motion, expected);
}

#[test]
fn long_walks_stay_on_allowed_terrain() {
    // A lake with a structure and a bridge: land animals keep to land, the otter to water.
    let mut park = Park::new();
    for x in 20..40 {
        for y in 20..40 {
            park.set_level(tile(x, y), if x < 30 { Level::Shallow } else { Level::Deep });
        }
    }
    park.fixed(SWINGSET, tile(15, 15));
    park.fixed(PATH, tile(25, 25));
    let deer: Vec<ObjectId> = (0..6)
        .zip(Dir::ALL.into_iter().cycle())
        .map(|(i, d)| park.animal(DEER, tile(16 + i, 12 + i), d))
        .collect();
    let otter: Vec<ObjectId> =
        (0..4).zip(Dir::ALL).map(|(i, d)| park.animal(OTTER, tile(24 + i, 30 - i), d)).collect();
    let target = Some(tile(25, 25));
    for _ in 0..4000 {
        for &id in deer.iter().chain(&otter) {
            tick(&mut park, id, target);
        }
        for &id in &deer {
            let t = park.creature(id).tile;
            assert_eq!(park.state.view.level(t), Level::Land);
            assert!(!park.world().is_occupied(t), "deer on a structure at {t:?}");
        }
        for &id in &otter {
            let t = park.creature(id).tile;
            assert!(park.state.view.level(t).is_water());
            assert_ne!(t, tile(25, 25), "otter under the bridge");
        }
    }
}

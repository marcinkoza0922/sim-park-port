//! Renderer tests over the synthetic game data ([`crate::synthetic`]).

mod creatures;
mod objects;
mod painter;
mod picking;

use std::sync::{Arc, OnceLock};

use park_assets::GameData;
use park_platform::{Framebuffer, Size};
use park_sim::{
    ColourSet, Creature, Dir, Level, Motion, ObjectType, ParkView, PlacedObject, Terrain, Tile,
    TurnState,
};

use crate::scene::{Op, Owner, Scene};
use crate::synthetic::{self, shape};
use crate::{Camera, ParkRenderer, Rect, RenderTime};

/// The synthetic data, built once per test binary.
pub fn data() -> Arc<GameData> {
    static DATA: OnceLock<Arc<GameData>> = OnceLock::new();
    Arc::clone(DATA.get_or_init(|| Arc::new(synthetic::game_data().unwrap())))
}

pub fn renderer() -> ParkRenderer {
    ParkRenderer::new(data())
}

/// Origin (50, 50) over a 640 × 480 view: tile (58, 52) is anchored at (240, 231).
pub fn camera() -> Camera {
    Camera::new((50, 50), Rect::new(0, 0, 640, 480))
}

pub const T: (i32, i32) = (58, 52);

pub fn tile(x: i32, y: i32) -> Tile {
    Tile::new(x, y).unwrap()
}

/// Type `n` anchored at (`x`, `y`) with its synthetic footprint.
pub fn object(n: u16, x: i32, y: i32) -> PlacedObject {
    PlacedObject {
        object_type: ObjectType(n),
        anchor: tile(x, y),
        footprint: shape(n).2,
        dead: false,
        joins: 0,
        in_use: None,
    }
}

/// Walking down-right (+x), unmirrored: at the centre, the plainest pose.
pub const WALK_SE: Motion = Motion::Walking(Dir::Se);

pub fn turning(state: u8, tick: u8) -> Motion {
    Motion::Turning { state: TurnState::new(state).unwrap(), tick }
}

pub fn creature(n: u16, at: (i32, i32), progress: u8, motion: Motion) -> Creature {
    Creature {
        object_type: ObjectType(n),
        tile: tile(at.0, at.1),
        progress,
        motion,
        colours: (n == 0).then_some(ColourSet(0)),
    }
}

pub fn set_level(view: &mut ParkView, x: i32, y: i32, level: Level, edges: u8) {
    view.set_terrain(tile(x, y), Terrain { level, edges, ..Terrain::default() });
}

/// The painter's ops for the whole default view.
pub fn ops(view: &ParkView, time: RenderTime) -> Vec<Op> {
    let art = crate::art::ArtTable::new(&data());
    let camera = camera();
    let mut out = Vec::new();
    Scene { art: &art, view, camera: &camera, time }.build(camera.viewport, &mut out);
    out
}

/// The ops belonging to one owner kind, in order.
pub fn owned(ops: &[Op], keep: impl Fn(Owner) -> bool) -> Vec<Op> {
    ops.iter().copied().filter(|op| keep(op.owner)).collect()
}

pub fn render(view: &ParkView, time: RenderTime) -> Framebuffer {
    let mut fb = Framebuffer::new(Size::new(640, 480));
    renderer().draw(&mut fb, view, &camera(), time);
    fb
}

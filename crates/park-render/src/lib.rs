//! The park renderer: draws a [`park_sim::ParkView`] into the 8-bit framebuffer the way the
//! original does (`docs/research/behaviour/park-rendering.md`; design in
//! `docs/design/renderer.md`).
//!
//! Wave 2 step 0 (the contract): [`blit`] and [`Camera`] are complete; [`ParkRenderer`]'s
//! drawing, picking and overview are stubs that task 2B fills in. 2B may add to the public
//! API; renaming or removing needs the coordinator.

pub mod blit;
mod camera;

use std::sync::Arc;

use park_assets::GameData;
use park_platform::Framebuffer;
use park_sim::{Layers, ObjectId, ParkView, Tile};

pub use blit::{Blit, Rect};
pub use camera::{Camera, HALF_TILE_H, HALF_TILE_W};

/// Milliseconds of wall-clock time, driving idle and looping animation (the renderer owns
/// those frames; the sim has no decoration counters). Paused parks keep animating if the
/// shell keeps advancing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct RenderTime(pub u32);

/// The overview image's side: (*W* + *H*) pixels for a 128 × 128 map.
pub const OVERVIEW_SIZE: usize = 256;

/// Overview backgrounds (`park-rendering.md` §12).
pub const OVERVIEW_BG_SETUP: u8 = 245;
pub const OVERVIEW_BG_MAP_WINDOW: u8 = 93;

/// What's under a pointer position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pick {
    /// The tile from the pixel-to-tile formula, `None` off the map.
    pub tile: Option<Tile>,
    /// The frontmost fixed object with an opaque pixel there, on the layers asked for.
    pub object: Option<ObjectId>,
    /// The frontmost creature with an opaque pixel there, on the layers asked for.
    pub creature: Option<ObjectId>,
}

/// The facility footprint outline (system yellow, 251) under the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Outline {
    /// The hovered tile, possibly off the map.
    pub tile: (i32, i32),
    /// Footprint side *n*, at least 1.
    pub footprint: u8,
}

/// Draws parks. Holds decoded sprites and per-type drawing data built from the game data.
#[derive(Debug, Clone)]
pub struct ParkRenderer {
    data: Arc<GameData>,
}

impl ParkRenderer {
    pub fn new(data: Arc<GameData>) -> Self {
        Self { data }
    }

    pub fn data(&self) -> &GameData {
        &self.data
    }

    /// Repaints the camera's viewport: terrain, objects, creatures, in painter order.
    /// Stub: fills the viewport with black.
    pub fn draw(&mut self, fb: &mut Framebuffer, view: &ParkView, camera: &Camera, time: RenderTime) {
        let _ = (view, time);
        let r = camera.viewport.intersect(Rect::of(fb));
        let (Ok(w), Ok(h)) = (u32::try_from(r.width), u32::try_from(r.height)) else { return };
        fb.fill_rect(r.x, r.y, w, h, 0);
    }

    /// Draws the footprint outline on top of a finished frame. Stub: draws nothing.
    pub fn draw_outline(&self, fb: &mut Framebuffer, camera: &Camera, outline: Outline) {
        let _ = (fb, camera, outline);
    }

    /// What's at framebuffer pixel (`fx`, `fy`), testing only things on `layers`.
    /// Stub: the tile only.
    pub fn pick(&self, view: &ParkView, camera: &Camera, fx: i32, fy: i32, layers: Layers) -> Pick {
        let _ = (view, layers);
        let (x, y) = camera.tile_at(fx, fy);
        Pick { tile: Tile::new(x, y), object: None, creature: None }
    }

    /// The 256 × 256 overview image (row-major palette indices) for the map window and the
    /// setup preview, showing only `layers`. Stub: background only.
    pub fn overview(&self, view: &ParkView, layers: Layers, background: u8) -> Vec<u8> {
        let _ = (view, layers);
        vec![background; OVERVIEW_SIZE * OVERVIEW_SIZE]
    }
}

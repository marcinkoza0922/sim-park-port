//! The park renderer: draws a [`park_sim::ParkView`] into the 8-bit framebuffer the way the
//! original does (`docs/research/behaviour/park-rendering.md`; design in
//! `docs/design/renderer.md`).
//!
//! - [`ParkRenderer::draw`] repaints the view in painter order: terrain, fixed objects,
//!   creatures in strips. [`ParkRenderer::draw_region`] repaints part of it.
//! - [`ParkRenderer::draw_outline`] adds the facility footprint outline on top.
//! - [`ParkRenderer::pick`] finds the frontmost object and creature under a pixel.
//! - [`ParkRenderer::overview`] builds the map window's and setup screen's image.
//!
//! [`blit`] and [`Camera`] are shared with the interface (sprites, the tile grid).

mod anim;
mod art;
pub mod blit;
mod camera;
mod colours;
pub mod demo;
pub mod ids;
mod outline;
mod overview;
mod scene;
mod spans;
pub mod synthetic;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use park_assets::GameData;
use park_platform::Framebuffer;
use park_sim::{Layers, ObjectId, ParkView, Tile};

pub use anim::TICK_MS;
pub use blit::{Blit, Rect};
pub use camera::{Camera, HALF_TILE_H, HALF_TILE_W};
pub use colours::set_colours;
pub use outline::OUTLINE_COLOUR;
pub use overview::colour as overview_colour;

use crate::art::ArtTable;
use crate::colours::ColourTable;
use crate::scene::{Op, Owner, Scene};
use crate::spans::SpanCache;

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
    art: ArtTable,
    /// The visitor colour substitution table, persistent like the original's (§9 quirks).
    colours: ColourTable,
    /// The time of the last draw, so picking tests the frames on screen.
    last_time: RenderTime,
    /// Opaque runs per sprite, for the fast blit.
    spans: SpanCache,
    /// Reused between frames.
    ops: Vec<Op>,
}

impl ParkRenderer {
    pub fn new(data: Arc<GameData>) -> Self {
        let art = ArtTable::new(&data);
        Self {
            data,
            art,
            colours: ColourTable::default(),
            last_time: RenderTime(0),
            spans: SpanCache::default(),
            ops: Vec::new(),
        }
    }

    pub fn data(&self) -> &GameData {
        &self.data
    }

    /// Repaints the camera's viewport: terrain, objects, creatures, in painter order.
    pub fn draw(
        &mut self,
        fb: &mut Framebuffer,
        view: &ParkView,
        camera: &Camera,
        time: RenderTime,
    ) {
        self.draw_region(fb, view, camera, time, camera.viewport);
    }

    /// Repaints only `region` (framebuffer pixels, clipped to the viewport), with R2's tile
    /// margins so sprites reaching in from outside are drawn too. Pixels the park doesn't
    /// cover keep their previous contents.
    pub fn draw_region(
        &mut self,
        fb: &mut Framebuffer,
        view: &ParkView,
        camera: &Camera,
        time: RenderTime,
        region: Rect,
    ) {
        self.last_time = time;
        let region = region.intersect(Rect::of(fb));
        let mut ops = std::mem::take(&mut self.ops);
        ops.clear();
        Scene { art: &self.art, view, camera, time }.build(region, &mut ops);
        for op in &ops {
            let Some(sprite) = self.data.sprite(op.sprite) else { continue };
            let spans = self.spans.get(op.sprite, sprite);
            let remap = self.colours.prepare(op.remap);
            let opts = Blit { mirrored: op.mirrored, clip: Some(op.clip), remap };
            spans::blit(fb, sprite, spans, op.x, op.y, opts);
        }
        self.ops = ops;
    }

    /// Draws the footprint outline on top of a finished frame.
    pub fn draw_outline(&self, fb: &mut Framebuffer, camera: &Camera, outline: Outline) {
        outline::draw(fb, camera, outline.tile, outline.footprint);
    }

    /// What's at framebuffer pixel (`fx`, `fy`), testing only things on `layers` that are
    /// drawn (an object hidden behind its layer marker isn't hit). Animated sprites are tested
    /// in the frame of the last [`Self::draw`].
    pub fn pick(&self, view: &ParkView, camera: &Camera, fx: i32, fy: i32, layers: Layers) -> Pick {
        let (x, y) = camera.tile_at(fx, fy);
        let mut pick = Pick { tile: Tile::new(x, y), object: None, creature: None };
        let mut ops = Vec::new();
        let scene = Scene { art: &self.art, view, camera, time: self.last_time };
        scene.build(Rect::new(fx, fy, 1, 1), &mut ops);
        for op in ops.iter().rev() {
            let (slot, id, wanted) = match op.owner {
                Owner::Ground => continue,
                Owner::Object { id, category_byte } => {
                    (&mut pick.object, id, scene::shown_object(layers, category_byte))
                }
                Owner::Creature { id, category_byte, visitor } => {
                    (&mut pick.creature, id, scene::shown_creature(layers, visitor, category_byte))
                }
            };
            if slot.is_some() || !wanted || !op.clip.contains(fx, fy) {
                continue;
            }
            let Some(sprite) = self.data.sprite(op.sprite) else { continue };
            if blit::hit(sprite, op.x, op.y, op.mirrored, fx, fy) {
                *slot = Some(id);
            }
            if pick.object.is_some() && pick.creature.is_some() {
                break;
            }
        }
        pick
    }

    /// The 256 × 256 overview image (row-major palette indices) for the map window and the
    /// setup preview, showing only `layers`.
    pub fn overview(&self, view: &ParkView, layers: Layers, background: u8) -> Vec<u8> {
        overview::image(&self.art, view, layers, background)
    }

    /// The overview colour of one tile (`overview`'s per-tile rule), for incremental updates.
    pub fn overview_colour(&self, view: &ParkView, layers: Layers, tile: Tile) -> u8 {
        overview::tile_colour(&self.art, view, layers, tile)
    }

    /// Forgets the BEAUREGARD leftovers (indices 116 and 119), as restarting the game does.
    pub fn reset_colours(&mut self) {
        self.colours = ColourTable::default();
    }
}

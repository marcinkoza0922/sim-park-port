//! The park map window (`interface.md`, Park map; `park-rendering.md` §12): the overview
//! scaled into a square, the visible area as a magenta rectangle, seven layer buttons, and
//! dragging to move the view.

use park_platform::Framebuffer;
use park_render::{Camera, OVERVIEW_SIZE};
use park_sim::Layers;

use super::tools::{CATEGORY_NAMES, COLUMN};
use crate::common::Common;
use crate::ui::{Rect, colour, fill, frame};

pub const LAYER_ON_BASE: u32 = 2900;
pub const LAYER_OFF_BASE: u32 = 2910;
pub const BUTTON_W: i32 = 45;
pub const BUTTON_H: i32 = 46;
/// The map is raised by half of (button height + 5) for the button row: −51 / 2 truncated
/// toward zero (R12, `park-rendering.md` §12).
const RAISE: i32 = 25;

/// Where the window's parts sit for a park view rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapGeom {
    /// The scaled map image: a square of side ⌊⅔ · min(width, height)⌋.
    pub map: Rect,
    /// The framed panel around the map and the buttons.
    pub panel: Rect,
    /// The park view: the visible-area rectangle is clipped to it, not to the map image.
    pub view: Rect,
}

impl MapGeom {
    pub fn new(view: Rect) -> Self {
        let side = 2 * view.width.min(view.height) / 3;
        let x = view.x + (view.width - side) / 2;
        // Centred, then raised by half of (button height + 5) for the button row.
        let y = view.y + (view.height - side) / 2 - RAISE;
        let map = Rect::new(x, y, side, side);
        let panel = Rect::new(x - 5, y - 5, side + 10, side + 5 + BUTTON_H + 5 + 5);
        Self { map, panel, view }
    }

    pub fn side(&self) -> i32 {
        self.map.width
    }

    /// Layer button `i` (column order).
    pub fn button(&self, i: usize) -> Rect {
        let row = BUTTON_W * 7;
        let x = self.map.x + (self.side() - row) / 2 + BUTTON_W * i32::try_from(i).unwrap_or(0);
        Rect::new(x, self.map.bottom() + 5, BUTTON_W, BUTTON_H)
    }

    /// Whether (`x`, `y`) is inside the map diamond: |dx| + |dy| < S/2 from its centre.
    pub fn in_diamond(&self, x: i32, y: i32) -> bool {
        let half = self.side() / 2;
        (x - self.map.x - half).abs() + (y - self.map.y - half).abs() < half
    }

    /// The visible-area rectangle for view origin `origin`, with `camera` giving the tile
    /// under the view's bottom-right pixel; `map` is the park size in tiles.
    pub fn view_rect(&self, camera: &Camera, map: (i32, i32)) -> Rect {
        let side = i64::from(self.side());
        let (wide, high) = (i64::from(map.0).max(1), i64::from(map.1).max(1));
        let corner = |tx: i32, ty: i32| {
            let across = side / 2 + ((i64::from(tx) - i64::from(ty)) * side).div_euclid(2 * wide);
            let down = ((i64::from(tx) + i64::from(ty)) * side).div_euclid(2 * high);
            (i32::try_from(across).unwrap_or(0), i32::try_from(down).unwrap_or(0))
        };
        let (ox, oy) = camera.origin;
        let (l, t) = corner(ox, oy);
        let vp = camera.viewport;
        let (bx, by) = camera.tile_at(vp.right() - 1, vp.bottom() - 1);
        let (r, b) = corner(bx, by);
        Rect::new(self.map.x + l, self.map.y + t, r - l, b - t)
    }
}

/// The view origin for the visible-area rectangle's top-left at (`rx`, `ry`), computed the
/// original's way in single precision (`park-rendering.md` §12; `interface.md`, Park map).
/// No clamp: the rectangle may hang off the map.
pub fn origin_from_rect(geom: &MapGeom, rx: i32, ry: i32, map: (i32, i32)) -> (i32, i32) {
    let side = i64::from(geom.side().max(1));
    let (wide, high) = (i64::from(map.0), i64::from(map.1));
    // Overview-bitmap pixels, truncated.
    let p = i64::from(rx - geom.map.x) * 2 * wide / side;
    let q = i64::from(ry - geom.map.y) * 2 * high / side;
    let (half_p, half_q) = (to_f32(p / 2), to_f32(q / 2));
    let (pf, qf, wf, hf) = (to_f32(p), to_f32(q), to_f32(wide), to_f32(high));
    let diag = (wf * wf + hf * hf).sqrt();
    let d1 = ((half_p + (qf / (2.0 * hf) - 0.5) * wf).powi(2)
        + (half_q + (pf / (2.0 * wf) - 0.5) * hf).powi(2))
    .sqrt();
    let d2 = ((half_p - (qf / (2.0 * hf) + 0.5) * wf).powi(2)
        + (half_q - (pf / (2.0 * wf) - 0.5) * hf).powi(2))
    .sqrt();
    let mut ox = trunc(wf * d1 / diag);
    let mut oy = trunc(hf * d2 / diag);
    if qf < (1.0 - pf / wf) * hf {
        ox = -ox;
    }
    if qf < (pf / wf - 1.0) * hf {
        oy = -oy;
    }
    (ox, oy)
}

fn to_f32(v: i64) -> f32 {
    // Map coordinates are a few hundred at most: exact in f32.
    v as f32
}

fn trunc(v: f32) -> i32 {
    #[expect(clippy::cast_possible_truncation, reason = "small map coordinates, NaN gives 0")]
    let t = v as i32;
    t
}

/// The open window.
#[derive(Debug, Clone)]
pub struct MapWindow {
    pub geom: MapGeom,
    /// The window's own layer switches, carried back to the view on closing.
    pub layers: Layers,
    pub dragging: bool,
    /// The overview, 256 × 256.
    overview: Vec<u8>,
}

impl MapWindow {
    pub fn new(view: Rect, layers: Layers) -> Self {
        Self { geom: MapGeom::new(view), layers, dragging: false, overview: Vec::new() }
    }

    pub fn refresh(&mut self, c: &Common) {
        self.overview = c.renderer.overview(c.sim.view(), self.layers, colour::MAP_PANEL);
    }

    /// The layer button under (`x`, `y`).
    pub fn button_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..7).find(|&i| self.geom.button(i).contains(x, y))
    }

    pub fn toggle(&mut self, i: usize) {
        if let Some(cat) = COLUMN.get(i) {
            self.layers = Layers(self.layers.0 ^ cat.bit());
        }
    }

    /// The new origin for a drag position, if the pointer is inside the diamond: the
    /// rectangle is centred on the pointer.
    pub fn drag_to(&self, x: i32, y: i32, camera: &Camera, map: (i32, i32)) -> Option<(i32, i32)> {
        if !self.geom.in_diamond(x, y) {
            return None;
        }
        let r = self.geom.view_rect(camera, map);
        Some(origin_from_rect(&self.geom, x - r.width / 2, y - r.height / 2, map))
    }

    pub fn tip(&self, x: i32, y: i32) -> Option<(usize, Rect, String)> {
        let i = self.button_at(x, y)?;
        let name = CATEGORY_NAMES.get(i)?;
        Some((i, self.geom.button(i), format!("{name} on/off")))
    }

    pub fn draw(&self, fb: &mut Framebuffer, c: &Common, camera: &Camera, map: (i32, i32)) {
        let g = &self.geom;
        fill(fb, g.panel, colour::MAP_PANEL);
        frame(fb, g.panel, colour::MAP_BORDER_OUTER);
        let inner = Rect::new(g.panel.x + 1, g.panel.y + 1, g.panel.width - 2, g.panel.height - 2);
        frame(fb, inner, colour::MAP_BORDER_INNER);
        let side = usize::try_from(g.side()).unwrap_or(0);
        let src = OVERVIEW_SIZE;
        for v in 0..side {
            let sy = v * src / side.max(1);
            for u in 0..side {
                let sx = u * src / side.max(1);
                if let Some(&p) = self.overview.get(sy * src + sx) {
                    let (x, y) = (g.map.x + to_i32(u), g.map.y + to_i32(v));
                    fb.set(x, y, p);
                }
            }
        }
        // The rectangle hangs past the map image, over the panel and the park view, and the
        // layer buttons are drawn over it (`m4-comparison.md`, difference D).
        outline_clipped(fb, g.view_rect(camera, map), g.view, colour::MAGENTA);
        for (i, cat) in COLUMN.iter().enumerate() {
            let on = self.layers.0 & cat.bit() != 0;
            let base = if on { LAYER_ON_BASE } else { LAYER_OFF_BASE };
            let b = g.button(i);
            c.sprite(fb, base + u32::try_from(i).unwrap_or(0), b.x, b.y);
        }
    }
}

/// Draws `r`'s one-pixel outline, keeping only the pixels inside `clip`: edges outside it
/// stay open rather than being closed along `clip`'s edge.
pub fn outline_clipped(fb: &mut Framebuffer, r: Rect, clip: Rect, colour: u8) {
    if r.is_empty() {
        return;
    }
    let area = r.intersect(clip);
    if area.is_empty() {
        return;
    }
    let mut put = |x: i32, y: i32| {
        if clip.contains(x, y) {
            fb.set(x, y, colour);
        }
    };
    for x in area.x..area.right() {
        put(x, r.y);
        put(x, r.bottom() - 1);
    }
    for y in area.y..area.bottom() {
        put(r.x, y);
        put(r.right() - 1, y);
    }
}

fn to_i32(v: usize) -> i32 {
    i32::try_from(v).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::ltrb;

    const MAP: (i32, i32) = (128, 128);

    fn geom() -> MapGeom {
        MapGeom::new(Rect::new(0, 0, 640, 480))
    }

    #[test]
    fn geometry_matches_the_spec() {
        let g = geom();
        assert_eq!(g.map, ltrb(160, 55, 480, 375));
        assert_eq!(g.panel, ltrb(155, 50, 485, 431));
        assert_eq!(g.view, Rect::new(0, 0, 640, 480));
        assert_eq!(g.button(0), Rect::new(162, 380, 45, 46));
        assert_eq!(g.button(6).x, 162 + 6 * 45);
        assert!(g.in_diamond(320, 215));
        assert!(g.in_diamond(161, 215));
        assert!(!g.in_diamond(160, 215), "|dx| + |dy| = 160 is outside");
        assert!(!g.in_diamond(170, 60));
    }

    /// The ideal inverse: ox ≈ (u + v − W)/2, oy ≈ (v − u + W)/2 for overview pixel (u, v).
    #[test]
    fn origin_formula_inverts_the_overview_mapping() {
        let g = geom();
        // Centre of the map: overview pixel (128, 128) at screen (160 + 160, 55 + 160).
        assert_eq!(origin_from_rect(&g, 320, 215, MAP), (64, 64));
        // Left corner (u 0, v 128): tile (0, 128).
        assert_eq!(origin_from_rect(&g, 160, 215, MAP), (0, 128));
        // Top corner (u 128, v 0): tile (0, 0).
        assert_eq!(origin_from_rect(&g, 320, 55, MAP), (0, 0));
        // Off the top-left of the diamond the signs flip: no clamp.
        let (ox, oy) = origin_from_rect(&g, 165, 60, MAP);
        assert!(ox < 0 && oy > 0, "({ox}, {oy})");
        let (ox, oy) = origin_from_rect(&g, 470, 60, MAP);
        assert!(ox > 0 && oy < 0, "({ox}, {oy})");
    }

    #[test]
    fn single_precision_stays_within_one_of_the_ideal() {
        let g = geom();
        for rx in (170..470).step_by(7) {
            for ry in (60..370).step_by(7) {
                let (ox, oy) = origin_from_rect(&g, rx, ry, MAP);
                let u = i64::from(rx - 160) * 256 / 320;
                let v = i64::from(ry - 55) * 256 / 320;
                let ideal = ((u + v - 128).div_euclid(2), (v - u + 128).div_euclid(2));
                assert!((i64::from(ox) - ideal.0).abs() <= 1, "x at ({rx}, {ry})");
                assert!((i64::from(oy) - ideal.1).abs() <= 1, "y at ({rx}, {ry})");
            }
        }
    }

    #[test]
    fn view_rect_round_trips_through_the_formula() {
        let g = geom();
        let cam = Camera::new((40, 50), Rect::new(0, 0, 640, 480));
        let r = g.view_rect(&cam, MAP);
        // 640 px = 8 tiles across = 16 overview pixels = 20 map pixels.
        assert_eq!(r.width, 20);
        let (ox, oy) = origin_from_rect(&g, r.x, r.y, MAP);
        // Map pixels are 1.25 per tile step, and both conversions truncate.
        assert!((ox - 40).abs() <= 2 && (oy - 50).abs() <= 2, "({ox}, {oy})");
    }

    #[test]
    fn view_rect_hangs_past_the_map_at_the_bottom_corner() {
        // O3a: at the bottom scroll limit (119, 129) the reference's rectangle starts on row
        // 365 and runs past the image's last row (374), under the layer buttons.
        let g = geom();
        let cam = Camera::new((119, 129), Rect::new(0, 0, 640, 480));
        let r = g.view_rect(&cam, MAP);
        assert_eq!(r.y, 365);
        assert!(r.bottom() > g.button(0).y, "{r:?}");
        // At the top limit it reaches above the panel.
        let cam = Camera::new((-12, -2), Rect::new(0, 0, 640, 480));
        assert!(g.view_rect(&cam, MAP).y < g.panel.y);
    }

    #[test]
    fn the_outline_is_clipped_to_the_view_and_left_open() {
        let mut fb = Framebuffer::new(park_platform::Size::new(40, 30));
        let clip = Rect::new(0, 0, 40, 20);
        outline_clipped(&mut fb, Rect::new(5, 10, 10, 20), clip, 7);
        let px = |fb: &Framebuffer, x: i32, y: i32| fb.get(x, y);
        assert_eq!((px(&fb, 5, 10), px(&fb, 14, 10)), (Some(7), Some(7)), "top corners");
        assert_eq!((px(&fb, 5, 19), px(&fb, 14, 19)), (Some(7), Some(7)), "sides to the clip");
        assert_eq!(px(&fb, 9, 19), Some(0), "no edge closed along the clip");
        assert_eq!((px(&fb, 5, 20), px(&fb, 9, 29)), (Some(0), Some(0)), "nothing outside");
        // Entirely outside: nothing drawn.
        outline_clipped(&mut fb, Rect::new(5, 25, 10, 3), clip, 9);
        assert!((0..40).all(|x| (20..30).all(|y| px(&fb, x, y) == Some(0))));
    }
}

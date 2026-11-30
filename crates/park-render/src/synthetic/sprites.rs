//! A sprite encoder and the shapes synthetic sprites are drawn with.

use crate::{Camera, Rect};

/// Encodes a sprite entry (`docs/formats/sprite.md`): opaque runs as literals, transparent
/// runs as skips. `pixels` is row-major, `None` for transparent.
pub fn encode(width: u16, height: u16, hotspot: (i16, i16), pixels: &[Option<u8>]) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&width.to_le_bytes());
    data.extend_from_slice(&height.to_le_bytes());
    data.extend_from_slice(&hotspot.0.to_le_bytes());
    data.extend_from_slice(&hotspot.1.to_le_bytes());
    data.push(0); // key colour, unused by these opcodes
    let w = usize::from(width);
    for y in 0..usize::from(height) {
        let row = pixels.get(y * w..(y + 1) * w).unwrap_or_default();
        let body = encode_row(row);
        let len = u16::try_from(body.len() + 2).unwrap_or(u16::MAX);
        data.extend_from_slice(&len.to_le_bytes());
        data.extend_from_slice(&body);
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    let mut out = u32::try_from(data.len()).unwrap_or(u32::MAX).to_le_bytes().to_vec();
    out.extend_from_slice(&data);
    out
}

fn encode_row(row: &[Option<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut i = 0;
    while i < row.len() {
        let opaque = row.get(i).is_some_and(Option::is_some);
        let run = row.iter().skip(i).take(256).take_while(|p| p.is_some() == opaque).count().max(1);
        let count = u8::try_from(run - 1).unwrap_or(u8::MAX);
        if opaque {
            body.extend_from_slice(&[1, count]);
            body.extend(row.iter().skip(i).take(run).map(|p| p.unwrap_or(0)));
        } else {
            body.extend_from_slice(&[3, count]);
        }
        i += run;
    }
    body
}

/// A sprite painted by a function of (column, row).
#[derive(Debug, Clone)]
pub struct Canvas {
    pub width: u16,
    pub height: u16,
    pub hotspot: (i16, i16),
    pub pixels: Vec<Option<u8>>,
}

impl Canvas {
    pub fn new(width: u16, height: u16, hotspot: (i16, i16)) -> Self {
        Self {
            width,
            height,
            hotspot,
            pixels: vec![None; usize::from(width) * usize::from(height)],
        }
    }

    /// Paints every pixel where `paint` returns a colour.
    #[must_use]
    pub fn paint(mut self, paint: impl Fn(i32, i32) -> Option<u8>) -> Self {
        let w = usize::from(self.width);
        for (i, px) in self.pixels.iter_mut().enumerate() {
            let (x, y) = (i32::try_from(i % w).unwrap_or(0), i32::try_from(i / w).unwrap_or(0));
            if let Some(c) = paint(x, y) {
                *px = Some(c);
            }
        }
        self
    }

    pub fn encode(&self) -> Vec<u8> {
        encode(self.width, self.height, self.hotspot, &self.pixels)
    }
}

/// Where (`x`, `y`) lies in a diamond `w` wide and `h` tall whose top-left is the origin:
/// 0 at the centre, 1 on the outline, above 1 outside (scaled by `w` · `h`).
pub fn diamond_distance(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let dx = (2 * x + 1 - w).abs() * h;
    let dy = (2 * y + 1 - h).abs() * w;
    (dx + dy, w * h)
}

/// The tile, relative to a footprint's bottom tile, that pixel (`x`, `y`) of a canvas with
/// `hotspot` belongs to, using the renderer's own pixel-to-tile rule, so synthetic tiles
/// cover the plane without gaps or overlaps.
fn tile_of(x: i32, y: i32, hotspot: (i16, i16)) -> (i32, i32) {
    // Origin (0, 0): tile (0, 0)'s anchor is at (0, 21).
    let camera = Camera::new((0, 0), Rect::new(0, 0, 1, 1));
    camera.tile_at(x + i32::from(hotspot.0), y + i32::from(hotspot.1) + 21)
}

/// A tile diamond 80 × 41 anchored at its bottom vertex, `fill` inside and `shore` along the
/// sides set in `mask` (NE 1, SE 2, SW 4, NW 8).
pub fn tile(fill: u8, shore: u8, mask: u8) -> Canvas {
    let hotspot = (-40, -41);
    Canvas::new(80, 41, hotspot).paint(move |x, y| {
        // The pixel-to-tile rule gives each diamond's top vertex to a box that ends a row
        // below it; the box to the right holds it at its left vertex.
        if tile_of(x, y, hotspot) != (0, 0) && (x, y) != (0, 20) {
            return None;
        }
        let (d, full) = diamond_distance(x, y + 1, 80, 42);
        let (right, top) = (x >= 40, y < 20);
        let side = match (right, top) {
            (true, true) => 1,
            (true, false) => 2,
            (false, false) => 4,
            (false, true) => 8,
        };
        Some(if mask & side != 0 && d * 5 > full * 4 { shore } else { fill })
    })
}

/// A footprint-`n` ground diamond with a block of `body` rising `tall` px from its middle,
/// anchored at the footprint's bottom vertex. `accent` marks the block's left edge so
/// mirroring and placement show.
pub fn block(n: u8, ground: u8, body: u8, accent: u8, tall: u16) -> Canvas {
    let n16 = u16::from(n.max(1));
    let (w, gh) = (80 * n16, 42 * n16 - 1);
    let h = gh + tall;
    let hot = (-i16::try_from(w / 2).unwrap_or(0), -i16::try_from(h).unwrap_or(0));
    let (wi, ti, gi, ni) = (i32::from(w), i32::from(tall), i32::from(gh), i32::from(n16));
    let quarter = wi / 4;
    Canvas::new(w, h, hot).paint(move |x, y| {
        if x >= quarter && x < wi - quarter && y < ti + gi / 2 {
            return Some(if x < quarter + 3 { accent } else { body });
        }
        let (tx, ty) = tile_of(x, y, hot);
        (tx > -ni && tx <= 0 && ty > -ni && ty <= 0).then_some(ground)
    })
}

/// A small upright figure `w` × `h` whose feet are `lift` px above the drawing position,
/// asymmetric (a nose pixel on the right) so mirroring shows. Rows from the top: hair,
/// skin, shirt (3 shades), trousers (2), as `colours` gives them.
pub fn figure(w: u16, h: u16, lift: i16, colours: [u8; 9], frame: u8) -> Canvas {
    let hot = (-i16::try_from(w / 2).unwrap_or(0), -i16::try_from(h).unwrap_or(0) - lift);
    let [s0, s1, s2, t0, t1, hair, k0, k1, k2] = colours;
    let (wi, hi) = (i32::from(w), i32::from(h));
    Canvas::new(w, h, hot).paint(move |x, y| {
        let band = y * 8 / hi;
        let stride = i32::from(frame % 4);
        let colour = match band {
            0 => hair,
            1 => [k0, k1, k2].get(usize::try_from(x % 3).unwrap_or(0)).copied().unwrap_or(k0),
            2 => s0,
            3 => s1,
            4 => s2,
            5 => t0,
            _ => t1,
        };
        let legs = band >= 6 && (x - stride).rem_euclid(wi / 2 + 1) == 0;
        let nose = band == 1 && x == wi - 1;
        let body = x > 0 && x < wi - 1;
        (body || nose).then_some(colour).filter(|_| !legs)
    })
}

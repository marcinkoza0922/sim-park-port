//! `park-tool sheet`: a sprite group's frames side by side, wrapped into rows.

use std::path::Path;

use anyhow::{bail, ensure};
use park_assets::GameData;
use park_formats::palette::Palette;
use park_formats::spd::ResourceType;
use park_formats::sprite::Sprite;

use crate::encode;

const GAP: usize = 4;
const MAX_ROW_WIDTH: usize = 1600;
const BACKGROUND: [u8; 4] = [40, 40, 48, 255];

/// The non-empty sprites of the group starting at flat ID `group`, in any archive.
pub fn frames(data: &GameData, group: u32) -> anyhow::Result<Vec<&Sprite>> {
    let index = data.index();
    match index.locate(ResourceType::SPRITE, group) {
        Some((_, start, 0)) if start == group => {}
        Some((_, start, entry)) => {
            bail!("{group} is entry {entry} of sprite group {start}, not a group ID")
        }
        None => bail!("no sprite group {group}"),
    }
    let ids = (group..).map_while(|id| {
        index.locate(ResourceType::SPRITE, id).filter(|&(_, g, _)| g == group).map(|_| id)
    });
    let frames: Vec<&Sprite> = ids
        .filter_map(|id| data.sprite(id))
        .filter(|s| s.width > 0 && s.height > 0)
        .collect();
    ensure!(!frames.is_empty(), "sprite group {group} has no non-empty frames");
    Ok(frames)
}

/// Draws `frames` into one PNG at `out`.
pub fn write(frames: &[&Sprite], palette: &Palette, out: &Path) -> anyhow::Result<()> {
    // Lay out left to right, wrapping rows at MAX_ROW_WIDTH.
    let mut placed = Vec::with_capacity(frames.len());
    let (mut x, mut y, mut row_h, mut width) = (0, 0, 0, 0);
    for frame in frames {
        let (w, h) = (usize::from(frame.width), usize::from(frame.height));
        if x > 0 && x + w > MAX_ROW_WIDTH {
            (x, y, row_h) = (0, y + row_h + GAP, 0);
        }
        placed.push((x, y));
        width = width.max(x + w);
        row_h = row_h.max(h);
        x += w + GAP;
    }
    let height = y + row_h;

    let mut canvas: Vec<u8> = BACKGROUND.repeat(width * height);
    for (frame, &(fx, fy)) in frames.iter().zip(&placed) {
        let rgba = frame.to_rgba(palette);
        let w = usize::from(frame.width);
        for (row, src) in rgba.chunks_exact(w * 4).enumerate() {
            let start = ((fy + row) * width + fx) * 4;
            let Some(dst) = canvas.get_mut(start..start + src.len()) else { continue };
            for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
                if s[3] == 255 {
                    *d = *s;
                }
            }
        }
    }
    encode::write_png(out, u32::try_from(width)?, u32::try_from(height)?, &canvas)
}

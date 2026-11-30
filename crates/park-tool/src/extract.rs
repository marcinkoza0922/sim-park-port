//! `park-tool extract`.

use std::fmt;
use std::fs;
use std::path::Path;

use anyhow::Context as _;
use park_formats::dwd::Dwd;
use park_formats::palette::{PALETTE_LEN, Palette};
use park_formats::spd::{Archive, ResourceType};
use park_formats::sprite::Sprite;
use park_formats::text;

use crate::encode;

#[derive(Debug, Default)]
pub struct Filter {
    pub kind: Option<u32>,
    pub group: Option<u32>,
}

#[derive(Debug, Default)]
pub struct Summary {
    sprites: usize,
    empty_sprites: usize,
    palettes: usize,
    sounds: usize,
    texts: usize,
    raw: usize,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} sprites (+{} empty, not written), {} palettes, {} sounds, {} texts, {} raw",
            self.sprites, self.empty_sprites, self.palettes, self.sounds, self.texts, self.raw
        )
    }
}

/// Writes each selected entry to `out/<type>-<group>/<index>.<ext>`.
pub fn run(
    archive: &Archive,
    out: &Path,
    filter: &Filter,
    palette: &Palette,
) -> anyhow::Result<Summary> {
    let mut summary = Summary::default();
    for (group, index, bytes) in archive.entries() {
        if filter.kind.is_some_and(|k| group.kind != ResourceType(k))
            || filter.group.is_some_and(|id| group.id != id)
        {
            continue;
        }
        let dir = out.join(format!("{}-{}", group.kind, group.id));
        fs::create_dir_all(&dir).with_context(|| dir.display().to_string())?;
        let stem = dir.join(format!("{index:03}"));
        let context = || format!("{} {} [{index}]", group.kind, group.id);
        let is_palette = matches!(group.kind, ResourceType::SPRITE | ResourceType::PALETTE)
            && bytes.len() == PALETTE_LEN;
        if is_palette {
            fs::write(stem.with_extension("pal"), bytes)?;
            encode::write_palette_png(&stem.with_extension("png"), &Palette::parse(bytes)?)?;
            summary.palettes += 1;
        } else if group.kind == ResourceType::SPRITE {
            let sprite = Sprite::parse(bytes).with_context(context)?;
            if sprite.width == 0 || sprite.height == 0 {
                summary.empty_sprites += 1; // PNG can't hold a 0×0 image
                continue;
            }
            let rgba = sprite.to_rgba(palette);
            let (w, h) = (u32::from(sprite.width), u32::from(sprite.height));
            encode::write_png(&stem.with_extension("png"), w, h, &rgba)?;
            summary.sprites += 1;
        } else if matches!(group.kind, ResourceType::SOUND | ResourceType::RIZZO_VOICE) {
            let sound = Dwd::parse(bytes).with_context(context)?;
            encode::write_wav(&stem.with_extension("wav"), &sound)?;
            summary.sounds += 1;
        } else if group.kind.is_text() {
            fs::write(stem.with_extension("txt"), text::decode(bytes))?;
            summary.texts += 1;
        } else {
            fs::write(stem.with_extension("bin"), bytes)?;
            summary.raw += 1;
        }
    }
    Ok(summary)
}

//! `park-tool extract`.

use std::fmt;
use std::fs;
use std::path::Path;

use anyhow::Context as _;
use park_formats::dwd::Dwd;
use park_formats::palette::Palette;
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

/// Writes each selected entry to `out/<type>-<group>/<index>.<ext>`. Sprites are drawn with
/// `palette`; palettes (type 4) are written as stored (`.pal`) plus a swatch of those values.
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
        // Only type 4 holds palettes. A sprite that happens to be 768 bytes long is a sprite.
        if group.kind == ResourceType::PALETTE {
            let palette = Palette::parse(bytes).with_context(context)?;
            fs::write(stem.with_extension("pal"), bytes)?;
            encode::write_palette_png(&stem.with_extension("png"), &palette)?;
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

#[cfg(test)]
mod tests {
    use park_formats::palette::PALETTE_LEN;
    use park_formats::spd::Builder;

    use super::*;

    /// A 4 × 151 sprite of `color`: 13 header bytes + 151 rows of 5 bytes = 768 bytes, the
    /// size of a palette.
    fn palette_sized_sprite(color: u8) -> Vec<u8> {
        let mut bytes = u32::try_from(PALETTE_LEN - 4).unwrap().to_le_bytes().to_vec();
        for v in [4u16, 151, 0, 0] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes.push(0); // key
        for _ in 0..151 {
            bytes.extend_from_slice(&[5, 0, 2, 3, color]);
        }
        bytes
    }

    #[test]
    fn palette_sized_sprites_are_sprites_and_only_type_4_is_a_palette() {
        let sprite = palette_sized_sprite(7);
        assert_eq!(sprite.len(), PALETTE_LEN);
        let mut b = Builder::new();
        b.group(ResourceType::SPRITE, 38251, vec![None, Some(sprite)]);
        b.group(ResourceType::PALETTE, 0, vec![Some(vec![9; PALETTE_LEN])]);
        let archive = Archive::parse(b.build()).unwrap();
        let out = std::env::temp_dir().join(format!("park-tool-extract-{}", std::process::id()));
        let mut colors = [[0; 3]; 256];
        colors[7] = [10, 200, 30];
        let summary = run(&archive, &out, &Filter::default(), &Palette::new(colors)).unwrap();
        assert_eq!((summary.sprites, summary.palettes), (1, 1));
        let sprite_dir = out.join(format!("{}-38251", ResourceType::SPRITE));
        assert!(sprite_dir.join("001.png").is_file());
        assert!(!sprite_dir.join("001.pal").exists());
        assert!(out.join(format!("{}-0", ResourceType::PALETTE)).join("000.pal").is_file());
        fs::remove_dir_all(out).unwrap();
    }
}

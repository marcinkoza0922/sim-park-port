//! 256-colour palettes: 768 bytes of 8-bit colour triples stored blue, green, red.
//! Spec: `docs/formats/sprite.md#palettes`. Colours are returned as RGB.

use crate::{Error, Result};

pub const PALETTE_LEN: usize = 768;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    colors: [[u8; 3]; 256],
}

impl Palette {
    pub fn new(colors: [[u8; 3]; 256]) -> Self {
        Self { colors }
    }

    /// Parses a stored palette: 256 triples in blue, green, red order.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() != PALETTE_LEN {
            return Err(Error::invalid(
                "palette",
                format!("{} bytes, expected {PALETTE_LEN}", data.len()),
            ));
        }
        let mut colors = [[0; 3]; 256];
        let (triples, _) = data.as_chunks::<3>();
        for (color, &[blue, green, red]) in colors.iter_mut().zip(triples) {
            *color = [red, green, blue];
        }
        Ok(Self { colors })
    }

    /// The colour at `index` as `[red, green, blue]`.
    pub fn color(&self, index: u8) -> [u8; 3] {
        self.colors.get(usize::from(index)).copied().unwrap_or_default()
    }

    pub fn colors(&self) -> &[[u8; 3]; 256] {
        &self.colors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bgr_triples_as_rgb() {
        let data: Vec<u8> = (0..PALETTE_LEN).map(|i| u8::try_from(i % 256).unwrap()).collect();
        let p = Palette::parse(&data).unwrap();
        assert_eq!(p.color(0), [2, 1, 0]);
        assert_eq!(p.color(255), [255, 254, 253]);
    }

    #[test]
    fn rejects_wrong_length() {
        Palette::parse(&[0; 767]).unwrap_err();
    }
}

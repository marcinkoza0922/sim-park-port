//! 256-colour palettes: 768 bytes of 8-bit RGB. Spec: `docs/formats/sprite.md#palettes`.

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

    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() != PALETTE_LEN {
            return Err(Error::invalid(
                "palette",
                format!("{} bytes, expected {PALETTE_LEN}", data.len()),
            ));
        }
        let mut colors = [[0; 3]; 256];
        let (triples, _) = data.as_chunks::<3>();
        for (color, rgb) in colors.iter_mut().zip(triples) {
            *color = *rgb;
        }
        Ok(Self { colors })
    }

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
    fn parses_rgb_triples() {
        let data: Vec<u8> = (0..PALETTE_LEN).map(|i| u8::try_from(i % 256).unwrap()).collect();
        let p = Palette::parse(&data).unwrap();
        assert_eq!(p.color(0), [0, 1, 2]);
        assert_eq!(p.color(255), [253, 254, 255]);
    }

    #[test]
    fn rejects_wrong_length() {
        Palette::parse(&[0; 767]).unwrap_err();
    }
}

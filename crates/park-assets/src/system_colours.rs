//! The Windows static system colours that replace palette entries 0–9 and 246–255
//! (`docs/research/behaviour/park-rendering.md` §1).

use park_formats::palette::Palette;

/// Entries 0–9, then 246–255, as RGB: the standard Windows static colours.
pub const SYSTEM_COLOURS: [(u8, [u8; 3]); 20] = [
    (0, [0, 0, 0]),
    (1, [128, 0, 0]),
    (2, [0, 128, 0]),
    (3, [128, 128, 0]),
    (4, [0, 0, 128]),
    (5, [128, 0, 128]),
    (6, [0, 128, 128]),
    (7, [192, 192, 192]),
    (8, [192, 220, 192]),
    (9, [166, 202, 240]),
    (246, [255, 251, 240]),
    (247, [160, 160, 164]),
    (248, [128, 128, 128]),
    (249, [255, 0, 0]),
    (250, [0, 255, 0]),
    (251, [255, 255, 0]),
    (252, [0, 0, 255]),
    (253, [255, 0, 255]),
    (254, [0, 255, 255]),
    (255, [255, 255, 255]),
];

/// `palette` with the system colours substituted: the screen palette the game builds at
/// start-up and never changes afterwards.
pub fn with_system_colours(palette: &Palette) -> Palette {
    let mut colors = *palette.colors();
    for (index, rgb) in SYSTEM_COLOURS {
        if let Some(slot) = colors.get_mut(usize::from(index)) {
            *slot = rgb;
        }
    }
    Palette::new(colors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_the_twenty_system_entries() {
        let palette = with_system_colours(&Palette::new([[7, 7, 7]; 256]));
        assert_eq!(palette.color(0), [0, 0, 0]);
        assert_eq!(palette.color(9), [166, 202, 240]);
        assert_eq!(palette.color(10), [7, 7, 7]);
        assert_eq!(palette.color(245), [7, 7, 7]);
        assert_eq!(palette.color(246), [255, 251, 240]);
        assert_eq!(palette.color(251), [255, 255, 0]);
    }
}

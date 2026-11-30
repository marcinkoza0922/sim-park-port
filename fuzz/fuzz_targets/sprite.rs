#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::palette::Palette;
use park_formats::sprite::Sprite;

fuzz_target!(|data: &[u8]| {
    if let Ok(sprite) = Sprite::parse(data) {
        let rgba = sprite.to_rgba(&Palette::new([[1, 2, 3]; 256]));
        assert_eq!(rgba.len(), usize::from(sprite.width) * usize::from(sprite.height) * 4);
    }
});

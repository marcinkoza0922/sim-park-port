#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::bmp::Bmp;

fuzz_target!(|data: &[u8]| {
    if let Ok(bmp) = Bmp::parse(data) {
        let pixels = usize::try_from(bmp.width).unwrap() * usize::try_from(bmp.height).unwrap();
        assert_eq!(bmp.pixels.len(), pixels);
        assert_eq!(bmp.to_rgba().len(), pixels * 4);
    }
});

#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::dwd::Dwd;

fuzz_target!(|data: &[u8]| {
    if let Ok(sound) = Dwd::parse(data) {
        assert!(sound.data.len() <= data.len());
    }
});

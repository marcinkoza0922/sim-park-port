#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::ini::{self, Ini};

fuzz_target!(|data: &[u8]| {
    let parsed = Ini::from_bytes(data);
    // Writing and reading back gives the same file.
    assert_eq!(Ini::parse(&parsed.to_text()), parsed);
    for section in parsed.sections() {
        for (key, value) in parsed.entries(section) {
            assert!(parsed.get(section, key).is_some());
            let _ = ini::classify(value);
        }
    }
    let mut edited = parsed.clone();
    edited.set("fuzz", "key", "value");
    assert_eq!(edited.get("FUZZ", "KEY"), Some("value"));
});

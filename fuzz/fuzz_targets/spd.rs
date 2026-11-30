#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::spd::Archive;

fuzz_target!(|data: &[u8]| {
    if let Ok(archive) = Archive::parse(data.to_vec()) {
        for (group, index, bytes) in archive.entries() {
            assert_eq!(archive.get(group.kind, group.id, index), Some(bytes));
        }
    }
});

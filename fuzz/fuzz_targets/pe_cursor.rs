#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::pe_cursor;

fuzz_target!(|data: &[u8]| {
    if let Ok(cursors) = pe_cursor::parse_cursors(data) {
        for cur in cursors.values() {
            assert_eq!(cur.rgba.len(), usize::from(cur.width) * usize::from(cur.height) * 4);
        }
    }
    let _ = pe_cursor::decode_cursor_dib(data);
});

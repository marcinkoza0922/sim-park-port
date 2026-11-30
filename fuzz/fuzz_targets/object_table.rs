#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::object_table::{Body, ObjectRecord, ObjectTable};

fuzz_target!(|data: &[u8]| {
    if let Ok(record) = ObjectRecord::parse(data) {
        let body_len = data.len() - 5 - usize::from(data[4]);
        assert!(Body::lengths(record.category).contains(&body_len));
        assert_eq!(record.body.natural().is_some(), record.body.structure().is_none());
        let _ = record.body.references().count();
    }
    // The same bytes split into records at every 0xFF byte.
    if let Ok(table) = ObjectTable::parse(data.split(|&b| b == 0xFF)) {
        for record in table.records() {
            assert_eq!(table.get(record.id), Some(record));
        }
    }
});

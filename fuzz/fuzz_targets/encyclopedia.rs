#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::encyclopedia::Page;

fuzz_target!(|data: &[u8]| {
    if let Ok(page) = Page::parse(data) {
        assert!(!page.name.is_empty() && !page.list_heading.is_empty());
    }
});

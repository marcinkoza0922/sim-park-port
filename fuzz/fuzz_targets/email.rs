#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::email::Email;

fuzz_target!(|data: &[u8]| {
    if let Ok(email) = Email::parse(data) {
        assert!(email.body_lines().count() >= 1);
    }
});

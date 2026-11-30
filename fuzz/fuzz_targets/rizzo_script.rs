#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::rizzo_script::{Script, Token, Track};

fuzz_target!(|data: &[u8]| {
    if let Ok(script) = Script::parse(data, Track::Mouth) {
        assert!(!script.tokens.iter().any(|t| matches!(t, Token::S(_))));
    }
    let _ = Script::parse(data, Track::Gesture);
});

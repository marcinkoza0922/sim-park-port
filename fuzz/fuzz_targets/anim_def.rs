#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::anim_def::AnimDef;

fuzz_target!(|data: &[u8]| {
    if let Ok(def) = AnimDef::parse(data) {
        let lists = [&def.toward, &def.away, &def.loop_frames, &def.turn];
        for frames in lists.into_iter().flatten() {
            assert!(frames.len() >= frames.0.len() as u64);
            assert!(frames.iter().take(64).count() <= 64);
            let _ = frames.to_string();
        }
    }
});

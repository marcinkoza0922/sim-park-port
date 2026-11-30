#![no_main]

use libfuzzer_sys::fuzz_target;
use park_smacker::Smacker;

fuzz_target!(|data: &[u8]| {
    let Ok(mut video) = Smacker::new(data) else { return };
    let header = video.header().clone();
    let pixels = usize::try_from(header.width * header.height).unwrap();
    // Every frame, then a loop back and a few more: exercises the ring-frame path.
    for _ in 0..header.frame_count.saturating_add(4).min(4096) {
        match video.next_frame() {
            Ok(Some(frame)) => assert_eq!(frame.pixels.len(), pixels),
            Ok(None) => video.loop_back(),
            Err(_) => {}
        }
    }
});

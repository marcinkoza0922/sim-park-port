#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::prk::{Container, Park};

fuzz_target!(|data: &[u8]| {
    let container = Container::parse(data);
    if let Ok(park) = Park::parse(data) {
        assert!(container.is_ok());
        // Every chunk is kept, so writing back gives the same file.
        assert_eq!(park.to_bytes(), data);
        let map = &park.map;
        assert_eq!(map.terrain.len(), usize::from(map.width) * usize::from(map.height));
        for i in 0..map.terrain.len() {
            let _ = map.expected_edge_mask(i);
        }
        let _ = map.name();
        let _ = park.stat.date();
        for s in &park.species {
            assert!(s.weekly().len() <= 50);
        }
        for e in &park.emails {
            let _ = e.entry();
        }
    }
});

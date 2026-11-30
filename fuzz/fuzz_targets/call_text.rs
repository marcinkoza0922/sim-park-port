#![no_main]

use libfuzzer_sys::fuzz_target;
use park_formats::call_text::identify::{Outcome, Plain};
use park_formats::call_text::{self, Resource};

fuzz_target!(|data: &[u8]| {
    for group in [call_text::CREDITS_GROUP, call_text::IDENTIFY_GROUP, call_text::CALL_GROUP] {
        if let Ok(Resource::Identify(tree)) = Resource::parse(group, data) {
            assert!(tree.root().is_some());
            for node in &tree.nodes {
                let _ = Plain(&node.statement).to_string();
                if let Outcome::Question { .. } = node.outcome {
                    assert!(tree.node(&format!("{}0", node.path)).is_some());
                    assert!(tree.node(&format!("{}1", node.path)).is_some());
                }
            }
        }
    }
});

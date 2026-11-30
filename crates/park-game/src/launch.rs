//! The start-up sequence and the launch flow: main menu, name and difficulty, park location,
//! park map choice (`interface.md`). All positions are on the 640 × 480 panel.

pub mod location;
pub mod map_choice;
pub mod menu;
pub mod name;
pub mod startup;

use crate::ui::tooltip::Tip;
use crate::ui::{Rect, ltrb};

/// Back on the name and location screens (the arrow is part of the background).
pub const BACK: Rect = ltrb(84, 365, 148, 388);
/// Back on the map choice screen (sprite 99 drawn there).
pub const MAP_BACK: Rect = ltrb(84, 366, 148, 389);
/// Next (the curved arrow), and Start Game on the map choice screen.
pub const NEXT: Rect = ltrb(470, 360, 560, 410);

/// Tooltip keys of the launch screens.
pub const TIP_BACK: u32 = 1;
pub const TIP_NEXT: u32 = 2;

/// The Back/Next tooltip under (`x`, `y`).
pub fn back_next_tip(x: i32, y: i32, back: Rect, next_caption: &str) -> Option<Tip> {
    if back.contains(x, y) {
        Some(Tip { key: TIP_BACK, anchor: back, text: "Back".into(), above: false })
    } else if NEXT.contains(x, y) {
        Some(Tip { key: TIP_NEXT, anchor: NEXT, text: next_caption.into(), above: false })
    } else {
        None
    }
}

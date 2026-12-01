//! Pointer cursor cache for `window.rs`: maps [`Cursor`] to winit's default or custom cursors,
//! caching each custom cursor ID so setting the same ID across frames does not recreate OS handles.

use std::collections::BTreeMap;

use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, CustomCursor, Window};

use crate::game::Cursor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppliedCursor {
    Unset,
    Default,
    Custom(u16),
}

pub(super) struct CursorCache {
    /// Cached platform cursors by custom cursor ID (`None` if creation failed).
    custom: BTreeMap<u16, Option<CustomCursor>>,
    applied: AppliedCursor,
}

impl CursorCache {
    pub(super) fn new() -> Self {
        Self { custom: BTreeMap::new(), applied: AppliedCursor::Unset }
    }

    /// Forces the next [`Self::sync`] to re-apply the cursor to `window` (used after an `egui`
    /// overlay releases cursor ownership).
    #[cfg(feature = "egui")]
    pub(super) fn invalidate(&mut self) {
        self.applied = AppliedCursor::Unset;
    }

    pub(super) fn sync(&mut self, window: &Window, event_loop: &ActiveEventLoop, cursor: &Cursor) {
        let desired = match cursor {
            Cursor::Default => AppliedCursor::Default,
            Cursor::Custom { id, .. } => AppliedCursor::Custom(*id),
        };
        if self.applied == desired {
            return;
        }
        match cursor {
            Cursor::Default => window.set_cursor(CursorIcon::Default),
            Cursor::Custom { id, image } => {
                let id = *id;
                let cached =
                    self.custom.entry(id).or_insert_with(|| {
                        match CustomCursor::from_rgba(
                            image.rgba.clone(),
                            image.width,
                            image.height,
                            image.hotspot_x,
                            image.hotspot_y,
                        ) {
                            Ok(source) => Some(event_loop.create_custom_cursor(source)),
                            Err(e) => {
                                log::warn!("custom cursor {id} rejected: {e}; using default arrow");
                                None
                            }
                        }
                    });
                match cached {
                    Some(custom) => window.set_cursor(custom.clone()),
                    None => window.set_cursor(CursorIcon::Default),
                }
            }
        }
        self.applied = desired;
    }
}

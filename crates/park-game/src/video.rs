//! Full-screen Smacker playback for the start-up sequence (`interface.md`, Start-up
//! sequence): frames centred in the framebuffer, the video's own palette while it plays.
//!
//! A video that is missing or doesn't decode counts as already finished, so the player's
//! rip (whose `INTRO.SMK` and `BOSS.SMK` are blank single frames) simply moves on.

use std::path::Path;

use park_platform::{Framebuffer, Palette};
use park_smacker::Smacker;

/// A playing video.
#[derive(Debug)]
pub struct Video {
    smk: Smacker<Vec<u8>>,
    /// Milliseconds per frame.
    frame_ms: u64,
    /// When the next frame is due, in shell milliseconds.
    next_at: u64,
    width: usize,
    height: usize,
    /// Rows are stored once and shown twice.
    doubled: bool,
    pixels: Vec<u8>,
    palette: [[u8; 3]; 256],
    shown: bool,
    done: bool,
}

impl Video {
    /// Opens `path` and decodes its first frame at time `now`. `None` if the file is missing or
    /// isn't a playable Smacker file.
    pub fn open(path: &Path, now: u64) -> Option<Self> {
        let bytes = std::fs::read(path)
            .inspect_err(|e| log::warn!("video {}: {e}", path.display()))
            .ok()?;
        let smk = Smacker::new(bytes)
            .inspect_err(|e| log::warn!("video {}: {e}", path.display()))
            .ok()?;
        let header = smk.header();
        let frame_ms = u64::try_from(header.frame_duration().as_millis()).unwrap_or(100).max(1);
        let width = usize::try_from(header.width).ok()?;
        let height = usize::try_from(header.height).ok()?;
        let doubled = header.is_y_scaled();
        let mut video = Self {
            smk,
            frame_ms,
            next_at: now,
            width,
            height,
            doubled,
            pixels: Vec::new(),
            palette: [[0; 3]; 256],
            shown: false,
            done: false,
        };
        video.update(now);
        Some(video)
    }

    /// Advances to the frame due at `now`.
    pub fn update(&mut self, now: u64) {
        while !self.done && now >= self.next_at {
            match self.smk.next_frame() {
                Ok(Some(frame)) => {
                    self.pixels.clear();
                    self.pixels.extend_from_slice(frame.pixels);
                    self.palette = *frame.palette;
                    self.shown = true;
                    self.next_at += self.frame_ms;
                }
                Ok(None) => self.done = true,
                // A bad frame keeps the previous picture; the next call continues after it.
                Err(e) => {
                    log::warn!("video: {e}");
                    self.next_at += self.frame_ms;
                }
            }
        }
    }

    /// The last frame has been shown for its full duration.
    pub fn finished(&self) -> bool {
        self.done
    }

    /// Draws the current frame centred, replacing the palette.
    pub fn draw(&self, fb: &mut Framebuffer, palette: &mut Palette) {
        fb.fill(0);
        if !self.shown {
            return;
        }
        *palette.colors_mut() = self.palette;
        let rows = if self.doubled { self.height * 2 } else { self.height };
        let fw = usize::try_from(fb.width()).unwrap_or(0);
        let fh = usize::try_from(fb.height()).unwrap_or(0);
        let x0 = i64::try_from(fw).unwrap_or(0) / 2 - i64::try_from(self.width).unwrap_or(0) / 2;
        let y0 = i64::try_from(fh).unwrap_or(0) / 2 - i64::try_from(rows).unwrap_or(0) / 2;
        for row in 0..rows {
            let src_row = if self.doubled { row / 2 } else { row };
            let Some(src) = self.pixels.get(src_row * self.width..(src_row + 1) * self.width)
            else {
                continue;
            };
            let y = y0 + i64::try_from(row).unwrap_or(0);
            let (Ok(y), true) = (u32::try_from(y), y >= 0) else { continue };
            let Some(dst) = fb.row_mut(y) else { continue };
            for (i, &p) in src.iter().enumerate() {
                let x = x0 + i64::try_from(i).unwrap_or(0);
                if let Some(d) = usize::try_from(x).ok().and_then(|x| dst.get_mut(x)) {
                    *d = p;
                }
            }
        }
    }
}

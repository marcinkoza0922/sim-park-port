//! Where Rizzo's videos go (`rizzo.md` "Videos"): each is aligned in the window (left edge,
//! centred, bottom edge), which on the 640 × 480 screen gives the spec's positions; the snack
//! scenes are offsets from the bottom entry video's corner.

use park_sim::AppearanceSide;

use super::clip::Clip;
use crate::common::Common;

/// Rizzo's area: four columns wider than `RIZBOD`.
pub const AREA: (i32, i32) = (196, 312);
/// `RIZHEAD` from the body's origin.
pub const HEAD_OFFSET: (i32, i32) = (62, 42);
/// The snack scenes from the bottom entry video's top-left corner.
const PICTEE_OFFSET: (i32, i32) = (10, -70);
const CATFLY_OFFSET: (i32, i32) = (-10, -120);

/// Rizzo's videos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Video {
    /// Peeks: a hand waving in from the left edge, from the bottom edge, his head at the left.
    WaveSide,
    WaveBottom,
    Head,
    /// `HEDAPS01`.
    HeadPeek,
    /// Entries and exits.
    Heave,
    JumpAway,
    JumpIn,
    JumpOut,
    /// The speaking body (`RIZBOD`); the head is [`Video::Head`] (`RIZHEAD`).
    Body,
    /// Snack scenes.
    Pictee,
    CatchFly,
}

impl Video {
    /// The peek video the sim chose (0 left hand, 1 bottom hand, 2 head).
    pub fn peek(index: u8) -> Self {
        match index {
            1 => Self::WaveBottom,
            2 => Self::HeadPeek,
            _ => Self::WaveSide,
        }
    }

    pub fn file(self) -> &'static str {
        match self {
            Self::WaveSide => "WAVESI01.SMK",
            Self::WaveBottom => "WAVBOT1.SMK",
            Self::Head => "RIZHEAD.SMK",
            Self::HeadPeek => "HEDAPS01.SMK",
            Self::Heave => "BHEAVE01.SMK",
            Self::JumpAway => "JUMPDIS1.SMK",
            Self::JumpIn => "JIN.SMK",
            Self::JumpOut => "JOUT.SMK",
            Self::Body => "RIZBOD.SMK",
            Self::Pictee => "PICTEE.SMK",
            Self::CatchFly => "CATFLY01.SMK",
        }
    }
}

/// The window the videos are aligned in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
}

impl Layout {
    pub fn of(c: &Common) -> Self {
        let s = c.screen();
        Self { width: s.width, height: s.height }
    }

    /// Centred across the window.
    fn centre(self, w: i32) -> i32 {
        (self.width - w) / 2
    }

    fn bottom(self, h: i32) -> i32 {
        self.height - h
    }

    /// The top-left corner of `v` (whose size is `clip`'s).
    pub fn place(self, video: Video, clip: Option<&Clip>) -> (i32, i32) {
        let (width, height) = clip.map_or((0, 0), |clip| {
            (i32::try_from(clip.width).unwrap_or(0), i32::try_from(clip.height).unwrap_or(0))
        });
        let heave = (self.centre(AREA.0), self.bottom(84));
        match video {
            Video::WaveSide | Video::HeadPeek => (0, (self.height - height) / 2),
            Video::WaveBottom | Video::JumpAway => (self.centre(width), self.bottom(height)),
            Video::Heave => (self.centre(AREA.0), self.bottom(height)),
            Video::JumpIn | Video::JumpOut => (0, self.bottom(height)),
            Video::Pictee => (heave.0 + PICTEE_OFFSET.0, heave.1 + PICTEE_OFFSET.1),
            Video::CatchFly => (heave.0 + CATFLY_OFFSET.0, heave.1 + CATFLY_OFFSET.1),
            Video::Body => self.origin(AppearanceSide::Bottom),
            Video::Head => {
                let (left, top) = self.origin(AppearanceSide::Bottom);
                (left + HEAD_OFFSET.0, top + HEAD_OFFSET.1)
            }
        }
    }

    /// Rizzo's origin (his area's and the body's top-left corner).
    pub fn origin(self, side: AppearanceSide) -> (i32, i32) {
        let y = self.bottom(AREA.1);
        match side {
            AppearanceSide::Bottom => (self.centre(AREA.0), y),
            AppearanceSide::Left => (0, y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(w: usize, h: usize) -> Clip {
        Clip { width: w, height: h, frame_ms: 100, frames: vec![] }
    }

    #[test]
    fn the_spec_positions_on_the_640_by_480_screen() {
        let l = Layout { width: 640, height: 480 };
        let at = |v, w, h| l.place(v, Some(&clip(w, h)));
        assert_eq!(at(Video::WaveSide, 80, 156), (0, 162));
        assert_eq!(at(Video::WaveBottom, 64, 84), (288, 396));
        assert_eq!(at(Video::HeadPeek, 60, 188), (0, 146));
        assert_eq!(at(Video::Heave, 196, 84), (222, 396));
        assert_eq!(at(Video::JumpAway, 364, 380), (138, 100));
        assert_eq!(at(Video::JumpIn, 192, 312), (0, 168));
        assert_eq!(at(Video::JumpOut, 192, 312), (0, 168));
        assert_eq!(at(Video::Pictee, 160, 168), (232, 326));
        assert_eq!(at(Video::CatchFly, 244, 228), (212, 276));
        assert_eq!(l.origin(AppearanceSide::Bottom), (222, 168));
        assert_eq!(l.origin(AppearanceSide::Left), (0, 168));
    }
}

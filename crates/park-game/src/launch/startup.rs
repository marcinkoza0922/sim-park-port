//! The start-up sequence (`interface.md`, Start-up sequence): the Maxis Kids logo, `INTRO.SMK`,
//! the title while loading, `BOSS.SMK`, then the main menu. Only typed keys skip.

use park_platform::{Framebuffer, Palette};

use crate::common::Common;
use crate::input::Input;
use crate::screen::Next;
use crate::video::Video;

/// How long the logo stays without a key.
pub const LOGO_MS: u64 = 2_000;
/// How long the title stays. The original shows it while building its simulation data, which
/// the port does before the logo; this keeps it on screen long enough to be seen.
pub const TITLE_MS: u64 = 200;

const LOGO: u32 = 1;
const TITLE: u32 = 2;

#[derive(Debug)]
enum Step {
    Logo { since: u64 },
    Intro(Option<Video>),
    Title { since: u64 },
    Boss(Option<Video>),
}

#[derive(Debug)]
pub struct Startup {
    step: Step,
}

impl Startup {
    pub fn new(c: &Common) -> Self {
        Self { step: Step::Logo { since: c.now } }
    }

    /// Which step is showing, for tests and traces.
    pub fn step_name(&self) -> &'static str {
        match self.step {
            Step::Logo { .. } => "logo",
            Step::Intro(_) => "intro",
            Step::Title { .. } => "title",
            Step::Boss(_) => "boss",
        }
    }

    pub fn input(&mut self, input: Input, c: &mut Common) -> Option<Next> {
        if !matches!(input, Input::Char(_) | Input::Press(..)) {
            return None;
        }
        match self.step {
            // A key during the logo skips the intro video too.
            Step::Logo { .. } | Step::Intro(_) => self.step = Step::Title { since: c.now },
            Step::Boss(_) => return Some(Next::MainMenu),
            Step::Title { .. } => {}
        }
        None
    }

    pub fn update(&mut self, c: &mut Common) -> Option<Next> {
        let now = c.now;
        match &mut self.step {
            Step::Logo { since } if now >= *since + LOGO_MS => {
                self.step =
                    Step::Intro(c.video_path("INTRO.SMK").and_then(|p| Video::open(&p, now)));
            }
            Step::Intro(video) => {
                if let Some(v) = video {
                    v.update(now);
                }
                if video.as_ref().is_none_or(Video::finished) {
                    self.step = Step::Title { since: now };
                }
            }
            Step::Title { since } if now >= *since + TITLE_MS => {
                self.step = Step::Boss(c.video_path("BOSS.SMK").and_then(|p| Video::open(&p, now)));
            }
            Step::Boss(video) => {
                if let Some(v) = video {
                    v.update(now);
                }
                if video.as_ref().is_none_or(Video::finished) {
                    return Some(Next::MainMenu);
                }
            }
            Step::Logo { .. } | Step::Title { .. } => {}
        }
        None
    }

    pub fn draw(&self, fb: &mut Framebuffer, palette: &mut Palette, c: &Common) {
        match &self.step {
            Step::Logo { .. } => {
                fb.fill(0);
                c.sprite(fb, LOGO, 0, 0);
            }
            Step::Title { .. } => {
                fb.fill(0);
                c.sprite(fb, TITLE, 0, 0);
            }
            Step::Intro(Some(v)) | Step::Boss(Some(v)) => v.draw(fb, palette),
            Step::Intro(None) | Step::Boss(None) => fb.fill(0),
        }
    }
}

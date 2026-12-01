//! Playing an appearance (`rizzo.md` §6–§8): a list of steps (videos, 250 ms pauses and
//! speaking steps) walked on the shell clock, with dismissal by a press.
//!
//! What stays on screen between the steps (R13, `rizzo.md` questions 3 and 4): nothing is
//! cleared unless a step says so. Speech repaints only Rizzo's area, so the snack scene's last
//! frame stays outside it (a [`Frame`] leftover) until the exit paints over it or the final
//! redraw. The snack scene can't be stopped: a press during it gets the farewell while the
//! scene is held, then the park view is redrawn, the scene plays to its end, 2703's sound
//! plays with no picture, and after the pause the appearance ends without a redraw.

use std::collections::VecDeque;
use std::sync::Arc;

use park_formats::rizzo_script::Token;

use super::SNACK_LINE;
use super::clip::Clip;
use super::script::{TICK_MS, builtin_mouth, gesture_frames, mouth_frames, tokens};
use park_formats::rizzo_script::Track;

/// The pauses between the parts.
pub const PAUSE_MS: u64 = 250;

/// Duration of [`SNACK_LINE`] (2703) when played with no picture after a mid-snack dismissal
/// (O3d: 29 mouth ticks = 3,625 ms, plus the 250 ms pause = 3,875 ms).
pub fn snack_line_ms() -> u64 {
    let mouth = builtin_mouth(SNACK_LINE).unwrap_or("");
    let ticks = mouth_frames(&tokens(mouth, Track::Mouth), 0).len();
    u64::try_from(ticks).unwrap_or(0) * TICK_MS
}

/// Which part of the appearance a video is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The entry: its last frame stays through the pause.
    Entry,
    /// The snack scene: the park view is redrawn before it (the entry picture goes); it can't
    /// be stopped, and its last frame stays outside Rizzo's area.
    Snack,
    /// The rest of a snack scene held by a dismissal, from this frame on.
    SnackRest { from: usize },
    /// The exit: Rizzo's picture goes first, and presses no longer dismiss him.
    Exit,
}

/// One part of an appearance.
#[derive(Debug, Clone)]
pub enum Step {
    /// A video played once (frames 0 to *n* − 2) at (x, y), with a voice clip at its start.
    Video {
        clip: Option<Arc<Clip>>,
        at: (i32, i32),
        sound: Option<u32>,
        part: Part,
    },
    Pause,
    /// A voice clip with its mouth and gesture scripts.
    Speak {
        clip: u32,
        mouth: Vec<Token>,
        gesture: Vec<Token>,
    },
    /// A voice clip with no picture, holding the current frame for `duration_ms` (O3d: 2703
    /// after a mid-snack dismissal).
    Voice {
        clip: u32,
        duration_ms: u64,
    },
    /// The park view is redrawn: no picture and no leftovers.
    Redraw,
}

/// A video frame on screen: the clip, the frame and its top-left corner.
#[derive(Debug, Clone)]
pub struct Frame {
    pub clip: Arc<Clip>,
    pub frame: usize,
    pub at: (i32, i32),
}

/// What is on screen in Rizzo's place.
#[derive(Debug, Clone, Default)]
pub enum Picture {
    #[default]
    None,
    Video {
        clip: Arc<Clip>,
        frame: usize,
        at: (i32, i32),
    },
    /// `RIZBOD` and `RIZHEAD` at their current frames.
    Rizzo,
}

/// A step under way.
#[derive(Debug, Clone)]
enum Current {
    Video { clip: Option<Arc<Clip>>, at: (i32, i32), part: Part, end_ms: u64 },
    Pause,
    Voice { end_ms: u64 },
    Speak { head: Vec<u8>, body: Vec<u8> },
}

/// What the player asks of the shell after an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cue {
    /// Start this clip on the voice channel.
    pub voice: Option<u32>,
    /// The appearance is over.
    pub done: bool,
}

#[derive(Debug, Clone)]
pub struct Player {
    steps: VecDeque<Step>,
    current: Option<(Current, u64)>,
    pub picture: Picture,
    /// The current `RIZHEAD` and `RIZBOD` frames.
    pub head: u8,
    pub body: u8,
    /// Rizzo's area (x, y, width, height), which speech repaints.
    pub area: (i32, i32, i32, i32),
    /// The snack scene's last frame, left on screen outside Rizzo's area.
    pub leftover: Option<Frame>,
    farewell: Speak,
    dismissal: Dismissal,
    /// The appearance ends without a redraw (a dismissed snack scene).
    no_final_redraw: bool,
    done: bool,
}

/// Whether a press dismisses him: steps before the exit can be dismissed once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dismissal {
    Allowed,
    /// Pressed: at the end of the pause if one is under way, else at once.
    Pending,
    /// Dismissed, or the exit has started.
    Over,
}

/// A speaking step's clip and scripts.
type Speak = (u32, Vec<Token>, Vec<Token>);

/// The first frame shown and the last (*n* − 2) of a video part.
fn frames(clip: Option<&Arc<Clip>>, part: Part) -> (usize, usize) {
    let last = clip.map_or(0, |c| c.len().saturating_sub(2));
    let first = if let Part::SnackRest { from } = part { from.min(last) } else { 0 };
    (first, last)
}

impl Player {
    /// `farewell` is the dismissal's clip with its scripts; `area` is Rizzo's area.
    pub fn new(steps: Vec<Step>, farewell: Speak, area: (i32, i32, i32, i32)) -> Self {
        Self {
            steps: steps.into(),
            current: None,
            picture: Picture::None,
            head: 0,
            body: 0,
            area,
            leftover: None,
            farewell,
            dismissal: Dismissal::Allowed,
            no_final_redraw: false,
            done: false,
        }
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// What stays on screen once the appearance is over: the scene's last frame after a
    /// dismissed snack scene (the appearance ends without a redraw), else nothing.
    pub fn residue(&self) -> Option<Frame> {
        let Picture::Video { clip, frame, at } = &self.picture else { return None };
        self.no_final_redraw.then(|| Frame { clip: Arc::clone(clip), frame: *frame, at: *at })
    }

    /// A press anywhere: dismisses him once, before the exit (at the end of a pause if one is
    /// under way: the loop doesn't look at messages then).
    pub fn press(&mut self) {
        if self.dismissal == Dismissal::Allowed {
            self.dismissal = Dismissal::Pending;
        }
    }

    fn dismiss(&mut self) -> Option<u32> {
        self.dismissal = Dismissal::Over;
        self.steps.clear();
        let (clip, mouth, gesture) = self.farewell.clone();
        self.steps.push_back(Step::Speak { clip, mouth, gesture });
        // The snack scene carries on after the farewell (R13 question 4).
        if let Some((Current::Video { clip, at, part: Part::Snack, .. }, _)) = self.current.take() {
            let held = match &self.picture {
                Picture::Video { frame, .. } => *frame,
                _ => 0,
            };
            if let Some(c) = &clip {
                self.leftover = Some(Frame { clip: Arc::clone(c), frame: held, at });
            }
            let rest = Part::SnackRest { from: held + 1 };
            self.steps.extend([
                Step::Redraw,
                Step::Video { clip, at, sound: None, part: rest },
                Step::Voice { clip: SNACK_LINE, duration_ms: snack_line_ms() },
                Step::Pause,
            ]);
            self.no_final_redraw = true;
        }
        self.current = None;
        self.start_next(0)
    }

    /// Starts the next step at `now`; the voice clip it starts.
    fn start_next(&mut self, now: u64) -> Option<u32> {
        let (current, sound) = loop {
            let Some(step) = self.steps.pop_front() else {
                self.done = true;
                self.current = None;
                return None;
            };
            match step {
                Step::Redraw => {
                    self.picture = Picture::None;
                    self.leftover = None;
                }
                Step::Voice { clip, duration_ms } => {
                    break (Current::Voice { end_ms: duration_ms }, Some(clip));
                }
                Step::Video { clip, at, sound, part } => {
                    if matches!(part, Part::Snack | Part::Exit) {
                        self.picture = Picture::None;
                    }
                    if part == Part::Snack {
                        self.leftover = None;
                    }
                    if part == Part::Exit {
                        self.dismissal = Dismissal::Over;
                    }
                    let frame_ms = clip.as_ref().map_or(0, |c| c.frame_ms);
                    let (first, last) = frames(clip.as_ref(), part);
                    let end_ms = u64::try_from(last - first).unwrap_or(0) * frame_ms;
                    break (Current::Video { clip, at, part, end_ms }, sound);
                }
                Step::Pause => break (Current::Pause, None),
                Step::Speak { clip, mouth, gesture } => {
                    let head = mouth_frames(&mouth, self.head);
                    let body = gesture_frames(&gesture, self.body, head.len());
                    break (Current::Speak { head, body }, Some(clip));
                }
            }
        };
        self.current = Some((current, now));
        sound
    }

    /// Advances to `now`. Returns what to play and whether it is over.
    pub fn update(&mut self, now: u64) -> Cue {
        let mut cue = Cue::default();
        if self.done {
            cue.done = true;
            return cue;
        }
        loop {
            let Some((current, started)) = &self.current else {
                cue.voice = self.start_next(now).or(cue.voice);
                if self.done {
                    cue.done = true;
                    return cue;
                }
                continue;
            };
            let (started, elapsed) = (*started, now.saturating_sub(*started));
            let in_pause = matches!(current, Current::Pause);
            if self.dismissal == Dismissal::Pending && !in_pause {
                cue.voice = self.dismiss();
                // The farewell starts now.
                if let Some((_, s)) = &mut self.current {
                    *s = now;
                }
                continue;
            }
            let finished = match current {
                Current::Video { clip, at, part, end_ms } => {
                    if let Some(c) = clip {
                        let (first, last) = frames(Some(c), *part);
                        let step = usize::try_from(elapsed / c.frame_ms.max(1)).unwrap_or(0);
                        let frame = (first + step).min(last);
                        self.picture = Picture::Video { clip: Arc::clone(c), frame, at: *at };
                        let snack = matches!(part, Part::Snack | Part::SnackRest { .. });
                        if snack && elapsed >= *end_ms {
                            self.leftover = Some(Frame { clip: Arc::clone(c), frame, at: *at });
                        }
                    }
                    elapsed >= *end_ms
                }
                Current::Pause => elapsed >= PAUSE_MS,
                Current::Voice { end_ms } => elapsed >= *end_ms,
                Current::Speak { head, body } => {
                    // Tick t is drawn at 125 (t + 1) ms.
                    let ticks = elapsed / TICK_MS;
                    if ticks > 0 {
                        let t = usize::try_from(ticks - 1).unwrap_or(0);
                        if let (Some(&h), Some(&b)) = (head.get(t), body.get(t)) {
                            self.head = h;
                            self.body = b;
                            self.picture = Picture::Rizzo;
                        }
                    }
                    ticks >= u64::try_from(head.len()).unwrap_or(0)
                }
            };
            if !finished {
                return cue;
            }
            // The next step starts where this one ended, so lateness isn't carried.
            let end = match current {
                Current::Video { end_ms, .. } | Current::Voice { end_ms } => started + end_ms,
                Current::Pause => started + PAUSE_MS,
                Current::Speak { head, .. } => {
                    started + TICK_MS * u64::try_from(head.len()).unwrap_or(0)
                }
            };
            self.current = None;
            if self.dismissal == Dismissal::Pending {
                cue.voice = self.dismiss();
                if let Some((_, s)) = &mut self.current {
                    *s = end;
                }
                continue;
            }
            cue.voice = self.start_next(end).or(cue.voice);
            if self.done {
                cue.done = true;
                return cue;
            }
        }
    }
}

#[cfg(test)]
mod tests;

//! Playing an appearance (`rizzo.md` §6–§8): a list of steps (videos, 250 ms pauses and
//! speaking steps) walked on the shell clock, with dismissal by a press.

use std::collections::VecDeque;
use std::sync::Arc;

use park_formats::rizzo_script::Token;

use super::clip::Clip;
use super::script::{TICK_MS, gesture_frames, mouth_frames};

/// The pauses between the parts.
pub const PAUSE_MS: u64 = 250;

/// One part of an appearance.
#[derive(Debug, Clone)]
pub enum Step {
    /// A video played once (frames 0 to *n* − 2) at (x, y), with a voice clip at its start.
    /// `clear` removes Rizzo's picture first (the snack scene, the exit); from the `exit` on,
    /// presses no longer dismiss him.
    Video {
        clip: Option<Arc<Clip>>,
        at: (i32, i32),
        sound: Option<u32>,
        clear: bool,
        exit: bool,
    },
    Pause,
    /// A voice clip with its mouth and gesture scripts.
    Speak {
        clip: u32,
        mouth: Vec<Token>,
        gesture: Vec<Token>,
    },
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
    Video { clip: Option<Arc<Clip>>, at: (i32, i32), end_ms: u64 },
    Pause,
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
    farewell: Speak,
    /// Steps before the exit can be dismissed; set once the exit starts or he was dismissed.
    undismissable: bool,
    dismiss_pending: bool,
    done: bool,
}

/// A speaking step's clip and scripts.
type Speak = (u32, Vec<Token>, Vec<Token>);

impl Player {
    /// `farewell` is the dismissal's clip with its scripts.
    pub fn new(steps: Vec<Step>, farewell: (u32, Vec<Token>, Vec<Token>)) -> Self {
        Self {
            steps: steps.into(),
            current: None,
            picture: Picture::None,
            head: 0,
            body: 0,
            farewell,
            undismissable: false,
            dismiss_pending: false,
            done: false,
        }
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// A press anywhere: dismisses him once, before the exit (at the end of a pause if one is
    /// under way: the loop doesn't look at messages then).
    pub fn press(&mut self) {
        if !self.undismissable {
            self.dismiss_pending = true;
        }
    }

    fn dismiss(&mut self) -> Option<u32> {
        self.dismiss_pending = false;
        self.undismissable = true;
        self.steps.clear();
        let (clip, mouth, gesture) = self.farewell.clone();
        self.steps.push_back(Step::Speak { clip, mouth, gesture });
        self.current = None;
        self.start_next(0)
    }

    /// Starts the next step at `now`; the voice clip it starts.
    fn start_next(&mut self, now: u64) -> Option<u32> {
        let Some(step) = self.steps.pop_front() else {
            self.done = true;
            self.current = None;
            return None;
        };
        let (current, voice) = match step {
            Step::Video { clip, at, sound, clear, exit } => {
                if clear {
                    self.picture = Picture::None;
                }
                let n = clip.as_ref().map_or(0, |c| c.len());
                let frame_ms = clip.as_ref().map_or(0, |c| c.frame_ms);
                let end_ms = u64::try_from(n.saturating_sub(2)).unwrap_or(0) * frame_ms;
                if exit {
                    self.undismissable = true;
                }
                (Current::Video { clip, at, end_ms }, sound)
            }
            Step::Pause => (Current::Pause, None),
            Step::Speak { clip, mouth, gesture } => {
                let head = mouth_frames(&mouth, self.head);
                let body = gesture_frames(&gesture, self.body, head.len());
                (Current::Speak { head, body }, Some(clip))
            }
        };
        self.current = Some((current, now));
        voice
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
            if self.dismiss_pending && !in_pause {
                cue.voice = self.dismiss();
                // The farewell starts now.
                if let Some((_, s)) = &mut self.current {
                    *s = now;
                }
                continue;
            }
            let finished = match current {
                Current::Video { clip, at, end_ms } => {
                    if let Some(c) = clip {
                        let frame_ms = c.frame_ms.max(1);
                        let last = c.len().saturating_sub(2);
                        let frame = usize::try_from(elapsed / frame_ms).unwrap_or(0).min(last);
                        self.picture = Picture::Video { clip: Arc::clone(c), frame, at: *at };
                    }
                    elapsed >= *end_ms
                }
                Current::Pause => elapsed >= PAUSE_MS,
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
                Current::Video { end_ms, .. } => started + end_ms,
                Current::Pause => started + PAUSE_MS,
                Current::Speak { head, .. } => {
                    started + TICK_MS * u64::try_from(head.len()).unwrap_or(0)
                }
            };
            self.current = None;
            if self.dismiss_pending {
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
mod tests {
    use park_formats::rizzo_script::Track;

    use super::*;
    use crate::rizzo::script::tokens;

    fn speak(clip: u32, mouth: &str, gesture: &str) -> Step {
        Step::Speak {
            clip,
            mouth: tokens(mouth, Track::Mouth),
            gesture: tokens(gesture, Track::Gesture),
        }
    }

    fn farewell() -> (u32, Vec<Token>, Vec<Token>) {
        (2200, tokens("R9,R7,W1,E", Track::Mouth), tokens("R1,E", Track::Gesture))
    }

    fn exit() -> Step {
        Step::Video { clip: None, at: (0, 0), sound: Some(1800), clear: true, exit: true }
    }

    #[test]
    fn steps_follow_each_other_on_the_script_ticks() {
        let steps = vec![
            speak(1101, "R3,W2,R4,E", "S1,E"),
            Step::Pause,
            speak(7005, "R1,E", "R1,E"),
            exit(),
        ];
        let mut p = Player::new(steps, farewell());
        assert_eq!(p.update(0).voice, Some(1101));
        // Tick 0 is drawn at 125 ms: head 3, body 6 (gesture 1).
        assert!(matches!(p.picture, Picture::None));
        p.update(124);
        assert!(matches!(p.picture, Picture::None));
        p.update(125);
        assert_eq!((p.head, p.body), (3, 6));
        p.update(250);
        assert_eq!((p.head, p.body), (3, 7));
        p.update(499);
        assert_eq!((p.head, p.body), (3, 7));
        // Four ticks (500 ms), then the 250 ms pause, then the next line.
        assert_eq!(p.update(500).voice, None);
        assert_eq!((p.head, p.body), (4, 7));
        assert_eq!(p.update(749).voice, None);
        assert_eq!(p.update(750).voice, Some(7005));
        // One tick: at 875 ms its picture, then the exit (no picture here) plays its sound,
        // and that is the end.
        let cue = p.update(875);
        assert_eq!((p.head, p.body), (1, 0));
        assert_eq!(cue, Cue { voice: Some(1800), done: true });
        assert!(p.done());
    }

    #[test]
    fn a_press_dismisses_him_once_with_the_farewell_but_not_during_the_exit() {
        let mut p = Player::new(vec![speak(1100, "R1,W20,E", "R1,E"), exit()], farewell());
        p.update(0);
        p.update(1_000);
        p.press();
        // The farewell (3 ticks), then nothing more: no exit.
        assert_eq!(p.update(1_010).voice, Some(2200));
        p.press();
        assert!(!p.update(1_300).done);
        assert_eq!((p.update(1_385).done, p.head), (true, 7));
        // Pressed during a pause: at the pause's end.
        let mut p = Player::new(vec![Step::Pause, speak(1100, "R1,E", "R1,E")], farewell());
        p.update(0);
        p.update(100);
        p.press();
        assert_eq!(p.update(200).voice, None);
        assert_eq!(p.update(250).voice, Some(2200));
        // During the exit a press does nothing.
        let mut p = Player::new(vec![exit()], farewell());
        p.update(0);
        p.press();
        assert!(p.update(1).done);
    }
}

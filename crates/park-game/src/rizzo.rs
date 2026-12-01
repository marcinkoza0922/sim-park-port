//! Rizzo on screen (`rizzo.md` §2, §6–§10, §12): the shell side of task 3G. The sim decides
//! (peeks, appearances with every draw made, microphone reports); this plays it: the peek
//! and appearance videos over the park view, the voice channel, the mouth and gesture
//! scripts at 8 ticks a second, dismissal, and the answers (`RizzoPeekEnded`, `RizzoDone`).
//! While a peek or an appearance is on screen the park view runs no frames (the clock
//! stalls); the park view reports the time afterwards (`Elapsed`).

pub mod clip;
pub mod layout;
pub mod play;
pub mod script;
pub mod voice;

use std::collections::BTreeMap;
use std::sync::Arc;

use park_formats::rizzo_script::{Token, Track};
use park_formats::spd::ResourceType;
use park_platform::Framebuffer;
use park_sim::{Appearance, AppearanceSide, Command, Event, SnackScene};

use self::clip::Clip;
use self::layout::{Layout, Video};
use self::play::{Frame, Part, Picture, Player, Step};
use self::voice::VoiceChannel;
use crate::common::Common;
use crate::sound::{VoiceClip, id};

/// The snack scene's line, after its video.
pub const SNACK_LINE: u32 = 2703;

/// A peek on screen.
#[derive(Debug, Clone)]
struct Peek {
    clip: Option<Arc<Clip>>,
    at: (i32, i32),
    /// Time it has played (it doesn't run while a RIZME appearance plays over it).
    elapsed: u64,
}

impl Peek {
    /// Frames 0 to *n* − 2 at the file's rate; the picture goes as frame *n* − 2 is drawn.
    fn end_ms(&self) -> u64 {
        self.clip
            .as_ref()
            .map_or(0, |c| u64::try_from(c.len().saturating_sub(2)).unwrap_or(0) * c.frame_ms)
    }

    fn frame(&self) -> usize {
        let Some(c) = &self.clip else { return 0 };
        usize::try_from(self.elapsed / c.frame_ms.max(1))
            .unwrap_or(0)
            .min(c.len().saturating_sub(2))
    }

    /// Whether a press at (x, y) hits the picture's rectangle, edges included.
    fn hit(&self, x: i32, y: i32) -> bool {
        let Some(clip) = &self.clip else { return false };
        let (left, top, width, height) = clip.rect(self.at.0, self.at.1);
        (left..=left + width).contains(&x) && (top..=top + height).contains(&y)
    }
}

/// What an appearance left on screen (a dismissed snack scene's last frame), cleared on
/// the park view's next 125 ms frame (or earlier on scroll/overlay; O3d).
#[derive(Debug)]
struct Residue {
    frame: Frame,
    clear_at: u64,
    seen: Option<(i32, i32)>,
}

/// Rizzo's shell state, kept by the park view.
#[derive(Debug, Default)]
pub struct RizzoShell {
    pub voice: VoiceChannel,
    videos: BTreeMap<Video, Option<Arc<Clip>>>,
    peek: Option<Peek>,
    /// A press hit the peek: it ends on the next update.
    clicked: bool,
    appearance: Option<(Player, AppearanceSide)>,
    residue: Option<Residue>,
    last_update: Option<u64>,
}

impl RizzoShell {
    /// A peek or an appearance is on screen: the park view's frames stop.
    pub fn busy(&self) -> bool {
        self.peek.is_some() || self.appearance.is_some()
    }

    /// An appearance is playing (presses dismiss him, keys are ignored).
    pub fn appearing(&self) -> bool {
        self.appearance.is_some()
    }

    /// The peek on screen: (x, y, width, height) and the frame shown (tests, traces).
    pub fn peek(&self) -> Option<((i32, i32, i32, i32), usize)> {
        let p = self.peek.as_ref()?;
        let rect = p.clip.as_ref().map_or((p.at.0, p.at.1, 0, 0), |c| c.rect(p.at.0, p.at.1));
        Some((rect, p.frame()))
    }

    /// Rizzo's current head and body frames, while he speaks (tests, traces).
    pub fn frames(&self) -> Option<(u8, u8)> {
        let (player, _) = self.appearance.as_ref()?;
        matches!(player.picture, Picture::Rizzo).then_some((player.head, player.body))
    }

    fn video(&mut self, v: Video, c: &Common) -> Option<Arc<Clip>> {
        self.videos
            .entry(v)
            .or_insert_with(|| {
                let path = c.video_path(v.file())?;
                Clip::load(&path, &c.palette).map(Arc::new)
            })
            .clone()
    }

    /// Reacts to the sim's events: peeks, appearances, microphone reports and remarks.
    pub fn events(&mut self, events: &[Event], c: &mut Common) {
        for e in events {
            match e {
                Event::RizzoPeek { video, call } => {
                    let v = Video::peek(*video);
                    let clip = self.video(v, c);
                    let at = Layout::of(c).place(v, clip.as_deref());
                    self.peek = Some(Peek { clip, at, elapsed: 0 });
                    self.clicked = false;
                    self.voice.say(VoiceClip::Rizzo(*call), c.now, &mut c.sounds);
                }
                Event::RizzoAppearance(a) => {
                    self.residue = None;
                    let player = self.player(a, c);
                    self.appearance = Some((player, a.side));
                }
                Event::MicReport(clips) => self.voice.report(clips, c.now, &mut c.sounds),
                Event::Remark(clip) => {
                    self.voice.say(VoiceClip::Remark(*clip), c.now, &mut c.sounds);
                }
                Event::MicKudzu => c.sounds.play(id::KUDZU),
                _ => {}
            }
        }
    }

    /// A press: taken by an appearance (dismissing him) or by a peek it hits.
    pub fn press(&mut self, x: i32, y: i32) -> bool {
        if let Some((player, _)) = &mut self.appearance {
            player.press();
            return true;
        }
        if self.peek.as_ref().is_some_and(|p| p.hit(x, y)) {
            self.clicked = true;
            return true;
        }
        false
    }

    /// Advances the voice channel, the peek and the appearance to `c.now`. Returns the
    /// answers for the sim when a peek or an appearance ends.
    pub fn update(&mut self, c: &mut Common) -> Vec<Command> {
        let now = c.now;
        let step = self.last_update.map_or(0, |t| now.saturating_sub(t));
        self.last_update = Some(now);
        self.voice.update(now, &mut c.sounds);
        let mut out = vec![];
        if let Some((player, _)) = &mut self.appearance {
            let cue = player.update(now);
            if let Some(clip) = cue.voice {
                self.voice.say(VoiceClip::Rizzo(clip), now, &mut c.sounds);
            }
            if cue.done {
                let clear_at = now + u64::from(park_sim::TICK_MS);
                self.residue =
                    player.residue().map(|frame| Residue { frame, clear_at, seen: None });
                self.appearance = None;
                out.push(Command::RizzoDone);
            }
            return out;
        }
        if self.residue.as_ref().is_some_and(|r| now >= r.clear_at) {
            self.residue = None;
        }
        if let Some(peek) = &mut self.peek {
            peek.elapsed += step;
            if self.clicked || peek.elapsed >= peek.end_ms() {
                out.push(Command::RizzoPeekEnded { clicked: std::mem::take(&mut self.clicked) });
                self.peek = None;
            }
        }
        out
    }

    /// The park view, every update: a leftover frame goes on the park view's next 125 ms
    /// frame, or sooner on a scroll or an overlay (map, PDA) opening (O3d).
    pub fn view(&mut self, origin: (i32, i32), overlay: bool) {
        if let Some(r) = &mut self.residue {
            match r.seen {
                None if !overlay => r.seen = Some(origin),
                Some(o) if o == origin && !overlay => {}
                _ => self.residue = None,
            }
        }
    }

    /// What an appearance left on screen, if anything (tests, traces).
    pub fn residue(&self) -> Option<&Frame> {
        self.residue.as_ref().map(|r| &r.frame)
    }

    /// Draws the peek or Rizzo over the screen.
    pub fn draw(&self, fb: &mut Framebuffer, c: &Common) {
        if let Some(r) = &self.residue {
            r.frame.clip.draw(fb, r.frame.frame, r.frame.at.0, r.frame.at.1);
        }
        if let Some((player, side)) = &self.appearance {
            // The snack scene's last frame outside his area (which speech repaints) and
            // outside the video on screen (the exit paints over it).
            if let Some(f) = &player.leftover {
                let inside = |(x, y, w, h): (i32, i32, i32, i32), px: i64, py: i64| {
                    (i64::from(x)..i64::from(x) + i64::from(w)).contains(&px)
                        && (i64::from(y)..i64::from(y) + i64::from(h)).contains(&py)
                };
                let video = match &player.picture {
                    Picture::Video { clip, at, .. } => Some(clip.rect(at.0, at.1)),
                    _ => None,
                };
                f.clip.draw_where(fb, f.frame, f.at.0, f.at.1, |px, py| {
                    !inside(player.area, px, py) && video.is_none_or(|v| !inside(v, px, py))
                });
            }
            match &player.picture {
                Picture::None => {}
                Picture::Video { clip, frame, at } => clip.draw(fb, *frame, at.0, at.1),
                Picture::Rizzo => {
                    let layout = Layout::of(c);
                    let (x, y) = layout.origin(*side);
                    let (hx, hy) = layout::HEAD_OFFSET;
                    if let Some(Some(body)) = self.videos.get(&Video::Body) {
                        body.draw(fb, usize::from(player.body), x, y);
                    }
                    if let Some(Some(head)) = self.videos.get(&Video::Head) {
                        head.draw(fb, usize::from(player.head), x + hx, y + hy);
                    }
                }
            }
            return;
        }
        if let Some(p) = &self.peek
            && let Some(clip) = &p.clip
        {
            clip.draw(fb, p.frame(), p.at.0, p.at.1);
        }
    }

    /// The steps of `a` (`rizzo.md` §6), with the scripts from the data.
    fn player(&mut self, a: &Appearance, c: &Common) -> Player {
        let layout = Layout::of(c);
        // Loaded now so drawing finds them.
        self.video(Video::Body, c);
        self.video(Video::Head, c);
        let mut video = |v: Video, sound: Option<u32>, part: Part| {
            let clip = self.video(v, c);
            let at = layout.place(v, clip.as_deref());
            Step::Video { clip, at, sound, part }
        };
        let bottom = a.side == AppearanceSide::Bottom;
        let mut steps = vec![];
        steps.push(video(if bottom { Video::Heave } else { Video::JumpIn }, None, Part::Entry));
        steps.push(Step::Pause);
        if let Some(snack) = a.snack.filter(|_| bottom) {
            let v = match snack {
                SnackScene::Pictee => Video::Pictee,
                SnackScene::CatchFly => Video::CatchFly,
            };
            steps.push(video(v, None, Part::Snack));
            steps.push(builtin(SNACK_LINE));
            steps.push(Step::Pause);
        }
        steps.push(builtin(a.greeting));
        steps.push(Step::Pause);
        for (i, &line) in a.lines.iter().enumerate() {
            if let Some(Some(filler)) = a.fillers.get(i) {
                steps.push(builtin(*filler));
            }
            steps.push(spoken(line, c));
        }
        steps.push(Step::Pause);
        let exit = if bottom { Video::JumpAway } else { Video::JumpOut };
        steps.push(video(exit, Some(a.exit_sound), Part::Exit));
        let (x, y) = layout.origin(a.side);
        let area = (x, y, layout::AREA.0, layout::AREA.1);
        Player::new(steps, builtin_parts(a.farewell), area)
    }
}

/// A clip with its built-in mouth script and the default gesture script.
fn builtin_parts(clip: u32) -> (u32, Vec<Token>, Vec<Token>) {
    let mouth = script::builtin_mouth(clip).unwrap_or(script::MISSING);
    let gesture = script::tokens(script::DEFAULT_GESTURE, Track::Gesture);
    (clip, script::tokens(mouth, Track::Mouth), gesture)
}

fn builtin(clip: u32) -> Step {
    let (clip, mouth, gesture) = builtin_parts(clip);
    Step::Speak { clip, mouth, gesture }
}

/// A line with its scripts from `RIZZO.SPD` (types 8 and 9).
fn spoken(clip: u32, c: &Common) -> Step {
    let read = |kind: ResourceType, track: Track| -> Vec<Token> {
        let text = c.data.resource(kind, clip).map(park_formats::text::decode);
        script::tokens(text.as_deref().unwrap_or(script::MISSING), track)
    };
    Step::Speak {
        clip,
        mouth: read(ResourceType::RIZZO_MOUTH, Track::Mouth),
        gesture: read(ResourceType::RIZZO_GESTURE, Track::Gesture),
    }
}

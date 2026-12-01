use park_formats::rizzo_script::Track;

use super::*;
use crate::rizzo::script::tokens;

const AREA: (i32, i32, i32, i32) = (222, 168, 196, 312);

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
    Step::Video { clip: None, at: (0, 0), sound: Some(1800), part: Part::Exit }
}

/// A video of `n` frames, 100 ms each.
fn clip(n: usize) -> Arc<Clip> {
    Arc::new(Clip { width: 2, height: 2, frame_ms: 100, frames: vec![vec![1; 4]; n] })
}

fn snack(n: usize) -> Step {
    Step::Video { clip: Some(clip(n)), at: (212, 276), sound: None, part: Part::Snack }
}

fn shown_frame(p: &Player) -> Option<usize> {
    match &p.picture {
        Picture::Video { frame, .. } => Some(*frame),
        _ => None,
    }
}

#[test]
fn steps_follow_each_other_on_the_script_ticks() {
    let steps =
        vec![speak(1101, "R3,W2,R4,E", "S1,E"), Step::Pause, speak(7005, "R1,E", "R1,E"), exit()];
    let mut p = Player::new(steps, farewell(), AREA);
    assert_eq!(p.update(0, false).voice, Some(1101));
    // Tick 0 is drawn at 125 ms: head 3, body 6 (gesture 1).
    assert!(matches!(p.picture, Picture::None));
    p.update(124, false);
    assert!(matches!(p.picture, Picture::None));
    p.update(125, false);
    assert_eq!((p.head, p.body), (3, 6));
    p.update(250, false);
    assert_eq!((p.head, p.body), (3, 7));
    p.update(499, false);
    assert_eq!((p.head, p.body), (3, 7));
    // Four ticks (500 ms), then the 250 ms pause, then the next line.
    assert_eq!(p.update(500, false).voice, None);
    assert_eq!((p.head, p.body), (4, 7));
    assert_eq!(p.update(749, false).voice, None);
    assert_eq!(p.update(750, false).voice, Some(7005));
    // One tick: at 875 ms its picture, then the exit (no picture here) plays its sound,
    // and that is the end.
    let cue = p.update(875, false);
    assert_eq!((p.head, p.body), (1, 0));
    assert_eq!(cue, Cue { voice: Some(1800), done: true });
    assert!(p.done());
}

#[test]
fn speaking_step_waits_for_longer_voice_clip_before_pause() {
    // 1 tick (125 ms) mouth script, but voice stays busy until 400 ms (R14 §8).
    let steps = vec![speak(1101, "R3,E", "R1,E"), Step::Pause, exit()];
    let mut p = Player::new(steps, farewell(), AREA);
    assert_eq!(p.update(0, false).voice, Some(1101));
    assert!(!p.update(125, true).done);
    assert_eq!(p.head, 3);
    // Still waiting while voice is busy.
    assert_eq!(p.update(350, true), Cue::default());
    // Voice finishes at 400 ms -> 250 ms pause runs until 650 ms.
    assert_eq!(p.update(400, false), Cue::default());
    assert!(!p.update(649, false).done);
    assert_eq!(p.update(650, false), Cue { voice: Some(1800), done: true });
}

#[test]
fn a_press_dismisses_him_once_with_the_farewell_but_not_during_the_exit() {
    let mut p = Player::new(vec![speak(1100, "R1,W20,E", "R1,E"), exit()], farewell(), AREA);
    p.update(0, false);
    p.update(1_000, false);
    p.press();
    // The farewell (3 ticks), then nothing more: no exit.
    assert_eq!(p.update(1_010, false).voice, Some(2200));
    p.press();
    assert!(!p.update(1_300, false).done);
    assert_eq!((p.update(1_385, false).done, p.head), (true, 7));
    // Pressed during a pause: at the pause's end.
    let mut p = Player::new(vec![Step::Pause, speak(1100, "R1,E", "R1,E")], farewell(), AREA);
    p.update(0, false);
    p.update(100, false);
    p.press();
    assert_eq!(p.update(200, false).voice, None);
    assert_eq!(p.update(250, false).voice, Some(2200));
    // During the exit a press does nothing.
    let mut p = Player::new(vec![exit()], farewell(), AREA);
    p.update(0, false);
    p.press();
    assert!(p.update(1, false).done);
}

#[test]
fn the_snack_scenes_last_frame_stays_until_the_exit_or_the_end() {
    // Six frames: 0–4 shown, 400 ms. Then 2703, a pause, a line, the exit.
    let steps = vec![
        snack(6),
        speak(2703, "R1,E", "R1,E"),
        Step::Pause,
        speak(1100, "R1,E", "R1,E"),
        Step::Video { clip: Some(clip(4)), at: (138, 100), sound: Some(1801), part: Part::Exit },
    ];
    let mut p = Player::new(steps, farewell(), AREA);
    p.update(0, false);
    assert_eq!(shown_frame(&p), Some(0));
    assert!(p.leftover.is_none());
    assert_eq!(p.update(400, false).voice, Some(2703));
    assert_eq!(p.leftover.as_ref().map(|l| l.frame), Some(4), "its last frame stays");
    p.update(525, false);
    assert!(matches!(p.picture, Picture::Rizzo));
    assert!(p.leftover.is_some(), "through the snack line");
    assert_eq!(p.update(775, false).voice, Some(1100));
    p.update(899, false);
    assert!(matches!(p.picture, Picture::Rizzo));
    assert!(p.leftover.is_some(), "and the greeting and lines");
    // The exit: Rizzo goes, the leftover is drawn only outside the exit's rectangle.
    assert_eq!(p.update(900, false).voice, Some(1801));
    assert_eq!(shown_frame(&p), Some(0));
    assert!(p.leftover.is_some());
    assert!(p.update(1_100, false).done);
}

#[test]
fn a_dismissal_during_the_snack_scene_waits_for_2703_audio_then_tears_down() {
    // Ten frames: 0–8 shown. Pressed while frame 3 is up.
    let steps = vec![snack(10), speak(2703, "R1,E", "R1,E"), Step::Pause, exit()];
    let mut p = Player::new(steps, farewell(), AREA);
    p.update(0, false);
    p.update(350, false);
    assert_eq!(shown_frame(&p), Some(3));
    p.press();
    // 1. The farewell in full while the scene is held (left on screen outside his area).
    assert_eq!(p.update(360, false).voice, Some(2200));
    assert_eq!(p.leftover.as_ref().map(|l| l.frame), Some(3));
    p.update(485, false);
    assert!(matches!(p.picture, Picture::Rizzo));
    // 2. Three ticks later the park view is redrawn and 3. the scene goes on from frame 4.
    assert_eq!(p.update(735, false).voice, None);
    assert_eq!(shown_frame(&p), Some(4));
    assert!(p.leftover.is_none(), "redrawn");
    p.press();
    p.update(1_134, false);
    assert_eq!(shown_frame(&p), Some(7), "a second press changes nothing");
    // 4. At frame 8 (400 ms later) 2703's sound starts with no picture of him, holding the
    // final snack frame while 2703's audio plays (R14 Q5).
    let cue = p.update(1_135, false);
    assert_eq!(cue.voice, Some(SNACK_LINE));
    assert_eq!(shown_frame(&p), Some(8));
    // Voice plays for 3,830 ms (until 4,965 ms).
    assert!(!p.update(2_000, true).done);
    assert!(!p.update(4_964, true).done);
    // 5. Audio ends at 4,965 ms -> 250 ms pause -> teardown (no exit, immediate redraw).
    assert!(!p.update(4_965, false).done);
    assert!(!p.update(5_214, false).done);
    assert_eq!(p.update(5_215, false), Cue { voice: None, done: true });
}

#[test]
fn dismissed_snack_with_sound_off_skips_audio_wait() {
    let steps = vec![snack(4), speak(2703, "R1,E", "R1,E"), Step::Pause, exit()];
    let mut p = Player::new(steps, farewell(), AREA);
    p.update(0, false);
    p.press();
    assert_eq!(p.update(10, false).voice, Some(2200));
    // Farewell ends at 385 ms; remaining snack frames 1..=2 run 100 ms until 485 ms.
    assert_eq!(p.update(385, false).voice, None);
    assert_eq!(p.update(485, false).voice, Some(SNACK_LINE));
    // Sound Off -> voice_busy is immediately false on the next tick (510 ms) -> 250 ms pause.
    assert!(!p.update(510, false).done);
    assert!(!p.update(759, false).done);
    assert_eq!(p.update(760, false), Cue { voice: None, done: true });
}

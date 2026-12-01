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
    assert!(p.residue().is_none(), "the final redraw");
}

#[test]
fn a_press_dismisses_him_once_with_the_farewell_but_not_during_the_exit() {
    let mut p = Player::new(vec![speak(1100, "R1,W20,E", "R1,E"), exit()], farewell(), AREA);
    p.update(0);
    p.update(1_000);
    p.press();
    // The farewell (3 ticks), then nothing more: no exit.
    assert_eq!(p.update(1_010).voice, Some(2200));
    p.press();
    assert!(!p.update(1_300).done);
    assert_eq!((p.update(1_385).done, p.head), (true, 7));
    // Pressed during a pause: at the pause's end.
    let mut p = Player::new(vec![Step::Pause, speak(1100, "R1,E", "R1,E")], farewell(), AREA);
    p.update(0);
    p.update(100);
    p.press();
    assert_eq!(p.update(200).voice, None);
    assert_eq!(p.update(250).voice, Some(2200));
    // During the exit a press does nothing.
    let mut p = Player::new(vec![exit()], farewell(), AREA);
    p.update(0);
    p.press();
    assert!(p.update(1).done);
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
    p.update(0);
    assert_eq!(shown_frame(&p), Some(0));
    assert!(p.leftover.is_none());
    assert_eq!(p.update(400).voice, Some(2703));
    assert_eq!(p.leftover.as_ref().map(|l| l.frame), Some(4), "its last frame stays");
    p.update(525);
    assert!(matches!(p.picture, Picture::Rizzo));
    assert!(p.leftover.is_some(), "through the snack line");
    assert_eq!(p.update(775).voice, Some(1100));
    p.update(899);
    assert!(matches!(p.picture, Picture::Rizzo));
    assert!(p.leftover.is_some(), "and the greeting and lines");
    // The exit: Rizzo goes, the leftover is drawn only outside the exit's rectangle.
    assert_eq!(p.update(900).voice, Some(1801));
    assert_eq!(shown_frame(&p), Some(0));
    assert!(p.leftover.is_some());
    assert!(p.update(1_100).done);
    assert!(p.residue().is_none(), "the final redraw takes it");
}

#[test]
fn a_dismissal_during_the_snack_scene_lets_it_finish() {
    // Ten frames: 0–8 shown. Pressed while frame 3 is up.
    let steps = vec![snack(10), speak(2703, "R1,E", "R1,E"), Step::Pause, exit()];
    let mut p = Player::new(steps, farewell(), AREA);
    p.update(0);
    p.update(350);
    assert_eq!(shown_frame(&p), Some(3));
    p.press();
    // 1. The farewell in full while the scene is held (left on screen outside his area).
    assert_eq!(p.update(360).voice, Some(2200));
    assert_eq!(p.leftover.as_ref().map(|l| l.frame), Some(3));
    p.update(485);
    assert!(matches!(p.picture, Picture::Rizzo));
    // 2. Three ticks later the park view is redrawn and 3. the scene goes on from frame 4.
    assert_eq!(p.update(735).voice, None);
    assert_eq!(shown_frame(&p), Some(4));
    assert!(p.leftover.is_none(), "redrawn");
    p.press();
    p.update(1_134);
    assert_eq!(shown_frame(&p), Some(7), "a second press changes nothing");
    // 4. At frame 8 (400 ms later) 2703's sound starts with no picture of him, holding the
    // final snack frame for 2703's script length (3,625 ms), then
    // 5. the 250 ms pause (3,875 ms total, matching O3d), and the end: no exit, and no redraw.
    let cue = p.update(1_135);
    assert_eq!(cue.voice, Some(SNACK_LINE));
    assert_eq!(shown_frame(&p), Some(8));
    let snack_end = 1_135 + snack_line_ms();
    assert!(!p.update(snack_end - 1).done);
    assert!(!p.update(snack_end + PAUSE_MS - 1).done);
    let cue = p.update(snack_end + PAUSE_MS);
    assert_eq!(cue, Cue { voice: None, done: true });
    assert_eq!(p.residue().map(|r| r.frame), Some(8), "the scene's last frame stays");
}

//! Mouth and gesture scripts (`rizzo.md` §8, `text-resources.md` types 8 and 9) turned into
//! one head and one body frame per 125 ms tick.

use park_formats::rizzo_script::{Script, Token, Track};

/// A script tick.
pub const TICK_MS: u64 = 125;
/// `RIZHEAD` and `RIZBOD` frame counts.
pub const HEAD_FRAMES: u8 = 15;
pub const BODY_FRAMES: u8 = 16;
/// The body's rest frame.
pub const REST: u8 = 0;
/// Gestures `S0`–`S5`: first frame and length (`rizzo.md` §8).
pub const GESTURES: [(u8, u8); 6] = [(0, 4), (6, 2), (4, 2), (10, 4), (14, 4), (14, 2)];

/// The gesture script of the clips with built-in scripts: rest throughout.
pub const DEFAULT_GESTURE: &str = "R1,W99,R1,W99,R1,W99,R1,W99,E";
/// What replaces a line's missing script entry.
pub const MISSING: &str = "R1,W99,E";

/// The built-in mouth scripts: greeting, farewell, fillers and the snack line.
pub fn builtin_mouth(clip: u32) -> Option<&'static str> {
    Some(match clip {
        1100 => "R10,R14,W2,R4,W1,R3,W1,R1,R3,R4,R0,R3,R1,R0,R3,R0,R4,E",
        1101 => "R1,R0,W2,R4,W2,R3,R4,R3,R4,R3,R0,R4,E",
        1102 => "R0,W2,R2,R4,W1,R1,R4,W1,R0,W1,R3,R4,R0,R3,R4,R0,R2,R1,R0,R4,E",
        1103 => "R10,R13,R14,W4,R3,R0,R3,W1,R4,R1,W1,R3,R4,R1,R2,W1,R3,W1,R0,R4,W1,E",
        2200 => "R9,R7,W1,R9,W2,E",
        2201 => "R5,R6,R5,R9,W2,R5,R9,W1,R8,W2,R5,W2,R9,W1,E",
        2202 => "R5,R8,W1,R9,W3,R5,R8,W3,R9,W1,E",
        2203 => "R6,R5,R9,W1,R5,R8,W1,R5,R6,R8,R9,W2,R5,W3,R8,R9,W1,E",
        2703 => "R14,W4,R3,R4,R3,R4,R3,R4,R3,R4,W1,R1,R0,R3,R0,R3,W1,R4,W1,R3,R0,R3,W1,R4,W2,E",
        6000 => "R0,R3,R4,R0,W1,R4,R1,R3,R4,R3,R4,R3,R1,R4,E",
        6001 => "R3,R0,R4,R1,R4,R0,R4,R3,R4,E",
        6002 => "R0,R1,R4,R0,W2,R4,E",
        6003 => "R4,R0,R3,R4,R1,R3,R4,R0,R3,W1,R4,E",
        6004 => "R0,W1,R4,R0,W1,R3,R4,R3,R0,W1,R4,E",
        6005 => "R1,W1,R0,R4,R3,W3,R0,W1,R4,W2,R0,W1,R1,R4,E",
        6006 => "R0,W1,R4,R3,R4,R3,W2,R4,E",
        6007 => "R1,R0,R4,W1,R1,R4,R3,R0,R4,E",
        6008 => "R0,R3,W4,R0,R1,R4,E",
        6009 => "R0,W1,R4,R3,R0,R1,R4,R1,R0,R4,R3,R4,R1,W1,R4,E",
        6010 => "R1,W1,R4,R0,R4,W1,R1,W1,R4,R1,R4,R3,W1,R4,E",
        6011 => "R6,W2,R9,W1,R0,R3,R4,R0,R4,R1,R4,R1,R4,R1,R0,R4,E",
        6012 => "R0,R4,W1,R0,R4,R1,R4,R1,R4,R3,R4,W1,R1,W1,R4,E",
        6013 => "R1,W3,R4,W1,R0,R4,W1,R3,R4,R0,R4,R1,R4,W1,R3,R4,R3,W1,R4,E",
        _ => return None,
    })
}

/// The tokens of a script entry: its first text line only; an unreadable one is [`MISSING`].
pub fn tokens(text: &str, track: Track) -> Vec<Token> {
    let first = text.lines().next().unwrap_or_default();
    Script::parse_str(first, track)
        .or_else(|_| Script::parse_str(MISSING, track))
        .map_or_else(|_| Vec::new(), |s| s.tokens)
}

/// The head frame of each tick of a mouth script, starting from frame `start` (shown until
/// the first `R`). As many entries as the script lasts: one per `R`, *n* per `W`*n*.
pub fn mouth_frames(tokens: &[Token], start: u8) -> Vec<u8> {
    let mut frame = start;
    let mut out = vec![];
    for &t in tokens {
        match t {
            Token::R(n) => {
                frame = u8::try_from(n % u16::from(HEAD_FRAMES)).unwrap_or(0);
                out.push(frame);
            }
            Token::W(n) | Token::S(n) => {
                out.extend(std::iter::repeat_n(frame, usize::from(n)));
            }
        }
    }
    out
}

/// The body frame of each of `ticks` ticks of a gesture script, starting from `start`; past
/// the script's end the body holds its frame.
pub fn gesture_frames(tokens: &[Token], start: u8, ticks: usize) -> Vec<u8> {
    let mut frame = start;
    let mut out = Vec::with_capacity(ticks);
    for &t in tokens {
        if out.len() >= ticks {
            break;
        }
        match t {
            Token::R(_) => {
                frame = REST;
                out.push(frame);
            }
            Token::W(n) => out.extend(std::iter::repeat_n(frame, usize::from(n))),
            Token::S(n) => {
                let Some(&(first, len)) = GESTURES.get(usize::from(n)) else {
                    frame = REST;
                    out.push(frame);
                    continue;
                };
                // One frame a tick (past the last frame it wraps), then the last held a tick.
                for k in 0..len {
                    frame = (first + k) % BODY_FRAMES;
                    out.push(frame);
                }
                out.push(frame);
            }
        }
    }
    out.truncate(ticks);
    out.resize(ticks, frame);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str, track: Track) -> Vec<Token> {
        tokens(s, track)
    }

    #[test]
    fn r_lasts_a_tick_and_w_n_ticks() {
        assert_eq!(mouth_frames(&t("R0,W2,E", Track::Mouth), 4), [0, 0, 0]);
        assert_eq!(mouth_frames(&t("W2,R3,R4,W3,E", Track::Mouth), 9), [9, 9, 3, 4, 4, 4, 4]);
        // The greeting 1101: 10 R and W2 + W2 = 14 ticks.
        let greeting = t(builtin_mouth(1101).unwrap(), Track::Mouth);
        assert_eq!(mouth_frames(&greeting, 0).len(), 14);
        for clip in [1100, 2200, 2703, 6000, 6013] {
            let frames = mouth_frames(&t(builtin_mouth(clip).unwrap(), Track::Mouth), 0);
            assert!(frames.iter().all(|&f| f < HEAD_FRAMES), "{clip}");
        }
    }

    #[test]
    fn gestures_run_their_frames_then_hold_one_more_tick() {
        let g = |s: &str, n| gesture_frames(&t(s, Track::Gesture), 0, n);
        assert_eq!(g("S0,R1,E", 6), [0, 1, 2, 3, 3, 0]);
        assert_eq!(g("S1,E", 5), [6, 7, 7, 7, 7], "the body holds after E");
        assert_eq!(g("S2,W2,S3,E", 10), [4, 5, 5, 5, 5, 10, 11, 12, 13, 13]);
        // Gesture 4 runs past the last frame and wraps.
        assert_eq!(g("S4,E", 5), [14, 15, 0, 1, 1]);
        assert_eq!(g("S5,R1,E", 4), [14, 15, 15, 0]);
        // The rest pose throughout, cut to the mouth's length.
        assert_eq!(g(DEFAULT_GESTURE, 3), [0, 0, 0]);
        // Before the first token the body shows the frame it was left at.
        assert_eq!(gesture_frames(&t("W2,R1,E", Track::Gesture), 7, 3), [7, 7, 0]);
    }

    #[test]
    fn only_the_first_line_is_read_and_a_bad_entry_is_the_default() {
        assert_eq!(t("R2,E\r\nR9,E", Track::Mouth), [Token::R(2)]);
        assert_eq!(t("nonsense", Track::Mouth), [Token::R(1), Token::W(99)]);
        assert_eq!(builtin_mouth(1104), None);
    }
}

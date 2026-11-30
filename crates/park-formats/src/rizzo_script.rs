//! Rizzo scripts (resource types 8 and 9): comma-separated tokens ending with `E`.
//! Spec: `docs/formats/text-resources.md#rizzo-scripts-types-8-and-9`.

use std::fmt;

use crate::{Error, Result, text};

const WHAT: &str = "Rizzo script";

/// Which of the two parallel scripts a resource is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    /// Type 8 (inferred to drive the head and mouth): `R` and `W` tokens.
    Mouth,
    /// Type 9 (inferred to drive the body): `R`, `W` and `S` tokens.
    Gesture,
}

/// One token: a letter and a number. The meaning of each letter is an open question in the spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    R(u16),
    W(u16),
    /// Gesture scripts only.
    S(u16),
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::R(n) => write!(f, "R{n}"),
            Self::W(n) => write!(f, "W{n}"),
            Self::S(n) => write!(f, "S{n}"),
        }
    }
}

/// A parsed script: the tokens before the closing `E`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub track: Track,
    pub tokens: Vec<Token>,
}

impl Script {
    pub fn parse(bytes: &[u8], track: Track) -> Result<Self> {
        Self::parse_str(&text::decode(bytes), track)
    }

    /// Parses already-decoded text. Whitespace, line breaks included, may surround tokens.
    pub fn parse_str(source: &str, track: Track) -> Result<Self> {
        let mut tokens = Vec::new();
        let mut ended = false;
        for (i, item) in source.split(',').map(str::trim).enumerate() {
            let at = |reason: String| Error::invalid(WHAT, format!("token {}: {reason}", i + 1));
            if ended {
                return Err(at(format!("{item:?} after the end token E")));
            }
            let mut chars = item.chars();
            let letter = chars.next().ok_or_else(|| at("empty token".to_owned()))?;
            let digits = chars.as_str();
            if letter == 'E' && digits.is_empty() {
                ended = true;
                continue;
            }
            let number = (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .then(|| digits.parse::<u16>().ok())
                .flatten()
                .ok_or_else(|| at(format!("malformed token {item:?}")))?;
            tokens.push(match (letter, track) {
                ('R', _) => Token::R(number),
                ('W', _) => Token::W(number),
                ('S', Track::Gesture) => Token::S(number),
                _ => return Err(at(format!("unknown token {item:?} in a {track:?} script"))),
            });
        }
        if !ended {
            return Err(Error::invalid(WHAT, "no end token E"));
        }
        Ok(Self { track, tokens })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scripts() {
        let mouth = Script::parse(b"R0,W3,R12,R1,E\r\n\r\n", Track::Mouth).unwrap();
        assert_eq!(mouth.tokens, [Token::R(0), Token::W(3), Token::R(12), Token::R(1)]);
        let gesture = Script::parse_str(" S2, R1 ,W40,\nS0,E", Track::Gesture).unwrap();
        assert_eq!(gesture.tokens, [Token::S(2), Token::R(1), Token::W(40), Token::S(0)]);
        assert_eq!(
            gesture.tokens.iter().map(ToString::to_string).collect::<Vec<_>>().join(","),
            "S2,R1,W40,S0"
        );
        assert_eq!(Script::parse_str("E", Track::Mouth).unwrap().tokens, []);
    }

    #[test]
    fn rejects_malformed_scripts() {
        for (source, track, needle) in [
            ("", Track::Mouth, "empty token"),
            ("R1,W2", Track::Mouth, "no end token"),
            ("R1,,E", Track::Mouth, "empty token"),
            ("R1,E,R2", Track::Mouth, "after the end token"),
            ("S1,E", Track::Mouth, "unknown token"),
            ("X1,E", Track::Gesture, "unknown token"),
            ("R,E", Track::Mouth, "malformed"),
            ("R-1,E", Track::Mouth, "malformed"),
            ("W70000,E", Track::Gesture, "malformed"),
            ("E1", Track::Gesture, "unknown token"),
            ("R1 W2,E", Track::Mouth, "malformed"),
        ] {
            let err = Script::parse_str(source, track).unwrap_err().to_string();
            assert!(err.contains(needle), "{source:?}: {err}");
        }
    }
}

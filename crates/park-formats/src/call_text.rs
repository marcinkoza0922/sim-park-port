//! Type-2 text resources. Three formats share the type, told apart by group ID: the credits,
//! the species identifier's decision trees ([`identify`]) and the bird-call spellings.
//! Spec: `docs/formats/text-resources.md#type-2-call-text-credits-and-identifier-trees`.

pub mod identify;

use crate::{Error, Result, text};

/// Group holding the credits.
pub const CREDITS_GROUP: u32 = 0;
/// Group holding the species identifier trees.
pub const IDENTIFY_GROUP: u32 = 14000;
/// Group holding the call spellings.
pub const CALL_GROUP: u32 = 15130;

/// A type-2 entry, parsed according to its group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    Credits(Credits),
    Identify(identify::Tree),
    Call(CallText),
}

impl Resource {
    pub fn parse(group: u32, bytes: &[u8]) -> Result<Self> {
        Ok(match group {
            CREDITS_GROUP => Self::Credits(Credits::parse(bytes)?),
            IDENTIFY_GROUP => Self::Identify(identify::Tree::parse(bytes)?),
            CALL_GROUP => Self::Call(CallText::parse(bytes)?),
            other => {
                return Err(Error::invalid("type-2 text", format!("unknown group {other}")));
            }
        })
    }
}

/// How a call sounds, spelled out (one line).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallText {
    pub text: String,
}

impl CallText {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_str(&text::decode(bytes))
    }

    /// Parses already-decoded text: one non-blank line, optionally followed by blank ones.
    pub fn parse_str(source: &str) -> Result<Self> {
        const WHAT: &str = "call text";
        let mut lines = source.lines().map(str::trim).filter(|l| !l.is_empty());
        let text = lines.next().ok_or_else(|| Error::invalid(WHAT, "empty"))?.to_owned();
        if let Some(extra) = lines.next() {
            return Err(Error::invalid(WHAT, format!("more than one line: {extra:?}")));
        }
        Ok(Self { text })
    }
}

/// The credits: lines in display order. Blank lines are kept (they space the roll out).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credits {
    pub lines: Vec<String>,
}

impl Credits {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_str(&text::decode(bytes))
    }

    /// Parses already-decoded text. Trailing whitespace and trailing blank lines are dropped.
    pub fn parse_str(source: &str) -> Result<Self> {
        let mut lines: Vec<String> = source.lines().map(|l| l.trim_end().to_owned()).collect();
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        if lines.is_empty() {
            return Err(Error::invalid("credits", "empty"));
        }
        Ok(Self { lines })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_call_text() {
        let call = CallText::parse(b"tweet   tweet\r\n\r\n").unwrap();
        assert_eq!(call.text, "tweet   tweet");
        CallText::parse_str("\n \n").unwrap_err();
        CallText::parse_str("a\nb\n").unwrap_err();
    }

    #[test]
    fn parses_credits() {
        let credits =
            Credits::parse(b"\r\n\r\nA Game\r\n\r\nMade by:\r\nSomeone \r\n\r\n\r\n").unwrap();
        assert_eq!(credits.lines, ["", "", "A Game", "", "Made by:", "Someone"]);
        Credits::parse_str("\n\n").unwrap_err();
    }

    #[test]
    fn dispatches_on_group() {
        assert!(matches!(Resource::parse(CALL_GROUP, b"hoot\r\n"), Ok(Resource::Call(_))));
        assert!(matches!(Resource::parse(CREDITS_GROUP, b"hoot\r\n"), Ok(Resource::Credits(_))));
        Resource::parse(IDENTIFY_GROUP, b"hoot\r\n").unwrap_err();
        Resource::parse(7, b"hoot\r\n").unwrap_err();
    }
}

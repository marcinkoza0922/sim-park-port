//! Email messages (resource type 7): a marker line, sender, subject and a one-line body.
//! Spec: `docs/formats/text-resources.md#email-type-7`.

use crate::{Error, Result, text};

const WHAT: &str = "email";

/// The marker on the first line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `*`: a plain message.
    Message,
    /// `?`: every observed body of this kind asks the player a question.
    Question,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub kind: Kind,
    pub sender: String,
    pub subject: String,
    /// The body as stored: one line in which `|` breaks the line (see [`Email::body_lines`]).
    pub body: String,
    /// Non-blank lines after the body (observed once: an authoring note).
    pub extra: Vec<String>,
}

impl Email {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_str(&text::decode(bytes))
    }

    /// Parses already-decoded text (`\n` or `\r\n` line endings).
    pub fn parse_str(source: &str) -> Result<Self> {
        let mut lines = source.lines().map(str::trim_end);
        let mut field = |name: &str| {
            lines
                .next()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_owned)
                .ok_or_else(|| Error::invalid(WHAT, format!("missing {name} line")))
        };
        let kind = match field("marker")?.as_str() {
            "*" => Kind::Message,
            "?" => Kind::Question,
            other => {
                return Err(Error::invalid(WHAT, format!("unknown marker line {other:?}")));
            }
        };
        let sender = field("sender")?;
        let subject = field("subject")?;
        let body = field("body")?;
        let extra = lines.filter(|l| !l.trim().is_empty()).map(str::to_owned).collect();
        Ok(Self { kind, sender, subject, body, extra })
    }

    /// The body's lines: `|` starts a new line, so `||` leaves a blank one.
    pub fn body_lines(&self) -> impl Iterator<Item = &str> {
        self.body.split('|')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_an_email() {
        let email = Email::parse(
            b"?\r\nThe Gardener\t\r\nHedge trimming\r\nMay I trim the hedges?||P.S. Thanks.\r\n\r\n",
        )
        .unwrap();
        assert_eq!(email.kind, Kind::Question);
        assert_eq!(email.sender, "The Gardener");
        assert_eq!(email.subject, "Hedge trimming");
        assert_eq!(
            email.body_lines().collect::<Vec<_>>(),
            ["May I trim the hedges?", "", "P.S. Thanks."]
        );
        assert_eq!(email.extra, Vec::<String>::new());
    }

    #[test]
    fn keeps_extra_lines() {
        let email = Email::parse_str("*\nA\nB\nC\n\n(note)\n").unwrap();
        assert_eq!(email.kind, Kind::Message);
        assert_eq!(email.extra, ["(note)"]);
    }

    #[test]
    fn rejects_malformed_emails() {
        for (source, needle) in [
            ("", "missing marker"),
            ("!\nA\nB\nC", "unknown marker"),
            ("*\nA\nB", "missing body"),
            ("*\n\nB\nC", "missing sender"),
        ] {
            let err = Email::parse_str(source).unwrap_err().to_string();
            assert!(err.contains(needle), "{source:?}: {err}");
        }
    }
}

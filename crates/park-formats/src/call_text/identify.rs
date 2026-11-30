//! Species identifier decision trees (type 2, group 14000): an `IdentaTree` header, then nodes
//! headed `@<path>`, each either asking a two-answer question or naming a species.
//! Spec: `docs/formats/text-resources.md#identifier-trees`.

use std::collections::BTreeSet;
use std::fmt;

use crate::{Error, Result, text};

const WHAT: &str = "identifier tree";

/// The first non-blank line.
pub const HEADER: &str = "IdentaTree";

/// A whole tree, nodes in file order (not necessarily breadth-first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    pub nodes: Vec<Node>,
}

/// One node. Its children are at `path` + `0` and `path` + `1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// The answers that lead here, one `0`/`1` digit per level; empty for the root.
    pub path: String,
    /// What is known so far, with marked phrases.
    pub statement: Vec<Span>,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A question with two answers; answer *i* leads to child `path` + *i*.
    Question { question: String, answers: [Answer; 2] },
    /// A leaf naming the species.
    Species {
        name: String,
        /// The species' object type number; its encyclopedia page has flat ID 13000 + this.
        object_type: u32,
    },
}

/// One answer button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// Observed: the flat ID of a sprite in `COMPUTER.SPD` (group ID + slot index).
    pub picture: u32,
    pub label: String,
}

/// A piece of a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    Text(String),
    /// `<text/X/level>` or `<text/x/level>` in the file.
    Mark {
        text: String,
        /// `X` rather than `x`; the difference is an open question.
        upper: bool,
        /// Observed to match the depth of the question whose answer the phrase restates.
        level: u32,
    },
}

impl Span {
    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) | Self::Mark { text, .. } => text,
        }
    }
}

/// Displays a statement without its markup.
#[derive(Debug, Clone, Copy)]
pub struct Plain<'a>(pub &'a [Span]);

impl fmt::Display for Plain<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|span| f.write_str(span.text()))
    }
}

impl Tree {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_str(&text::decode(bytes))
    }

    /// Parses already-decoded text (`\n` or `\r\n` line endings).
    pub fn parse_str(source: &str) -> Result<Self> {
        let mut lines = source.lines().enumerate().map(|(i, l)| (i + 1, l.trim()));
        match lines.find(|(_, l)| !l.is_empty()) {
            Some((_, HEADER)) => {}
            Some((n, other)) => return Err(at(n, format!("expected {HEADER:?}, found {other:?}"))),
            None => return Err(Error::invalid(WHAT, "empty")),
        }
        let mut nodes = Vec::new();
        let mut current: Option<(usize, String, Vec<Item>)> = None;
        for (n, line) in lines.filter(|(_, l)| !l.is_empty()) {
            if let Some(path) = line.strip_prefix('@') {
                if !path.bytes().all(|b| b == b'0' || b == b'1') {
                    return Err(at(n, format!("malformed node path {line:?}")));
                }
                if let Some(node) = current.take() {
                    nodes.push(finish(node)?);
                }
                current = Some((n, path.to_owned(), Vec::new()));
            } else if let Some((_, _, items)) = current.as_mut() {
                items.push(Item::parse(line).map_err(|reason| at(n, reason))?);
            } else {
                return Err(at(n, format!("text before the first node: {line:?}")));
            }
        }
        if let Some(node) = current.take() {
            nodes.push(finish(node)?);
        }
        let tree = Self { nodes };
        tree.check_shape()?;
        Ok(tree)
    }

    pub fn node(&self, path: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.path == path)
    }

    pub fn root(&self) -> Option<&Node> {
        self.node("")
    }

    /// Paths are unique, the root exists, questions have both children and species have none.
    fn check_shape(&self) -> Result<()> {
        let mut paths = BTreeSet::new();
        for node in &self.nodes {
            if !paths.insert(node.path.as_str()) {
                return Err(Error::invalid(WHAT, format!("node @{} given twice", node.path)));
            }
        }
        if !paths.contains("") {
            return Err(Error::invalid(WHAT, "no root node @"));
        }
        for node in &self.nodes {
            for digit in ['0', '1'] {
                let child = format!("{}{digit}", node.path);
                let exists = paths.contains(child.as_str());
                match node.outcome {
                    Outcome::Question { .. } if !exists => {
                        return Err(Error::invalid(
                            WHAT,
                            format!("question @{} has no @{child}", node.path),
                        ));
                    }
                    Outcome::Species { .. } if exists => {
                        return Err(Error::invalid(
                            WHAT,
                            format!("species @{} has a child @{child}", node.path),
                        ));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

/// A classified body line.
#[derive(Debug, Clone)]
enum Item {
    Text(String),
    Answer(Answer),
    Species { name: String, object_type: u32 },
}

impl Item {
    fn parse(line: &str) -> Result<Self, String> {
        if let Some(rest) = line.strip_prefix('!') {
            let (name, object_type) =
                rest.rsplit_once('/').ok_or_else(|| format!("species line without /: {line:?}"))?;
            return Ok(Self::Species {
                name: name.trim().to_owned(),
                object_type: number(object_type.trim())?,
            });
        }
        if let Some((picture, label)) = line.split_once('/')
            && !picture.is_empty()
            && picture.bytes().all(|b| b.is_ascii_digit())
        {
            return Ok(Self::Answer(Answer {
                picture: number(picture)?,
                label: label.trim().to_owned(),
            }));
        }
        Ok(Self::Text(line.to_owned()))
    }
}

/// Builds a node from its lines: a statement, then a species line or a question and two answers.
fn finish((line, path, items): (usize, String, Vec<Item>)) -> Result<Node> {
    let mut items = items.into_iter();
    let shape_error = || {
        at(
            line,
            format!(
                "node @{path}: expected a statement, then a species line or a question and two answers"
            ),
        )
    };
    let Some(Item::Text(statement)) = items.next() else { return Err(shape_error()) };
    let statement =
        spans(&statement).map_err(|reason| at(line, format!("node @{path}: {reason}")))?;
    let outcome = match (items.next(), items.next(), items.next(), items.next()) {
        (Some(Item::Species { name, object_type }), None, None, None) => {
            Outcome::Species { name, object_type }
        }
        (Some(Item::Text(question)), Some(Item::Answer(a)), Some(Item::Answer(b)), None) => {
            Outcome::Question { question, answers: [a, b] }
        }
        _ => return Err(shape_error()),
    };
    Ok(Node { path, statement, outcome })
}

/// Splits a statement into text and `<text/X/level>` marks.
fn spans(line: &str) -> Result<Vec<Span>, String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('<') {
        if before.contains('>') {
            return Err(format!("unmatched > in {line:?}"));
        }
        if !before.is_empty() {
            out.push(Span::Text(before.to_owned()));
        }
        let (mark, after) =
            after.split_once('>').ok_or_else(|| format!("unclosed < in {line:?}"))?;
        out.push(mark_span(mark)?);
        rest = after;
    }
    if rest.contains('>') {
        return Err(format!("unmatched > in {line:?}"));
    }
    if !rest.is_empty() {
        out.push(Span::Text(rest.to_owned()));
    }
    Ok(out)
}

/// `text/X/level`, optionally with a trailing `/` (observed a few times).
fn mark_span(mark: &str) -> Result<Span, String> {
    let malformed = || format!("malformed mark <{mark}>");
    let body = mark.strip_suffix('/').unwrap_or(mark);
    let (rest, level) = body.rsplit_once('/').ok_or_else(malformed)?;
    let (text, case) = rest.rsplit_once('/').ok_or_else(malformed)?;
    let upper = match case {
        "X" => true,
        "x" => false,
        _ => return Err(malformed()),
    };
    if text.is_empty() || text.contains('<') {
        return Err(malformed());
    }
    Ok(Span::Mark {
        text: text.to_owned(),
        upper,
        level: number(level).map_err(|e| format!("{}: {e}", malformed()))?,
    })
}

fn number(s: &str) -> Result<u32, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("expected a number, found {s:?}"));
    }
    s.parse().map_err(|e| format!("{s:?}: {e}"))
}

fn at(line: usize, reason: impl fmt::Display) -> Error {
    Error::invalid(WHAT, format!("line {line}: {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE: &str = "\r\nIdentaTree\r\n\r\n@\r\n\tIt is a gadget.\r\n\tDoes it beep?\r\n\
        \t\t901/Beeps \r\n\t\t902/Silent\r\n\t\t\r\n\r\n@1\r\n\tIt is a <silent/x/1/> gadget.\r\n\
        \t!Hush Box/ 07\r\n\r\n@0\r\n \tIt is a <beeping/X/1> gadget.\r\n        !Beeper/120\r\n";

    #[test]
    fn parses_a_tree() {
        let tree = Tree::parse(TREE.as_bytes()).unwrap();
        assert_eq!(tree.nodes.len(), 3);
        let root = tree.root().unwrap();
        assert_eq!(root.statement, [Span::Text("It is a gadget.".into())]);
        let Outcome::Question { question, answers } = &root.outcome else { panic!() };
        assert_eq!(question, "Does it beep?");
        assert_eq!(answers[0], Answer { picture: 901, label: "Beeps".into() });
        assert_eq!(answers[1].picture, 902);
        let silent = tree.node("1").unwrap();
        assert_eq!(silent.outcome, Outcome::Species { name: "Hush Box".into(), object_type: 7 });
        assert_eq!(
            silent.statement[1],
            Span::Mark { text: "silent".into(), upper: false, level: 1 }
        );
        let beeping = tree.node("0").unwrap();
        assert_eq!(Plain(&beeping.statement).to_string(), "It is a beeping gadget.");
        assert!(matches!(beeping.statement[1], Span::Mark { upper: true, .. }));
    }

    #[test]
    fn rejects_malformed_trees() {
        let q = "\tQ?\n\t\t1/A\n\t\t2/B\n";
        for (source, needle) in [
            ("", "empty"),
            ("Tree\n@\n", "expected \"IdentaTree\""),
            ("IdentaTree\nstray\n", "before the first node"),
            ("IdentaTree\n@2\nS\n!X/1\n", "malformed node path"),
            ("IdentaTree\n@0\nS\n!X/1\n", "no root"),
            ("IdentaTree\n@\nS\n!X/1\n@\nS\n!Y/2\n", "given twice"),
            (&format!("IdentaTree\n@\nS\n{q}@0\nS\n!X/1\n"), "has no @1"),
            ("IdentaTree\n@\nS\n!X/1\n@0\nS\n!Y/1\n", "has a child @0"),
            ("IdentaTree\n@\nS\n", "expected a statement"),
            ("IdentaTree\n@\nS\n\tQ?\n\t\t1/A\n", "expected a statement"),
            ("IdentaTree\n@\n!X/1\n", "expected a statement"),
            ("IdentaTree\n@\nS\n!X\n", "species line without /"),
            ("IdentaTree\n@\nS\n!X/one\n", "expected a number"),
            ("IdentaTree\n@\nS <a/X/1\n!X/1\n", "unclosed <"),
            ("IdentaTree\n@\nS a> b\n!X/1\n", "unmatched >"),
            ("IdentaTree\n@\nS <a/y/1>\n!X/1\n", "malformed mark"),
            ("IdentaTree\n@\nS <a/X/>\n!X/1\n", "malformed mark"),
            ("IdentaTree\n@\nS <a>\n!X/1\n", "malformed mark"),
            ("IdentaTree\n@\nS\n\tQ?\n\t\t99999999999/A\n\t\t2/B\n", "too large"),
        ] {
            let err = Tree::parse_str(source).unwrap_err().to_string();
            assert!(err.contains(needle), "{source:?}: {err}");
        }
    }
}

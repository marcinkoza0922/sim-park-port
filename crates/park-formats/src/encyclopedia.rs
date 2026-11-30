//! Encyclopedia pages (resource type 6): five sections, each ended by a line holding only `*`.
//! Spec: `docs/formats/text-resources.md#encyclopedia-pages-type-6`.

use crate::{Error, Result, text};

const WHAT: &str = "encyclopedia page";

/// The number of `*`-terminated sections in a page.
pub const SECTIONS: usize = 5;

/// One page. Section names describe what the data shows; see the spec's open questions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Section 1: the common name ("Quaking Aspen").
    pub name: String,
    /// Section 2: the scientific name.
    pub scientific_name: String,
    /// Section 3: the main description paragraph.
    pub description: String,
    /// Section 4: a second, shorter paragraph (habitat for plants, a fact for animals).
    pub notes: String,
    /// Section 5, first line: the list's heading (observed "I Attract", "Favorite Foods").
    pub list_heading: String,
    /// Section 5, remaining lines: the list items.
    pub list: Vec<String>,
}

impl Page {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_str(&text::decode(bytes))
    }

    /// Parses already-decoded text (`\n` or `\r\n` line endings).
    pub fn parse_str(source: &str) -> Result<Self> {
        let mut sections: Vec<Vec<&str>> = Vec::with_capacity(SECTIONS);
        let mut current = Vec::new();
        for (i, line) in source.lines().map(str::trim_end).enumerate() {
            if line.trim_start() == "*" {
                if sections.len() == SECTIONS {
                    return Err(at(i + 1, format!("more than {SECTIONS} sections")));
                }
                sections.push(std::mem::take(&mut current));
            } else if sections.len() == SECTIONS && !line.trim().is_empty() {
                return Err(at(i + 1, format!("text after the last section: {line:?}")));
            } else {
                current.push(line);
            }
        }
        let [name, scientific_name, description, notes, list] =
            <[Vec<&str>; SECTIONS]>::try_from(sections).map_err(|s| {
                Error::invalid(WHAT, format!("{} sections, expected {SECTIONS}", s.len()))
            })?;
        let mut list = list.into_iter().filter(|l| !l.trim().is_empty()).map(str::to_owned);
        let list_heading = list.next().ok_or_else(|| Error::invalid(WHAT, "empty list section"))?;
        Ok(Self {
            name: paragraph(&name, "name")?,
            scientific_name: paragraph(&scientific_name, "scientific name")?,
            description: paragraph(&description, "description")?,
            notes: paragraph(&notes, "notes")?,
            list_heading,
            list: list.collect(),
        })
    }
}

/// A section's lines joined by `\n`, without leading or trailing blank lines.
fn paragraph(lines: &[&str], section: &str) -> Result<String> {
    let text = lines.join("\n");
    let text = text.trim_matches('\n');
    if text.trim().is_empty() {
        return Err(Error::invalid(WHAT, format!("empty {section} section")));
    }
    Ok(text.to_owned())
}

fn at(line: usize, reason: impl std::fmt::Display) -> Error {
    Error::invalid(WHAT, format!("line {line}: {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &[u8] =
        b"Bluefin Widget\r\n*\r\nWidgetus caeruleus\r\n*\r\nA made-up plant. \r\n*\r\n\
        It grows anywhere.\r\n*\r\nI Attract\r\nGnomes\r\nTrolls\r\n*\r\n\r\n";

    #[test]
    fn parses_a_page() {
        let page = Page::parse(PAGE).unwrap();
        assert_eq!(page.name, "Bluefin Widget");
        assert_eq!(page.scientific_name, "Widgetus caeruleus");
        assert_eq!(page.description, "A made-up plant.");
        assert_eq!(page.notes, "It grows anywhere.");
        assert_eq!(page.list_heading, "I Attract");
        assert_eq!(page.list, ["Gnomes", "Trolls"]);
    }

    #[test]
    fn joins_multi_line_sections_and_allows_an_empty_list() {
        let page =
            Page::parse_str("A\n*\nB\n*\n\nline one\nline two\n\n*\nD\n*\nHeading\n*").unwrap();
        assert_eq!(page.description, "line one\nline two");
        assert_eq!(page.list, Vec::<String>::new());
    }

    #[test]
    fn rejects_malformed_pages() {
        for (source, needle) in [
            ("", "0 sections"),
            ("A\n*\nB\n*\nC\n*\nD\n*\nE\n", "4 sections"),
            ("A\n*\nB\n*\nC\n*\nD\n*\nE\n*\n*\n", "more than 5"),
            ("A\n*\nB\n*\nC\n*\nD\n*\nE\n*\nstray\n", "after the last section"),
            ("A\n*\n \n*\nC\n*\nD\n*\nE\n*\n", "empty scientific name"),
            ("A\n*\nB\n*\nC\n*\nD\n*\n\n*\n", "empty list"),
        ] {
            let err = Page::parse_str(source).unwrap_err().to_string();
            assert!(err.contains(needle), "{source:?}: {err}");
        }
    }
}

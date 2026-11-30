//! Windows INI files (`SIMPARK.INI`): sections, keys and values with case-insensitive lookup,
//! and a writer that keeps every line it doesn't change. Spec: `docs/formats/ini.md`.

mod path;

use std::path::Path;

pub use path::{PathError, Unresolvable, WinPath, classify, resolve};

use crate::game_dir::ArchiveName;
use crate::{Error, Result, text};

/// The file name in the game directory.
pub const FILE_NAME: &str = "SIMPARK.INI";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    /// `[name]`.
    Section { name: String, raw: String },
    /// `key=value` inside a section; `value` is trimmed and unquoted.
    Entry { key: String, value: String, raw: String },
    /// Blank lines, `;` comments, lines without `=`, and entries before the first section.
    Other(String),
}

impl Line {
    fn raw(&self) -> &str {
        match self {
            Self::Section { raw, .. } | Self::Entry { raw, .. } | Self::Other(raw) => raw,
        }
    }
}

/// A parsed INI file. Keeps the original lines so that writing it back changes only what was
/// set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    lines: Vec<Line>,
}

impl Ini {
    /// Parses text. Never fails: lines that are neither sections nor entries are kept as-is
    /// and ignored by lookups.
    pub fn parse(text: &str) -> Self {
        let mut lines = Vec::new();
        let mut in_section = false;
        for raw in text.lines() {
            let raw = raw.strip_suffix('\r').unwrap_or(raw).to_owned();
            let line = raw.trim();
            lines.push(if let Some(rest) = line.strip_prefix('[') {
                in_section = true;
                let name = rest.split_once(']').map_or(rest, |(name, _)| name).trim().to_owned();
                Line::Section { name, raw }
            } else if line.starts_with(';') || !in_section {
                Line::Other(raw)
            } else if let Some((key, value)) = line.split_once('=') {
                let (key, value) = (key.trim().to_owned(), unquote(value.trim()).to_owned());
                Line::Entry { key, value, raw }
            } else {
                Line::Other(raw)
            });
        }
        Self { lines }
    }

    /// Parses Windows-1252 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::parse(&text::decode(bytes))
    }

    pub fn open(path: &Path) -> Result<Self> {
        let bytes =
            std::fs::read(path).map_err(|source| Error::Io { path: path.to_owned(), source })?;
        Ok(Self::from_bytes(&bytes))
    }

    /// Section names in file order, each once (first spelling).
    pub fn sections(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for line in &self.lines {
            if let Line::Section { name, .. } = line
                && !names.iter().any(|n| n.eq_ignore_ascii_case(name))
            {
                names.push(name);
            }
        }
        names
    }

    /// The entries of every section named `section` (ignoring case), in file order.
    pub fn entries<'a>(&'a self, section: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
        let mut current: Option<&str> = None;
        self.lines.iter().filter_map(move |line| match line {
            Line::Section { name, .. } => {
                current = Some(name);
                None
            }
            Line::Entry { key, value, .. }
                if current.is_some_and(|c| c.eq_ignore_ascii_case(section)) =>
            {
                Some((key.as_str(), value.as_str()))
            }
            _ => None,
        })
    }

    /// The first value for `key` in `section`, both ignoring ASCII case.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.entries(section).find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
    }

    /// Sets `key` in `section`: replaces the first matching entry, or adds one at the end of
    /// the first matching section, or adds the section at the end of the file.
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        // Index after the last entry (or the header) of the first matching section.
        let mut insert_at = None;
        for (i, line) in self.lines.iter_mut().enumerate() {
            match line {
                Line::Section { name, .. } => {
                    if insert_at.is_some() {
                        break; // past the first matching section
                    }
                    if name.eq_ignore_ascii_case(section) {
                        insert_at = Some(i + 1);
                    }
                }
                Line::Entry { key: k, value: v, raw } if insert_at.is_some() => {
                    if k.eq_ignore_ascii_case(key) {
                        value.clone_into(v);
                        *raw = format!("{k}={value}");
                        return;
                    }
                    insert_at = Some(i + 1);
                }
                _ => {}
            }
        }
        let entry = Line::Entry {
            key: key.to_owned(),
            value: value.to_owned(),
            raw: format!("{key}={value}"),
        };
        if let Some(at) = insert_at {
            self.lines.insert(at, entry);
        } else {
            if self.lines.last().is_some_and(|l| !l.raw().trim().is_empty()) {
                self.lines.push(Line::Other(String::new()));
            }
            self.lines
                .push(Line::Section { name: section.to_owned(), raw: format!("[{section}]") });
            self.lines.push(entry);
        }
    }

    /// The file as text with CRLF line endings, every unchanged line as it was read.
    pub fn to_text(&self) -> String {
        self.lines.iter().flat_map(|line| [line.raw(), "\r\n"]).collect()
    }

    /// The file as Windows-1252 bytes; fails on characters Windows-1252 can't hold.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        self.to_text().chars().map(encode_1252).collect()
    }

    /// `[spud]` entry naming an archive (`main`, `soundz`, `pda`, `rizzo`).
    pub fn archive(&self, name: ArchiveName) -> Option<&str> {
        let key = match name {
            ArchiveName::Main => "main",
            ArchiveName::Sounds => "soundz",
            ArchiveName::Pda => "pda",
            ArchiveName::Rizzo => "rizzo",
        };
        self.get("spud", key)
    }

    /// `[smacker] path`: the directory holding the videos.
    pub fn video_dir(&self) -> Option<&str> {
        self.get("smacker", "path")
    }
}

/// Strips one pair of surrounding double quotes, as Windows does.
fn unquote(value: &str) -> &str {
    value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value)
}

fn encode_1252(c: char) -> Result<u8> {
    let code = u32::from(c);
    if let Ok(byte) = u8::try_from(code)
        && !(0x80..0xA0).contains(&byte)
    {
        return Ok(byte);
    }
    let mut buf = [0; 4];
    let s: &str = c.encode_utf8(&mut buf);
    (0x80..0xA0u8)
        .find(|&b| text::decode(&[b]) == s)
        .ok_or_else(|| Error::invalid("INI", format!("{c:?} has no Windows-1252 encoding")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "[smacker]\r\npath=.\\data\r\n\r\n[spud]\r\nmain=.\\data\\simpark.spd\r\n\
                          soundz=.\\data\\soundz.spd\r\n\r\n[TUTORIAL]\r\npath=C:\\X\\RizzTut.exe\r\n";

    #[test]
    fn looks_up_sections_and_keys_ignoring_case() {
        let ini = Ini::parse(SAMPLE);
        assert_eq!(ini.sections(), ["smacker", "spud", "TUTORIAL"]);
        assert_eq!(ini.get("SMACKER", "PATH"), Some(".\\data"));
        assert_eq!(ini.get("tutorial", "path"), Some("C:\\X\\RizzTut.exe"));
        assert_eq!(ini.archive(ArchiveName::Sounds), Some(".\\data\\soundz.spd"));
        assert_eq!(ini.archive(ArchiveName::Rizzo), None);
        assert_eq!(ini.video_dir(), Some(".\\data"));
        assert_eq!(ini.entries("spud").count(), 2);
        assert_eq!(ini.get("spud", "path"), None);
    }

    #[test]
    fn trims_unquotes_and_skips_comments_and_stray_lines() {
        let ini = Ini::parse(
            "stray=1\n; comment=no\n[ a ] trailing\n  key = \"quoted value\" \nno equals\n;k=v\n[a]\nk2=",
        );
        assert_eq!(ini.sections(), ["a"]);
        assert_eq!(ini.get("A", "key"), Some("quoted value"));
        assert_eq!(ini.get("a", "k2"), Some(""));
        assert_eq!(ini.get("a", "stray"), None);
        assert_eq!(ini.get("a", "k"), None);
        assert_eq!(ini.entries("a").count(), 2);
    }

    #[test]
    fn round_trips_unchanged_text() {
        let ini = Ini::parse(SAMPLE);
        assert_eq!(ini.to_text(), SAMPLE);
        let odd = "; top\r\n[S]\r\n  K = v ; not a comment\r\nweird line\r\n";
        assert_eq!(Ini::parse(odd).to_text(), odd);
        assert_eq!(Ini::parse(odd).get("s", "k"), Some("v ; not a comment"));
    }

    #[test]
    fn set_replaces_appends_and_creates() {
        let mut ini = Ini::parse(SAMPLE);
        ini.set("SPUD", "MAIN", "x.spd");
        ini.set("spud", "rizzo", ".\\data\\rizzo.spd");
        ini.set("Options", "Sound", "1");
        assert_eq!(ini.get("spud", "main"), Some("x.spd"));
        assert_eq!(ini.archive(ArchiveName::Rizzo), Some(".\\data\\rizzo.spd"));
        assert_eq!(ini.get("options", "sound"), Some("1"));
        let text = ini.to_text();
        assert!(text.contains("main=x.spd\r\nsoundz=.\\data\\soundz.spd\r\nrizzo=.\\data\\rizzo.spd\r\n\r\n[TUTORIAL]"), "{text}");
        assert!(text.ends_with("RizzTut.exe\r\n\r\n[Options]\r\nSound=1\r\n"), "{text}");
        assert_eq!(Ini::parse(&text), ini);
    }

    #[test]
    fn encodes_windows_1252() {
        let mut ini = Ini::default();
        ini.set("s", "k", "€é");
        assert_eq!(ini.to_bytes().unwrap(), b"[s]\r\nk=\x80\xe9\r\n");
        assert_eq!(Ini::from_bytes(&ini.to_bytes().unwrap()).get("s", "k"), Some("€é"));
        ini.set("s", "k", "→");
        ini.to_bytes().unwrap_err();
    }
}

//! Animation definitions (resource type 1): one `Key value` line per property, describing how a
//! sprite group animates. Spec: `docs/formats/text-resources.md#animation-definitions-type-1`.

use std::fmt;

use crate::{Error, Result, text};

const WHAT: &str = "animation definition";

/// The first line of every definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Animal,
    Building,
}

/// An inclusive run of frame numbers, `first..last` in the file (`first` alone for one frame).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRange {
    pub first: u32,
    pub last: u32,
}

/// A comma-separated sequence of frame numbers and ranges, in playing order. Frame numbers are
/// relative to the definition's [`AnimDef::base_id`] (see the spec).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Frames(pub Vec<FrameRange>);

impl Frames {
    fn parse(value: &str) -> Result<Self, String> {
        let mut ranges = Vec::new();
        for item in value.split(',').map(str::trim) {
            let (first, last) = item.split_once("..").unwrap_or((item, item));
            let first = number::<u32>(first.trim())?;
            let last = number::<u32>(last.trim())?;
            if first > last {
                return Err(format!("descending frame range {item:?}"));
            }
            ranges.push(FrameRange { first, last });
        }
        Ok(Self(ranges))
    }

    /// Every frame number in order, ranges expanded.
    pub fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().flat_map(|r| r.first..=r.last)
    }

    /// The number of frames once ranges are expanded.
    pub fn len(&self) -> u64 {
        self.0.iter().map(|r| u64::from(r.last - r.first) + 1).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for Frames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, r) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            if r.first == r.last {
                write!(f, "{}", r.first)?;
            } else {
                write!(f, "{}..{}", r.first, r.last)?;
            }
        }
        Ok(())
    }
}

/// A tile offset, `x,y` in the file (`EntryTile`, `ExitTile`). Axes are not yet known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileOffset {
    pub x: i32,
    pub y: i32,
}

impl TileOffset {
    fn parse(value: &str) -> Result<Self, String> {
        let (x, y) =
            value.split_once(',').ok_or_else(|| format!("expected x,y, found {value:?}"))?;
        Ok(Self { x: number(x.trim())?, y: number(y.trim())? })
    }
}

/// A line whose key matches no keyword, kept verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKey {
    /// 1-based line number.
    pub line: usize,
    pub key: String,
    pub value: String,
}

/// A key accepted as a keyword although not spelled exactly like it (`Turner` for `Turn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InexactKey {
    /// 1-based line number.
    pub line: usize,
    pub written: String,
    pub read_as: &'static str,
}

/// `LLinger` when a definition has none (behaviour spec `objects.md`).
pub const DEFAULT_LINGER: u32 = 3;

/// The definition of object type *N* is group `FIRST_GROUP + GROUP_STEP * N`; type 0 (group
/// 30000) is the visitor.
pub const FIRST_GROUP: u32 = 30000;
pub const GROUP_STEP: u32 = 50;

/// The group ID holding object type `object_type`'s definition.
pub fn group_id(object_type: u32) -> Option<u32> {
    object_type.checked_mul(GROUP_STEP)?.checked_add(FIRST_GROUP)
}

/// The object type whose definition a group holds, if the ID fits the scheme.
pub fn object_type(group_id: u32) -> Option<u32> {
    let offset = group_id.checked_sub(FIRST_GROUP)?;
    (offset % GROUP_STEP == 0).then_some(offset / GROUP_STEP)
}

/// One parsed definition. Every property but the kind and `BaseID` is optional. Meanings are
/// from the behaviour spec `docs/research/behaviour/objects.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimDef {
    pub kind: Kind,
    /// `BaseID`: frame *f* is the sprite with flat ID `base_id + f` (0 for absolute IDs).
    pub base_id: u32,
    /// `AltBase` (structures): an absolute sprite ID drawn under the in-use frames while a
    /// visitor uses the structure; the idle still stays 5000 + *N* (`objects.md`, R12).
    pub alt_base: Option<u32>,
    /// `Simple`: simplified animal drawing (observed only as 1).
    pub simple: Option<u32>,
    /// `Speed`: the frame advances every `speed` ticks of the individual's animation counter.
    pub speed: Option<u32>,
    /// `Toward`: animals moving toward the viewer; structures: a visitor arriving.
    pub toward: Option<Frames>,
    /// `Away`: animals moving away from the viewer; structures: a visitor leaving.
    pub away: Option<Frames>,
    /// `Loop`: structures: a visitor using it.
    pub loop_frames: Option<Frames>,
    /// `Turn`: turning frames (animals).
    pub turn: Option<Frames>,
    /// `LLinger` (structures): a visitor leaves at the end of each loop pass with chance 1/k.
    pub linger: Option<u32>,
    /// `EntryTile` (structures): entrance tile offset.
    pub entry_tile: Option<TileOffset>,
    /// `ExitTile` (structures): exit tile offset.
    pub exit_tile: Option<TileOffset>,
    /// Lines whose key matches no keyword, in file order.
    pub unknown: Vec<UnknownKey>,
    /// Keys read as a keyword without being spelled exactly like it, in file order.
    pub inexact: Vec<InexactKey>,
}

impl AnimDef {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_str(&text::decode(bytes))
    }

    /// Parses already-decoded text (`\n` or `\r\n` line endings).
    pub fn parse_str(source: &str) -> Result<Self> {
        let mut lines = source
            .lines()
            .enumerate()
            .map(|(i, raw)| (i + 1, raw.split_once(';').map_or(raw, |(before, _)| before).trim()))
            .filter(|(_, line)| !line.is_empty());
        let (first, kind) = lines.next().ok_or_else(|| Error::invalid(WHAT, "no content"))?;
        let kind = match kind {
            "Animal" => Kind::Animal,
            "Building" => Kind::Building,
            other => {
                return Err(at(first, format!("expected Animal or Building, found {other:?}")));
            }
        };
        let mut b = Fields::default();
        let (mut unknown, mut inexact) = (Vec::new(), Vec::new());
        for (n, line) in lines {
            let (key, value) =
                line.split_once(char::is_whitespace).map_or((line, ""), |(k, v)| (k, v.trim()));
            let Some(keyword) = keyword(key) else {
                unknown.push(UnknownKey { line: n, key: key.to_owned(), value: value.to_owned() });
                continue;
            };
            if key != keyword {
                inexact.push(InexactKey { line: n, written: key.to_owned(), read_as: keyword });
            }
            b.set(keyword, value).map_err(|reason| at(n, format!("{key}: {reason}")))?;
        }
        Ok(Self {
            kind,
            base_id: b.base_id.ok_or_else(|| Error::invalid(WHAT, "no BaseID"))?,
            alt_base: b.alt_base,
            simple: b.simple,
            speed: b.speed,
            toward: b.toward,
            away: b.away,
            loop_frames: b.loop_frames,
            turn: b.turn,
            linger: b.linger,
            entry_tile: b.entry_tile,
            exit_tile: b.exit_tile,
            unknown,
            inexact,
        })
    }

    /// `LLinger`, or [`DEFAULT_LINGER`] when absent.
    pub fn linger_or_default(&self) -> u32 {
        self.linger.unwrap_or(DEFAULT_LINGER)
    }

    /// `ExitTile`, defaulting to `EntryTile`.
    pub fn exit_or_entry(&self) -> Option<TileOffset> {
        self.exit_tile.or(self.entry_tile)
    }
}

/// The properties collected so far.
#[derive(Default)]
struct Fields {
    base_id: Option<u32>,
    alt_base: Option<u32>,
    simple: Option<u32>,
    speed: Option<u32>,
    toward: Option<Frames>,
    away: Option<Frames>,
    loop_frames: Option<Frames>,
    turn: Option<Frames>,
    linger: Option<u32>,
    entry_tile: Option<TileOffset>,
    exit_tile: Option<TileOffset>,
}

const KEYWORDS: [&str; 11] = [
    "BaseID",
    "AltBase",
    "Simple",
    "Speed",
    "Toward",
    "Away",
    "Loop",
    "Turn",
    "LLinger",
    "EntryTile",
    "ExitTile",
];

/// Only this many leading letters of a keyword are compared.
const SIGNIFICANT: usize = 8;

/// The keyword a key is read as: the key starts with the keyword's first [`SIGNIFICANT`]
/// letters, ignoring ASCII case. No keyword's prefix is a prefix of another's.
fn keyword(key: &str) -> Option<&'static str> {
    KEYWORDS.into_iter().find(|kw| {
        let prefix = kw.as_bytes().get(..SIGNIFICANT).unwrap_or(kw.as_bytes());
        key.as_bytes().get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    })
}

impl Fields {
    /// Stores a keyword's value.
    fn set(&mut self, keyword: &str, value: &str) -> Result<(), String> {
        match keyword {
            "BaseID" => once(&mut self.base_id, number(value)?),
            "AltBase" => once(&mut self.alt_base, number(value)?),
            "Simple" => once(&mut self.simple, number(value)?),
            "Speed" => once(&mut self.speed, number(value)?),
            "Toward" => once(&mut self.toward, Frames::parse(value)?),
            "Away" => once(&mut self.away, Frames::parse(value)?),
            "Loop" => once(&mut self.loop_frames, Frames::parse(value)?),
            "Turn" => once(&mut self.turn, Frames::parse(value)?),
            "LLinger" => once(&mut self.linger, number(value)?),
            "EntryTile" => once(&mut self.entry_tile, TileOffset::parse(value)?),
            _ => once(&mut self.exit_tile, TileOffset::parse(value)?),
        }
    }
}

fn once<T>(slot: &mut Option<T>, value: T) -> Result<(), String> {
    if slot.is_some() {
        return Err("given twice".to_owned());
    }
    *slot = Some(value);
    Ok(())
}

fn number<T>(s: &str) -> Result<T, String>
where
    T: std::str::FromStr,
    T::Err: fmt::Display,
{
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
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

    fn range(first: u32, last: u32) -> FrameRange {
        FrameRange { first, last }
    }

    #[test]
    fn parses_an_animal() {
        let def = AnimDef::parse(
            b"Animal\r\nBaseID 500\r\nSimple 1\r\nSpeed  4 \r\nToward 1..6\r\nAway   7..12\r\n\
              ;Turn 0,0,3\r\nTurn 13,13,15\r\n\r\n; a note\r\n",
        )
        .unwrap();
        assert_eq!(def.kind, Kind::Animal);
        assert_eq!((def.base_id, def.simple, def.speed), (500, Some(1), Some(4)));
        assert_eq!(def.toward, Some(Frames(vec![range(1, 6)])));
        assert_eq!(def.away.as_ref().map(Frames::len), Some(6));
        assert_eq!(def.turn.unwrap().iter().collect::<Vec<_>>(), [13, 13, 15]);
        assert_eq!((def.unknown, def.loop_frames), (vec![], None));
    }

    #[test]
    fn parses_a_building() {
        let def = AnimDef::parse_str(
            "Building ; a comment\nBaseID  800\nAltBase 800\nEntryTile  2,-1\nExitTile -3,0\n\
             Toward 1..3,3,4..5\nLoop 0\nLLinger 25",
        )
        .unwrap();
        assert_eq!(def.kind, Kind::Building);
        assert_eq!(def.alt_base, Some(800));
        assert_eq!(def.entry_tile, Some(TileOffset { x: 2, y: -1 }));
        assert_eq!(def.exit_tile, Some(TileOffset { x: -3, y: 0 }));
        let toward = def.toward.unwrap();
        assert_eq!(toward.iter().collect::<Vec<_>>(), [1, 2, 3, 3, 4, 5]);
        assert_eq!(toward.to_string(), "1..3,3,4..5");
        assert_eq!(def.loop_frames, Some(Frames(vec![range(0, 0)])));
        assert_eq!(def.linger, Some(25));
    }

    #[test]
    fn reads_keys_by_prefix_ignoring_case() {
        let def = AnimDef::parse_str("Animal\nbaseid 7\nTurnaround 2,3\nEntryTilX 1,1\n").unwrap();
        assert_eq!(def.base_id, 7);
        assert_eq!(def.turn, Some(Frames(vec![range(2, 2), range(3, 3)])));
        assert_eq!(def.entry_tile, Some(TileOffset { x: 1, y: 1 }));
        assert_eq!(
            def.inexact.iter().map(|k| (k.line, k.read_as)).collect::<Vec<_>>(),
            [(2, "BaseID"), (3, "Turn"), (4, "EntryTile")]
        );
        assert_eq!(def.unknown, []);
        assert_eq!(def.linger_or_default(), DEFAULT_LINGER);
        assert_eq!(def.exit_or_entry(), def.entry_tile);
    }

    #[test]
    fn maps_group_ids_to_object_types() {
        assert_eq!(object_type(30000), Some(0));
        assert_eq!(object_type(35050), Some(101));
        assert_eq!(object_type(35060), None);
        assert_eq!(object_type(100), None);
        assert_eq!(group_id(101), Some(35050));
        assert_eq!(group_id(u32::MAX), None);
    }

    #[test]
    fn keeps_unknown_keys() {
        let def = AnimDef::parse_str("Animal\nBaseID 1\nWobble 1,2\nFlag\nTur 1\n").unwrap();
        assert_eq!(
            def.unknown,
            [
                UnknownKey { line: 3, key: "Wobble".into(), value: "1,2".into() },
                UnknownKey { line: 4, key: "Flag".into(), value: String::new() },
                UnknownKey { line: 5, key: "Tur".into(), value: "1".into() },
            ]
        );
    }

    #[test]
    fn rejects_malformed_definitions() {
        for (source, needle) in [
            ("", "no content"),
            ("; only a comment\n", "no content"),
            ("Plant\nBaseID 1", "expected Animal or Building"),
            ("Animal\nSpeed 1", "no BaseID"),
            ("Animal\nBaseID 1\nBaseID 2", "given twice"),
            ("Animal\nBaseID x", "expected a number"),
            ("Animal\nBaseID 99999999999", "too large"),
            ("Animal\nBaseID -1", "invalid digit"),
            ("Animal\nBaseID 1\nToward 5..2", "descending"),
            ("Animal\nBaseID 1\nToward 1,,2", "expected a number"),
            ("Animal\nBaseID 1\nAway 1..", "expected a number"),
            ("Building\nBaseID 1\nEntryTile 3", "expected x,y"),
            ("Building\nBaseID 1\nEntryTile 1,+", "expected a number"),
        ] {
            let err = AnimDef::parse_str(source).unwrap_err().to_string();
            assert!(err.contains(needle), "{source:?}: {err}");
        }
    }
}

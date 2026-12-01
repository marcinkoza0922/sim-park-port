//! The script language: one statement per line, `#` starts a comment, words separated by
//! spaces, double quotes around words with spaces. Syntax: `docs/design/sim.md`, sim-harness.

mod wave3;

use std::fmt;

use park_sim::{Climate, Difficulty, DisasterKind, MailAction, Screen, ViewRect};

pub use wave3::{command as wave3_command, command_line as wave3_command_line};

/// An object type in a script: its number, or its object-table name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeRef {
    Number(u16),
    Name(String),
}

/// An object or creature handle: a number, or `last` (the last `Placed` handle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdRef {
    Id(u32),
    Last,
}

/// What the Net is aimed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetTarget {
    Id(IdRef),
    /// The animal on this tile that arrived last (the harness's stand-in for a pixel pick).
    Tile(i32, i32),
}

/// A value `expect` can check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Money,
    Step,
    Objects,
    Creatures,
    /// Evaluations made this session.
    Evaluations,
    /// Messages in the mailbox.
    Mail,
    /// The identification count *I*.
    Identified,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// `seed N`: the seed for `Sim::new`; only before the first sim statement.
    Seed(u32),
    /// `open PATH`: open a `.PRK` or `.spk` saved park into the current session.
    Open(String),
    NewMap,
    NewPark {
        name: String,
        difficulty: Difficulty,
        climate: Climate,
    },
    Place {
        object_type: TypeRef,
        x: i32,
        y: i32,
    },
    Bulldoze {
        x: i32,
        y: i32,
        target: Option<IdRef>,
    },
    Net(NetTarget),
    Microphone {
        x: i32,
        y: i32,
        target: Option<IdRef>,
    },
    CardsShown(Vec<TypeRef>),
    Pause(bool),
    Layers(u8),
    Cheat(String),
    /// `tick [N]`: N ticks (default 1).
    Tick(u64),
    /// `week [N]`: N × 40 ticks.
    Week(u64),
    /// `until STEP`: tick until the calendar step is at least STEP.
    Until(u32),
    /// `dump`: write the full state.
    Dump,
    ExpectHash(u64),
    Expect(Field, i64),
    /// `elapse MS`: wall time with no ticks (`Command::Elapsed`).
    Elapse(u32),
    Touch,
    Screen(Screen),
    /// `view X Y W H`: the park view's origin tile and size in pixels.
    View(ViewRect),
    Disaster(DisasterKind),
    NoDisasters(bool),
    Rizzo(bool),
    /// `peek-ended clicked|ignored`.
    PeekEnded(bool),
    RizzoDone,
    Mail {
        id: u32,
        action: MailAction,
    },
    Identify(TypeRef),
    Climate(Climate),
    /// `graph-slots T…`: up to five types, `-` for an empty slot.
    GraphSlots(Vec<Option<TypeRef>>),
}

/// A statement with its 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub line: usize,
    pub op: Op,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Splits a line into words: spaces separate, double quotes group, `#` outside quotes ends
/// the line.
fn words(line: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '#' {
            break;
        } else if c == '"' {
            chars.next();
            let mut word = String::new();
            loop {
                match chars.next() {
                    Some('"') => break,
                    Some(c) => word.push(c),
                    None => return Err("unterminated quote".into()),
                }
            }
            out.push(word);
        } else {
            let mut word = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() || c == '#' {
                    break;
                }
                word.push(c);
                chars.next();
            }
            out.push(word);
        }
    }
    Ok(out)
}

fn number<T: std::str::FromStr>(word: &str) -> Result<T, String>
where
    T::Err: fmt::Display,
{
    word.parse().map_err(|e| format!("expected a number, found {word:?}: {e}"))
}

fn hex_or_decimal(word: &str) -> Result<u64, String> {
    match word.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16).map_err(|e| format!("{word:?}: {e}")),
        None => number(word),
    }
}

fn type_ref(word: &str) -> TypeRef {
    word.parse().map_or_else(|_| TypeRef::Name(word.to_owned()), TypeRef::Number)
}

fn id_ref(word: &str) -> Result<IdRef, String> {
    if word == "last" { Ok(IdRef::Last) } else { number(word).map(IdRef::Id) }
}

pub fn difficulty(word: &str) -> Result<Difficulty, String> {
    match word.to_ascii_lowercase().as_str() {
        "easy" => Ok(Difficulty::Easy),
        "medium" => Ok(Difficulty::Medium),
        "hard" => Ok(Difficulty::Hard),
        _ => Err(format!("unknown difficulty {word:?}")),
    }
}

/// The script name of a difficulty.
pub fn difficulty_name(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "easy",
        Difficulty::Medium => "medium",
        Difficulty::Hard => "hard",
    }
}

/// The script name of a climate: its visible name, lower case, spaces as hyphens.
pub fn climate_name(c: Climate) -> String {
    c.name().to_ascii_lowercase().replace(' ', "-")
}

pub fn climate(word: &str) -> Result<Climate, String> {
    let w = word.to_ascii_lowercase();
    Climate::ALL
        .into_iter()
        .find(|&c| climate_name(c) == w)
        .ok_or_else(|| format!("unknown climate {word:?}"))
}

fn on_off(word: &str) -> Result<bool, String> {
    match word {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!("expected on or off, found {word:?}")),
    }
}

fn optional_id(word: Option<&String>) -> Result<Option<IdRef>, String> {
    word.map(|w| id_ref(w)).transpose()
}

fn op(words: &[String]) -> Result<Op, String> {
    let w: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Some(op) = wave3::op(&w) {
        return op;
    }
    let arg = |i: usize| w.get(i).copied().unwrap_or("");
    let arity = |n: std::ops::RangeInclusive<usize>| {
        let found = w.len().saturating_sub(1);
        if n.contains(&found) {
            Ok(())
        } else {
            Err(format!("{} takes {n:?} arguments, found {found}", arg(0)))
        }
    };
    Ok(match arg(0) {
        "seed" => {
            arity(1..=1)?;
            Op::Seed(u32::try_from(hex_or_decimal(arg(1))?).map_err(|e| e.to_string())?)
        }
        "open" => {
            arity(1..=1)?;
            Op::Open(arg(1).to_owned())
        }
        "newmap" => {
            arity(0..=0)?;
            Op::NewMap
        }
        "newpark" => {
            arity(3..=3)?;
            Op::NewPark {
                name: arg(1).to_owned(),
                difficulty: difficulty(arg(2))?,
                climate: climate(arg(3))?,
            }
        }
        "place" => {
            arity(3..=3)?;
            Op::Place { object_type: type_ref(arg(1)), x: number(arg(2))?, y: number(arg(3))? }
        }
        "bulldoze" => {
            arity(2..=3)?;
            let target = optional_id(words.get(3))?;
            Op::Bulldoze { x: number(arg(1))?, y: number(arg(2))?, target }
        }
        "net" => {
            arity(1..=2)?;
            if w.len() == 3 {
                Op::Net(NetTarget::Tile(number(arg(1))?, number(arg(2))?))
            } else {
                Op::Net(NetTarget::Id(id_ref(arg(1))?))
            }
        }
        "mic" => {
            arity(2..=3)?;
            let target = optional_id(words.get(3))?;
            Op::Microphone { x: number(arg(1))?, y: number(arg(2))?, target }
        }
        "cards-shown" => Op::CardsShown(w.iter().skip(1).map(|s| type_ref(s)).collect()),
        "pause" => {
            arity(1..=1)?;
            Op::Pause(on_off(arg(1))?)
        }
        "layers" => {
            arity(1..=1)?;
            Op::Layers(u8::try_from(hex_or_decimal(arg(1))?).map_err(|e| e.to_string())?)
        }
        "cheat" => {
            arity(1..=1)?;
            Op::Cheat(arg(1).to_owned())
        }
        "tick" | "week" => {
            arity(0..=1)?;
            let n = if w.len() == 2 { number(arg(1))? } else { 1 };
            if arg(0) == "tick" { Op::Tick(n) } else { Op::Week(n) }
        }
        "until" => {
            arity(1..=1)?;
            Op::Until(number(arg(1))?)
        }
        "dump" => {
            arity(0..=0)?;
            Op::Dump
        }
        "expect-hash" => {
            arity(1..=1)?;
            Op::ExpectHash(hex_or_decimal(arg(1))?)
        }
        "expect" => {
            arity(2..=2)?;
            let field = match arg(1) {
                "money" => Field::Money,
                "step" => Field::Step,
                "objects" => Field::Objects,
                "creatures" => Field::Creatures,
                "evaluations" => Field::Evaluations,
                "mail" => Field::Mail,
                "identified" => Field::Identified,
                other => return Err(format!("unknown field {other:?}")),
            };
            Op::Expect(field, number(arg(2))?)
        }
        other => return Err(format!("unknown statement {other:?}")),
    })
}

/// Parses a whole script.
pub fn parse(source: &str) -> Result<Vec<Statement>, ParseError> {
    let mut out = Vec::new();
    for (i, text) in source.lines().enumerate() {
        let line = i + 1;
        let err = |message| ParseError { line, message };
        let words = words(text).map_err(err)?;
        if words.is_empty() {
            continue;
        }
        out.push(Statement { line, op: op(&words).map_err(err)? });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_statement() {
        let script = r#"
            seed 0x10   # comment
            newmap
            newpark "My Park" easy continental-warm
            place "American Elm" 10 12
            place 187 3 4
            bulldoze 1 2
            bulldoze 1 2 last
            net 7
            net 3 4
            mic 5 5
            cards-shown 3 "Bench"
            pause on
            layers 0x7f
            cheat WARBUCKS
            tick
            week 3
            until 48
            dump
            expect-hash 0xdeadbeef
            expect money 100
            open "park.prk"
        "#;
        let ops: Vec<Op> = parse(script).unwrap().into_iter().map(|s| s.op).collect();
        assert_eq!(ops[0], Op::Seed(16));
        assert_eq!(
            ops[2],
            Op::NewPark {
                name: "My Park".into(),
                difficulty: Difficulty::Easy,
                climate: Climate::ContinentalWarm
            }
        );
        assert_eq!(
            ops[3],
            Op::Place { object_type: TypeRef::Name("American Elm".into()), x: 10, y: 12 }
        );
        assert_eq!(ops[4], Op::Place { object_type: TypeRef::Number(187), x: 3, y: 4 });
        assert_eq!(ops[6], Op::Bulldoze { x: 1, y: 2, target: Some(IdRef::Last) });
        assert_eq!(ops[8], Op::Net(NetTarget::Tile(3, 4)));
        assert_eq!(
            ops[10],
            Op::CardsShown(vec![TypeRef::Number(3), TypeRef::Name("Bench".into())])
        );
        assert_eq!(ops[14], Op::Tick(1));
        assert_eq!(ops[15], Op::Week(3));
        assert_eq!(ops[18], Op::ExpectHash(0xdead_beef));
        assert_eq!(ops[19], Op::Expect(Field::Money, 100));
        assert_eq!(ops[20], Op::Open("park.prk".into()));
        assert_eq!(ops.len(), 21);
    }

    #[test]
    fn reports_errors_with_line_numbers() {
        let err = parse("tick\nplace 1 2\n").unwrap_err();
        assert_eq!(err.line, 2);
        parse("newpark \"x").unwrap_err();
        parse("newpark x easy nowhere").unwrap_err();
        parse("fly away").unwrap_err();
        parse("pause maybe").unwrap_err();
        for c in Climate::ALL {
            assert_eq!(climate(&climate_name(c)), Ok(c));
        }
    }
}

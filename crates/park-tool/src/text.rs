//! `park-tool text`: pretty-prints parsed text resources, or checks that all of them parse.

use std::collections::BTreeMap;
use std::io::Write;

use anyhow::bail;
use park_formats::anim_def::{self, AnimDef, Frames};
use park_formats::call_text::Resource;
use park_formats::call_text::identify::{Outcome, Span, Tree};
use park_formats::email::Email;
use park_formats::encyclopedia::Page;
use park_formats::rizzo_script::{Script, Track};
use park_formats::spd::{Archive, ResourceType};

/// Which entries to show.
#[derive(Debug, Clone, Copy)]
pub struct Filter {
    pub kind: Option<u32>,
    pub group: Option<u32>,
}

enum Parsed {
    Anim(AnimDef),
    Type2(Resource),
    Page(Page),
    Email(Email),
    Script(Script),
}

/// Parses an entry of a structured text type; `None` for other types.
fn parse(kind: ResourceType, group: u32, bytes: &[u8]) -> Option<park_formats::Result<Parsed>> {
    Some(match kind {
        ResourceType::ANIMATION => AnimDef::parse(bytes).map(Parsed::Anim),
        ResourceType::CALL_TEXT => Resource::parse(group, bytes).map(Parsed::Type2),
        ResourceType::ENCYCLOPEDIA => Page::parse(bytes).map(Parsed::Page),
        ResourceType::EMAIL => Email::parse(bytes).map(Parsed::Email),
        ResourceType::RIZZO_MOUTH => Script::parse(bytes, Track::Mouth).map(Parsed::Script),
        ResourceType::RIZZO_GESTURE => Script::parse(bytes, Track::Gesture).map(Parsed::Script),
        _ => return None,
    })
}

pub fn run(
    out: &mut impl Write,
    archives: &[(String, Archive)],
    filter: Filter,
    check: bool,
) -> anyhow::Result<()> {
    if let Some(kind) = filter.kind
        && !ResourceType(kind).is_text()
    {
        bail!("type {kind} is not a text type (1, 2, 6, 7, 8, 9)");
    }
    let mut counts: BTreeMap<ResourceType, (usize, usize)> = BTreeMap::new();
    for (name, archive) in archives {
        for (group, index, bytes) in archive.entries() {
            if filter.kind.is_some_and(|k| group.kind != ResourceType(k))
                || filter.group.is_some_and(|id| group.id != id)
            {
                continue;
            }
            let Some(result) = parse(group.kind, group.id, bytes) else { continue };
            let at = format!("{name} {} {} [{index}]", group.kind, group.id);
            let count = counts.entry(group.kind).or_default();
            count.0 += 1;
            match result {
                Err(e) => {
                    count.1 += 1;
                    writeln!(out, "{at}: error: {e}")?;
                }
                Ok(parsed) if check => report_unknown(out, &at, &parsed)?,
                Ok(parsed) => {
                    writeln!(out, "== {at}")?;
                    print(out, group.id, &parsed)?;
                    writeln!(out)?;
                }
            }
        }
    }
    let failed: usize = counts.values().map(|c| c.1).sum();
    if check {
        for (kind, (total, bad)) in &counts {
            writeln!(out, "{:<14} {total:>4} parsed, {bad} failed", kind.to_string())?;
        }
    }
    if failed > 0 {
        bail!("{failed} resources failed to parse");
    }
    Ok(())
}

fn report_unknown(out: &mut impl Write, at: &str, parsed: &Parsed) -> anyhow::Result<()> {
    if let Parsed::Anim(def) = parsed {
        for key in &def.unknown {
            writeln!(out, "{at}: unknown key {:?} on line {}: {:?}", key.key, key.line, key.value)?;
        }
        for key in &def.inexact {
            writeln!(
                out,
                "{at}: key {:?} on line {} read as {}",
                key.written, key.line, key.read_as
            )?;
        }
    }
    Ok(())
}

fn print(out: &mut impl Write, group: u32, parsed: &Parsed) -> anyhow::Result<()> {
    match parsed {
        Parsed::Anim(def) => print_anim(out, group, def),
        Parsed::Type2(Resource::Call(call)) => Ok(writeln!(out, "call: {}", call.text)?),
        Parsed::Type2(Resource::Credits(credits)) => {
            for line in &credits.lines {
                writeln!(out, "  {line}")?;
            }
            Ok(())
        }
        Parsed::Type2(Resource::Identify(tree)) => print_tree(out, tree),
        Parsed::Page(page) => {
            writeln!(out, "name:        {}", page.name)?;
            writeln!(out, "scientific:  {}", page.scientific_name)?;
            writeln!(out, "description: {}", page.description)?;
            writeln!(out, "notes:       {}", page.notes)?;
            Ok(writeln!(out, "{}: {}", page.list_heading, page.list.join(", "))?)
        }
        Parsed::Email(email) => {
            writeln!(out, "kind:    {:?}", email.kind)?;
            writeln!(out, "from:    {}", email.sender)?;
            writeln!(out, "subject: {}", email.subject)?;
            for line in email.body_lines() {
                writeln!(out, "  | {line}")?;
            }
            for line in &email.extra {
                writeln!(out, "extra:   {line}")?;
            }
            Ok(())
        }
        Parsed::Script(script) => {
            let tokens: Vec<String> = script.tokens.iter().map(ToString::to_string).collect();
            Ok(writeln!(out, "{:?}, {} tokens: {}", script.track, tokens.len(), tokens.join(","))?)
        }
    }
}

fn print_anim(out: &mut impl Write, group: u32, def: &AnimDef) -> anyhow::Result<()> {
    writeln!(out, "{:?}, BaseID {}", def.kind, def.base_id)?;
    if let Some(object) = anim_def::object_type(group) {
        writeln!(out, "  object type {object}")?;
    }
    let numbers = [
        ("AltBase", def.alt_base),
        ("Simple", def.simple),
        ("Speed", def.speed),
        ("LLinger", def.linger),
    ];
    for (key, value) in numbers {
        if let Some(value) = value {
            writeln!(out, "  {key:<9} {value}")?;
        }
    }
    let frames = [
        ("Toward", &def.toward),
        ("Away", &def.away),
        ("Loop", &def.loop_frames),
        ("Turn", &def.turn),
    ];
    for (key, value) in frames {
        if let Some(frames) = value {
            writeln!(out, "  {key:<9} {frames} ({} frames)", Frames::len(frames))?;
        }
    }
    for (key, tile) in [("EntryTile", def.entry_tile), ("ExitTile", def.exit_tile)] {
        if let Some(tile) = tile {
            writeln!(out, "  {key:<9} x {}, y {}", tile.x, tile.y)?;
        }
    }
    for key in &def.unknown {
        writeln!(out, "  unknown key {:?} on line {}: {:?}", key.key, key.line, key.value)?;
    }
    for key in &def.inexact {
        writeln!(out, "  (key {:?} on line {} read as {})", key.written, key.line, key.read_as)?;
    }
    Ok(())
}

/// The tree from the root down, children indented under the answer that leads to them.
fn print_tree(out: &mut impl Write, tree: &Tree) -> anyhow::Result<()> {
    let mut stack = vec![(String::new(), 0)];
    while let Some((path, depth)) = stack.pop() {
        let Some(node) = tree.node(&path) else { continue };
        let indent = "  ".repeat(depth);
        writeln!(out, "{indent}@{path}  {}", marked(&node.statement))?;
        match &node.outcome {
            Outcome::Question { question, answers } => {
                writeln!(out, "{indent}  ? {question}")?;
                for digit in (0..answers.len()).rev() {
                    stack.push((format!("{path}{digit}"), depth + 1));
                }
                let labels: Vec<String> = answers
                    .iter()
                    .enumerate()
                    .map(|(i, a)| format!("{i}: {} (picture {})", a.label, a.picture))
                    .collect();
                writeln!(out, "{indent}  {}", labels.join("; "))?;
            }
            Outcome::Species { name, object_type } => {
                let page = 13000 + u64::from(*object_type);
                writeln!(out, "{indent}  = {name} (object type {object_type}, page {page})")?;
            }
        }
    }
    Ok(())
}

/// A statement with marks shown as `[text:X1]` / `[text:x1]`.
fn marked(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| match span {
            Span::Text(text) => text.clone(),
            Span::Mark { text, upper, level } => {
                format!("[{text}:{}{level}]", if *upper { 'X' } else { 'x' })
            }
        })
        .collect()
}

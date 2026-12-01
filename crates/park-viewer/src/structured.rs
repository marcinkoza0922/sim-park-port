//! Structured formatting for non-sprite text and object-table resources, with raw fallback.

mod object;

use park_formats::anim_def::{self, AnimDef, Frames};
use park_formats::call_text::identify::{Outcome, Plain, Tree};
use park_formats::call_text::{CallText, Credits, Resource as Type2};
use park_formats::email::{Email, Kind as EmailKind};
use park_formats::encyclopedia::Page;
use park_formats::object_table::{ObjectRecord, ObjectTable};
use park_formats::rizzo_script::{Script, Token, Track};
use park_formats::spd::ResourceType;
use park_formats::text;

/// Bytes per row in a hex dump.
pub const HEX_BYTES_PER_ROW: usize = 16;

/// Visual tone for a rendered line in the info pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Heading,
    Text,
    Dim,
}

/// One formatted line of an entry's info pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledLine {
    pub tone: Tone,
    pub text: String,
}

/// How an entry is currently being displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    /// Parsed structured view succeeded.
    Parsed,
    /// Raw text or hex view (either toggled by user or type has no structured parser).
    Raw,
    /// Structured view was requested, but parsing failed and fell back to raw.
    Fallback,
}

/// The scrollable body of a non-sprite entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyContent {
    /// Pre-formatted lines (structured view, raw text, or small fallback hex).
    Lines(Vec<StyledLine>),
    /// Lazy hex dump over the raw entry bytes (avoids allocating for large sounds).
    Hex { total_rows: usize },
}

/// Formatted representation of one archive entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedEntry {
    pub mode: DisplayMode,
    pub content: BodyContent,
}

impl FormattedEntry {
    pub fn line_count(&self) -> usize {
        match &self.content {
            BodyContent::Lines(lines) => lines.len(),
            BodyContent::Hex { total_rows } => *total_rows,
        }
    }
}

/// Whether `kind` has a structured parser in `park-formats`.
pub fn supports_structured(kind: ResourceType) -> bool {
    kind.is_text() || kind == ResourceType::OBJECT_TABLE
}

/// Formats one entry in either structured (`raw == false`) or raw (`raw == true`) mode.
pub fn format_entry(
    kind: ResourceType,
    group_id: u32,
    data: &[u8],
    raw: bool,
    max_cols: usize,
    objects: Option<&ObjectTable>,
) -> FormattedEntry {
    let width = max_cols.max(16);
    if data.is_empty() {
        let mode =
            if raw || !supports_structured(kind) { DisplayMode::Raw } else { DisplayMode::Parsed };
        return FormattedEntry {
            mode,
            content: BodyContent::Lines(vec![line(Tone::Dim, "(empty entry)")]),
        };
    }

    if !raw && let Some(result) = parse_structured(kind, group_id, data, width, objects) {
        return match result {
            Ok(lines) => {
                FormattedEntry { mode: DisplayMode::Parsed, content: BodyContent::Lines(lines) }
            }
            Err(err) => {
                let mut lines =
                    vec![line(Tone::Dim, format!("(parse error: {err} -- showing raw)")), blank()];
                if kind.is_text() {
                    append_raw_text(&mut lines, data);
                } else {
                    append_hex_lines(&mut lines, data);
                }
                FormattedEntry { mode: DisplayMode::Fallback, content: BodyContent::Lines(lines) }
            }
        };
    }

    if kind.is_text() {
        let mut lines = Vec::new();
        append_raw_text(&mut lines, data);
        FormattedEntry { mode: DisplayMode::Raw, content: BodyContent::Lines(lines) }
    } else {
        FormattedEntry {
            mode: DisplayMode::Raw,
            content: BodyContent::Hex { total_rows: data.len().div_ceil(HEX_BYTES_PER_ROW) },
        }
    }
}

/// Formats one 16-byte row of a hex dump, returning `None` past the end of `data`.
pub fn hex_row(data: &[u8], row: usize) -> Option<String> {
    let start = row.checked_mul(HEX_BYTES_PER_ROW)?;
    let tail = data.get(start..)?;
    let chunk = tail.get(..HEX_BYTES_PER_ROW).unwrap_or(tail);
    if chunk.is_empty() {
        return None;
    }
    let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
    Some(format!("{start:04x} {}", hex.join(" ")))
}

fn parse_structured(
    kind: ResourceType,
    group_id: u32,
    data: &[u8],
    width: usize,
    objects: Option<&ObjectTable>,
) -> Option<park_formats::Result<Vec<StyledLine>>> {
    Some(match kind {
        ResourceType::ANIMATION => {
            AnimDef::parse(data).map(|def| format_anim(group_id, &def, objects, width))
        }
        ResourceType::CALL_TEXT => {
            Type2::parse(group_id, data).map(|res| format_type2(&res, width))
        }
        ResourceType::OBJECT_TABLE => {
            ObjectRecord::parse(data).map(|rec| object::format_object(&rec, objects, width))
        }
        ResourceType::ENCYCLOPEDIA => {
            Page::parse(data).map(|page| format_encyclopedia(&page, width))
        }
        ResourceType::EMAIL => Email::parse(data).map(|email| format_email(&email, width)),
        ResourceType::RIZZO_MOUTH => {
            Script::parse(data, Track::Mouth).map(|script| format_rizzo(&script, width))
        }
        ResourceType::RIZZO_GESTURE => {
            Script::parse(data, Track::Gesture).map(|script| format_rizzo(&script, width))
        }
        _ => return None,
    })
}

fn format_anim(
    group_id: u32,
    def: &AnimDef,
    objects: Option<&ObjectTable>,
    width: usize,
) -> Vec<StyledLine> {
    let mut out = vec![line(Tone::Heading, format!("{:?} animation", def.kind))];
    out.push(line(Tone::Text, format!("BaseID:      {}", def.base_id)));
    if let Some(obj) = anim_def::object_type(group_id) {
        let label = match obj {
            0 => "0 (Visitor)".to_owned(),
            n => object::resolve_object(n, objects),
        };
        out.push(line(Tone::Text, format!("Object type: {label}")));
    }
    for (name, val) in [
        ("AltBase", def.alt_base),
        ("Simple", def.simple),
        ("Speed", def.speed),
        ("LLinger", def.linger),
    ] {
        if let Some(v) = val {
            out.push(line(Tone::Text, format!("{name:<12} {v}")));
        }
    }
    for (name, frames) in [
        ("Toward", &def.toward),
        ("Away", &def.away),
        ("Loop", &def.loop_frames),
        ("Turn", &def.turn),
    ] {
        if let Some(frames) = frames {
            let text = format!("{frames} ({} frames)", Frames::len(frames));
            push_wrapped(
                &mut out,
                &format!("{name:<12} "),
                "             ",
                &text,
                Tone::Text,
                width,
            );
        }
    }
    for (name, tile) in [("EntryTile", def.entry_tile), ("ExitTile", def.exit_tile)] {
        if let Some(t) = tile {
            out.push(line(Tone::Text, format!("{name:<12} x={}, y={}", t.x, t.y)));
        }
    }
    for key in &def.inexact {
        out.push(line(
            Tone::Dim,
            format!("note: line {} {:?} read as {}", key.line, key.written, key.read_as),
        ));
    }
    for key in &def.unknown {
        out.push(line(
            Tone::Dim,
            format!("unknown: line {} {:?} = {:?}", key.line, key.key, key.value),
        ));
    }
    out
}

fn format_type2(res: &Type2, width: usize) -> Vec<StyledLine> {
    match res {
        Type2::Call(CallText { text }) => {
            let mut out = vec![line(Tone::Heading, "Call text")];
            push_wrapped(&mut out, "", "", text, Tone::Text, width);
            out
        }
        Type2::Credits(Credits { lines }) => {
            let mut out =
                vec![line(Tone::Heading, format!("Credits ({} lines)", lines.len())), blank()];
            for raw_line in lines {
                let expanded = raw_line.replace('\t', "    ");
                if expanded.chars().count() <= width {
                    out.push(line(Tone::Text, expanded));
                } else {
                    push_wrapped(&mut out, "", "  ", &expanded, Tone::Text, width);
                }
            }
            out
        }
        Type2::Identify(tree) => format_tree(tree, width),
    }
}

fn format_tree(tree: &Tree, width: usize) -> Vec<StyledLine> {
    let mut out = vec![
        line(Tone::Heading, format!("Identa-Species tree ({} nodes)", tree.nodes.len())),
        blank(),
    ];
    let mut stack = vec![(String::new(), 0usize)];
    while let Some((path, depth)) = stack.pop() {
        let Some(node) = tree.node(&path) else { continue };
        let indent = "  ".repeat(depth.min(6));
        let tag = if path.is_empty() { "@root".to_owned() } else { format!("@{path}") };
        let stmt = Plain(&node.statement).to_string();
        push_wrapped(
            &mut out,
            &format!("{indent}{tag} "),
            &format!("{indent}  "),
            &stmt,
            Tone::Heading,
            width,
        );
        match &node.outcome {
            Outcome::Question { question, answers } => {
                push_wrapped(
                    &mut out,
                    &format!("{indent}  ? "),
                    &format!("{indent}    "),
                    question,
                    Tone::Text,
                    width,
                );
                for (i, ans) in answers.iter().enumerate() {
                    let text = format!("{i}: {} (pic {})", ans.label, ans.picture);
                    push_wrapped(
                        &mut out,
                        &format!("{indent}    "),
                        &format!("{indent}      "),
                        &text,
                        Tone::Dim,
                        width,
                    );
                }
                for digit in (0..answers.len()).rev() {
                    stack.push((format!("{path}{digit}"), depth + 1));
                }
            }
            Outcome::Species { name, object_type } => {
                let page = 13000 + u64::from(*object_type);
                let text = format!("= {name} (type {object_type}, page {page})");
                push_wrapped(
                    &mut out,
                    &format!("{indent}  "),
                    &format!("{indent}    "),
                    &text,
                    Tone::Text,
                    width,
                );
            }
        }
    }
    out
}

fn format_encyclopedia(page: &Page, width: usize) -> Vec<StyledLine> {
    let mut out =
        vec![line(Tone::Heading, &page.name), line(Tone::Dim, &page.scientific_name), blank()];
    push_wrapped(&mut out, "", "", &page.description, Tone::Text, width);
    out.push(blank());
    push_wrapped(&mut out, "", "", &page.notes, Tone::Text, width);
    out.push(blank());
    out.push(line(Tone::Heading, format!("{}:", page.list_heading)));
    if page.list.is_empty() {
        out.push(line(Tone::Dim, "  (none)"));
    } else {
        for item in &page.list {
            push_wrapped(&mut out, "  - ", "    ", item, Tone::Text, width);
        }
    }
    out
}

fn format_email(email: &Email, width: usize) -> Vec<StyledLine> {
    let kind = match email.kind {
        EmailKind::Message => "Message",
        EmailKind::Question => "Question",
    };
    let mut out = vec![
        line(Tone::Heading, format!("Email ({kind})")),
        line(Tone::Text, format!("From:    {}", email.sender)),
        line(Tone::Text, format!("Subject: {}", email.subject)),
        blank(),
    ];
    for body_line in email.body_lines() {
        if body_line.trim().is_empty() {
            out.push(blank());
        } else {
            push_wrapped(&mut out, "", "", body_line, Tone::Text, width);
        }
    }
    if !email.extra.is_empty() {
        out.push(blank());
        out.push(line(Tone::Dim, "Extra:"));
        for extra in &email.extra {
            push_wrapped(&mut out, "  ", "  ", extra, Tone::Dim, width);
        }
    }
    out
}

fn format_rizzo(script: &Script, width: usize) -> Vec<StyledLine> {
    let track = match script.track {
        Track::Mouth => "Mouth",
        Track::Gesture => "Gesture",
    };
    let (mut r_cnt, mut w_cnt, mut s_cnt, mut wait_total) = (0usize, 0usize, 0usize, 0u32);
    for token in &script.tokens {
        match token {
            Token::R(_) => r_cnt += 1,
            Token::W(n) => {
                w_cnt += 1;
                wait_total = wait_total.saturating_add(u32::from(*n));
            }
            Token::S(_) => s_cnt += 1,
        }
    }
    let summary = match script.track {
        Track::Mouth => format!("R: {r_cnt}   W: {w_cnt} (total wait {wait_total})"),
        Track::Gesture => format!("R: {r_cnt}   W: {w_cnt} (total wait {wait_total})   S: {s_cnt}"),
    };
    let mut out = vec![
        line(Tone::Heading, format!("Rizzo {track} script ({} tokens)", script.tokens.len())),
        line(Tone::Dim, summary),
        blank(),
    ];
    let mut tokens: Vec<String> = script.tokens.iter().map(ToString::to_string).collect();
    tokens.push("E".to_owned());
    push_wrapped(&mut out, "", "", &tokens.join(", "), Tone::Text, width);
    out
}

fn append_raw_text(out: &mut Vec<StyledLine>, data: &[u8]) {
    for raw_line in text::decode(data).lines() {
        out.push(line(Tone::Text, raw_line.replace('\t', "    ")));
    }
}

fn append_hex_lines(out: &mut Vec<StyledLine>, data: &[u8]) {
    let total = data.len().div_ceil(HEX_BYTES_PER_ROW);
    for row in 0..total {
        if let Some(text) = hex_row(data, row) {
            out.push(line(Tone::Dim, text));
        }
    }
}

fn line(tone: Tone, text: impl Into<String>) -> StyledLine {
    StyledLine { tone, text: text.into() }
}

fn blank() -> StyledLine {
    StyledLine { tone: Tone::Text, text: String::new() }
}

/// Word-wraps `text` into `out` at `width` columns, preserving embedded `\n` line breaks.
fn push_wrapped(
    out: &mut Vec<StyledLine>,
    first_prefix: &str,
    cont_prefix: &str,
    text: &str,
    tone: Tone,
    width: usize,
) {
    let mut is_first_para = true;
    for para in text.split('\n') {
        let prefix = if is_first_para { first_prefix } else { cont_prefix };
        is_first_para = false;
        let expanded = para.replace('\t', "    ");
        let words: Vec<&str> = expanded.split_whitespace().collect();
        if words.is_empty() {
            out.push(line(tone, prefix.trim_end()));
            continue;
        }
        let mut buf = prefix.to_owned();
        let mut buf_len = buf.chars().count();
        let mut has_word = false;
        let cont_len = cont_prefix.chars().count();
        for word in words {
            let word_len = word.chars().count();
            if has_word && buf_len + 1 + word_len > width {
                out.push(line(tone, std::mem::take(&mut buf)));
                buf.push_str(cont_prefix);
                buf_len = cont_len;
                has_word = false;
            }
            if has_word {
                buf.push(' ');
                buf_len += 1;
            }
            let avail = width.saturating_sub(buf_len).max(1);
            if !has_word && word_len > avail {
                let mut rest = word;
                while !rest.is_empty() {
                    let take = width.saturating_sub(buf_len).max(1);
                    let split = rest.char_indices().nth(take).map_or(rest.len(), |(idx, _)| idx);
                    let Some((head, tail)) = rest.split_at_checked(split) else { break };
                    buf.push_str(head);
                    buf_len += head.chars().count();
                    rest = tail;
                    if !rest.is_empty() {
                        out.push(line(tone, std::mem::take(&mut buf)));
                        buf.push_str(cont_prefix);
                        buf_len = cont_len;
                    }
                }
                has_word = true;
            } else {
                buf.push_str(word);
                buf_len += word_len;
                has_word = true;
            }
        }
        out.push(line(tone, buf));
    }
}

#[cfg(test)]
mod tests;

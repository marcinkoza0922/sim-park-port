//! `park-tool ls`.

use std::io::Write;

use park_formats::spd::{Archive, ResourceType};

pub fn run(
    out: &mut impl Write,
    archive: &Archive,
    kind: Option<u32>,
    entries: bool,
) -> anyhow::Result<()> {
    writeln!(out, "{:<14} {:>6} {:>7} {:>10}", "type", "id", "entries", "bytes")?;
    for group in archive.groups().iter().filter(|g| kind.is_none_or(|k| g.kind == ResourceType(k)))
    {
        let filled = group.entries.iter().filter(|e| !e.is_empty()).count();
        let bytes: u64 = group.entries.iter().map(|e| u64::from(e.size())).sum();
        writeln!(
            out,
            "{:<14} {:>6} {:>7} {:>10}",
            group.kind.to_string(),
            group.id,
            format!("{filled}/{}", group.entries.len()),
            bytes
        )?;
        if entries {
            for (i, entry) in group.entries.iter().enumerate().filter(|(_, e)| !e.is_empty()) {
                writeln!(out, "  [{i:>3}] {:>8} bytes at {:#x}", entry.size(), entry.offset())?;
            }
        }
    }
    Ok(())
}

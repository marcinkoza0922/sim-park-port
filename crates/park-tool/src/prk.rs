//! `park-tool prk`: a saved park as text.

use std::io::Write;
use std::path::Path;

use park_formats::object_table::ObjectTable;
use park_formats::prk::{Individual, Level, Park, Species, Terrain};

use crate::source;

/// What to print besides the summary.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// The terrain as a character map.
    pub map: bool,
    /// Every population history ring, not just the weekly one.
    pub histories: bool,
}

const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

pub fn run(
    out: &mut impl Write,
    game_dir: Option<&Path>,
    file: &Path,
    options: Options,
) -> anyhow::Result<()> {
    let park = Park::open(file)?;
    // Names are a convenience: without game files, type numbers alone are printed.
    let table =
        source::open(game_dir, "main").ok().and_then(|a| ObjectTable::from_archive(&a).ok());
    let name = |kind: u32| -> String {
        let found = u16::try_from(kind).ok().and_then(|k| table.as_ref()?.get(k));
        match (kind, found) {
            (0, _) => "visitor".to_owned(),
            (_, Some(rec)) => rec.name.clone(),
            _ => "?".to_owned(),
        }
    };

    writeln!(out, "{}", file.display())?;
    write_summary(out, &park)?;
    write_terrain(out, &park)?;
    writeln!(
        out,
        "individuals: {} (state progress flags colour type name tile age health)",
        park.individuals.len()
    )?;
    for ind in &park.individuals {
        write_individual(out, ind, &name(u32::from(ind.kind)))?;
    }
    writeln!(out, "visitors: {}", park.visitors.len())?;
    for ind in &park.visitors {
        write_individual(out, ind, "visitor")?;
    }
    if !park.rizzo_records.is_empty() {
        writeln!(out, "rizzo records: {}", park.rizzo_records.len())?;
    }
    writeln!(out, "species: {}", park.species.len())?;
    for s in &park.species {
        write_species(out, s, &name(s.kind), options.histories)?;
    }
    writeln!(out, "emails: {}", park.emails.len())?;
    for e in &park.emails {
        let entry = e.entry().map_or_else(|| "?".to_owned(), |n| n.to_string());
        writeln!(out, "  {} (entry {entry})  {:<10} fields {:?}", e.message, e.date, e.fields)?;
    }
    let slots: Vec<String> = park
        .graph
        .slots
        .iter()
        .map(|&k| if k == 0 { "-".to_owned() } else { format!("{k} {}", name(k)) })
        .collect();
    writeln!(out, "graph slots: {}", slots.join(" | "))?;
    if options.map {
        write_map(out, &park)?;
    }
    Ok(())
}

fn write_summary(out: &mut impl Write, park: &Park) -> anyhow::Result<()> {
    let (s, m) = (&park.stat, &park.map);
    let chunks = park.chunks.len();
    writeln!(
        out,
        "form size {} ({chunks} chunks), INFO version {}",
        park.form_size, park.info.version
    )?;
    writeln!(out, "name: {}", m.name())?;
    let climate = m.climate().map_or("?", |c| c.name());
    let vegetation = match m.vegetation {
        1 => "green",
        2 => "autumn",
        3 => "winter",
        _ => "?",
    };
    writeln!(
        out,
        "climate: {} ({climate}), vegetation {} ({vegetation})",
        m.climate, m.vegetation
    )?;
    let difficulty = s.difficulty().map_or_else(|| "?".to_owned(), |d| format!("{d:?}"));
    writeln!(out, "difficulty: {} ({difficulty})", s.difficulty)?;
    let (year, month, week) = s.date();
    let month = MONTHS.get(usize::try_from(month).unwrap_or(0)).copied().unwrap_or("?");
    writeln!(
        out,
        "date: {month} '{year:02} week {week} (step {}), week phase {}, no disasters {}",
        s.step,
        s.week_phase,
        if s.no_disasters() { "on" } else { "off" }
    )?;
    let fahrenheit = i32::from(s.temperature) - 50;
    writeln!(out, "temperature: {} ({fahrenheit} F)", s.temperature)?;
    let class = s.ranger_class_name().unwrap_or("?");
    writeln!(out, "ranger class: {} ({class})", s.ranger_class)?;
    writeln!(out, "money: {}", s.money)?;
    let b = &s.budget;
    writeln!(
        out,
        "budget: last year {}, tax {}, park {}, eco {}; spent plants {}, animals {}, people {}",
        b.balance_last_year,
        b.tax_revenue,
        b.park_revenue,
        b.eco_awards,
        b.plants,
        b.animals,
        b.people_stuff
    )?;
    writeln!(out, "random state: {:#010x}", s.rng_state)?;
    Ok(())
}

fn write_terrain(out: &mut impl Write, park: &Park) -> anyhow::Result<()> {
    let m = &park.map;
    let (mut land, mut shallow, mut deep, mut moist_land, mut developed, mut occupied, mut bad) =
        (0, 0, 0, 0, 0, 0, 0);
    for (i, &b) in m.terrain.iter().enumerate() {
        let t = Terrain(b);
        match t.level() {
            Some(Level::Land) => {
                land += 1;
                moist_land += usize::from(t.moist());
                developed += usize::from(b & Terrain::DEVELOPED != 0);
                occupied += usize::from(b & Terrain::OCCUPIED != 0);
            }
            Some(Level::Shallow) => shallow += 1,
            Some(Level::Deep) => deep += 1,
            None => {}
        }
        if t.edge_mask().is_some() && t.edge_mask() != m.expected_edge_mask(i) {
            bad += 1;
        }
    }
    writeln!(
        out,
        "map: {} x {}: land {land} (moist {moist_land}, developed {developed}, occupied {occupied}), shallow {shallow}, deep {deep}; edge masks off the rule: {bad}",
        m.width, m.height
    )?;
    Ok(())
}

fn write_individual(out: &mut impl Write, ind: &Individual, name: &str) -> anyhow::Result<()> {
    writeln!(
        out,
        "  {:#04x} {:>2} {:#04x} {:>2}  {:>3} {:<20} ({:>3},{:>3}) {:>5} {:>4}",
        ind.state,
        ind.progress,
        ind.flags,
        ind.colour_set,
        ind.kind,
        name,
        ind.x,
        ind.y,
        ind.age,
        ind.health
    )?;
    Ok(())
}

fn write_species(out: &mut impl Write, s: &Species, name: &str, all: bool) -> anyhow::Result<()> {
    let weekly: Vec<String> = s.weekly().iter().map(u16::to_string).collect();
    let running: Vec<String> = s.running.iter().map(|&b| f32::from_bits(b).to_string()).collect();
    let week: Vec<String> = s.week.iter().map(u16::to_string).collect();
    writeln!(
        out,
        "  {:>3} {:<20} flags {:#04x} running [{}] week [{}] weeks {}",
        s.kind,
        name,
        s.flags,
        running.join(" "),
        week.join(" "),
        s.weeks
    )?;
    writeln!(out, "      weekly (oldest first): {}", weekly.join(" "))?;
    if all {
        for (i, h) in s.histories.iter().enumerate() {
            let samples: Vec<String> = h.samples.iter().map(u16::to_string).collect();
            writeln!(out, "      ring {i} position {}: {}", h.position, samples.join(" "))?;
        }
    }
    Ok(())
}

/// One character per tile, rows top to bottom: `.` land, `:` moist land, `~` shallow, `#` deep,
/// `=` developed land, `o` occupied land.
fn write_map(out: &mut impl Write, park: &Park) -> anyhow::Result<()> {
    let width = usize::from(park.map.width).max(1);
    for row in park.map.terrain.chunks(width) {
        let line: String = row
            .iter()
            .map(|&b| {
                let t = Terrain(b);
                match t.level() {
                    Some(Level::Land) if b & Terrain::OCCUPIED != 0 => 'o',
                    Some(Level::Land) if b & Terrain::DEVELOPED != 0 => '=',
                    Some(Level::Land) if t.moist() => ':',
                    Some(Level::Land) => '.',
                    Some(Level::Shallow) => '~',
                    Some(Level::Deep) => '#',
                    None => '?',
                }
            })
            .collect();
        writeln!(out, "{line}")?;
    }
    Ok(())
}

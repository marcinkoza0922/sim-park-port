//! `park-tool objects`: the object table, one row per record, or every field of one record.

use std::io::Write;

use anyhow::bail;
use park_formats::object_table::{Body, ObjectRecord, ObjectTable};
use park_formats::spd::Archive;

/// Output layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Table,
    Csv,
}

/// Columns: header, table width, and the value (`None` where the field doesn't exist).
type Column = (&'static str, usize, fn(&ObjectRecord) -> Option<String>);

const COLUMNS: &[Column] = &[
    ("id", 3, |r| Some(r.id.to_string())),
    ("kind", 4, |r| Some(r.kind.to_string())),
    ("category", 8, |r| Some(r.category.name().to_owned())),
    ("flies", 5, |r| Some(u8::from(r.flies()).to_string())),
    ("name", 20, |r| Some(r.name.clone())),
    ("terrain", 7, |r| Some(r.common.terrain_mask.to_string())),
    ("price", 5, |r| Some(r.common.price.to_string())),
    ("lifespan", 8, |r| Some(r.common.lifespan.to_string())),
    ("vigor", 5, |r| Some(r.common.vigor.to_string())),
    ("appetite", 8, |r| Some(r.common.appetite.to_string())),
    ("max_health", 10, |r| Some(r.common.max_health.to_string())),
    ("breeding", 8, |r| r.body.natural().map(|n| format!("{:#05x}", n.breeding_months))),
    ("alt_breed", 9, |r| r.body.natural().map(|n| n.alternate_breeding.to_string())),
    ("brood", 5, |r| r.body.natural().map(|n| n.brood_size.to_string())),
    ("offspring", 9, |r| r.body.natural().map(|n| n.offspring.to_string())),
    ("food_groups", 11, |r| r.body.natural().map(|n| format!("{:#06x}", n.food_groups))),
    ("cold", 4, |r| r.body.natural().map(|n| n.cold_limit.to_string())),
    ("rain", 4, |r| r.body.natural().map(|n| n.rainfall_classes.to_string())),
    ("disturb", 7, |r| r.body.natural().map(|n| n.disturbance.to_string())),
    ("attracts", 8, |r| r.body.natural().map(|n| n.attracts.to_string())),
    ("diet", 7, |r| r.body.animal().map(|a| format!("{:#07x}", a.diet))),
    ("growth_age", 10, |r| r.body.growth().map(|g| g.growth_age.to_string())),
    ("next_stage", 10, |r| r.body.growth().map(|g| g.next_stage.to_string())),
    ("footprint", 9, |r| r.body.structure().map(|s| s.footprint.to_string())),
    ("visitor", 7, |r| r.body.structure().map(|s| s.visitor_draw.to_string())),
    ("entrance", 8, |r| r.body.structure().map(|s| format!("{},{}", s.entrance.0, s.entrance.1))),
    ("unused", 6, |r| Some(unused(r))),
];

/// The never-read bytes, `/`-separated, for spotting non-zero values.
fn unused(r: &ObjectRecord) -> String {
    let mut parts = vec![r.common.unused_07.to_string()];
    match r.body {
        Body::Tree { growth, .. } => parts.push(growth.unused_37.to_string()),
        Body::Structure(s) => {
            parts.push(s.unused_14.to_string());
            parts.extend(s.unused_15.map(|b| b.to_string()));
        }
        Body::Plant(_) | Body::Animal(_) => {}
    }
    parts.join("/")
}

pub fn run(
    out: &mut impl Write,
    archive: &Archive,
    id: Option<u16>,
    format: Format,
) -> anyhow::Result<()> {
    let table = ObjectTable::from_archive(archive)?;
    let records: Vec<&ObjectRecord> = match id {
        Some(id) => match table.get(id) {
            Some(record) => vec![record],
            None => bail!("no object {id} (the table has 1 to {})", table.len()),
        },
        None => table.records().iter().collect(),
    };
    match (format, id) {
        (Format::Csv, _) => {
            let header: Vec<&str> = COLUMNS.iter().map(|c| c.0).collect();
            writeln!(out, "{}", header.join(","))?;
            for record in records {
                let row: Vec<String> =
                    COLUMNS.iter().map(|c| csv_field(&c.2(record).unwrap_or_default())).collect();
                writeln!(out, "{}", row.join(","))?;
            }
        }
        (Format::Table, Some(_)) => {
            for record in records {
                for (name, _, value) in COLUMNS {
                    if let Some(value) = value(record) {
                        writeln!(out, "{name:<12} {value}")?;
                    }
                }
            }
        }
        (Format::Table, None) => {
            let header: Vec<String> = COLUMNS.iter().map(|(n, w, _)| format!("{n:<w$}")).collect();
            writeln!(out, "{}", header.join(" ").trim_end())?;
            for record in records {
                let row: Vec<String> = COLUMNS
                    .iter()
                    .map(|(_, w, value)| format!("{:<w$}", value(record).unwrap_or_default()))
                    .collect();
                writeln!(out, "{}", row.join(" ").trim_end())?;
            }
        }
    }
    Ok(())
}

/// Quotes a CSV field when it holds a comma or a quote.
fn csv_field(value: &str) -> String {
    if value.contains([',', '"']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use park_formats::object_table::GROUP_ID;
    use park_formats::spd::{Builder, ResourceType};

    fn archive() -> Archive {
        let mut tent = vec![186, 0, 0, 0, 4];
        tent.extend_from_slice(b"Tent");
        tent.extend_from_slice(&[8, 1, 100, 0, 80, 20, 1, 0, 1, 10, 3, 1, 3, 0xFF, 0]);
        let mut records: Vec<Option<Vec<u8>>> = Vec::new();
        for id in 1..=185u8 {
            let mut r = tent.clone();
            r[0] = id;
            records.push(Some(r));
        }
        records.push(Some(tent));
        let mut builder = Builder::new();
        builder.group(ResourceType::OBJECT_TABLE, GROUP_ID, records);
        Archive::parse(builder.build()).unwrap()
    }

    fn output(id: Option<u16>, format: Format) -> String {
        let mut out = Vec::new();
        run(&mut out, &archive(), id, format).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn prints_tables_csv_and_single_records() {
        let table = output(None, Format::Table);
        assert_eq!(table.lines().count(), 187);
        assert!(table.lines().next().unwrap().starts_with("id  kind category flies name"));
        let csv = output(Some(186), Format::Csv);
        let mut lines = csv.lines();
        assert_eq!(lines.next().unwrap().split(',').count(), COLUMNS.len());
        let row = lines.next().unwrap();
        assert!(row.starts_with("186,0,people,0,Tent,1,100,5200,1,1,10,"), "{row}");
        assert!(row.ends_with(",3,1,\"3,-1\",0/0"), "{row}");
        let one = output(Some(186), Format::Table);
        assert!(one.contains("entrance     3,-1\n") && !one.contains("diet"), "{one}");
        let mut out = Vec::new();
        run(&mut out, &archive(), Some(300), Format::Table).unwrap_err();
    }
}

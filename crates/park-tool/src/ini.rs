//! `park-tool ini`: the parsed `SIMPARK.INI`, with where each path value points.

use std::io::Write;
use std::path::Path;

use anyhow::Context as _;
use park_formats::game_dir::GameDir;
use park_formats::ini::{self, Ini, WinPath};

pub fn run(
    out: &mut impl Write,
    game_dir: Option<&Path>,
    file: Option<&Path>,
) -> anyhow::Result<()> {
    let dir = GameDir::locate(game_dir)?;
    let path = match file {
        Some(file) => file.to_owned(),
        None => dir
            .resolve(ini::FILE_NAME)
            .with_context(|| format!("{} not found in {}", ini::FILE_NAME, dir.root().display()))?,
    };
    let parsed = Ini::open(&path)?;
    writeln!(out, "{}", path.display())?;
    write_ini(out, &parsed, &dir)
}

fn write_ini(out: &mut impl Write, parsed: &Ini, dir: &GameDir) -> anyhow::Result<()> {
    for section in parsed.sections() {
        writeln!(out, "[{section}]")?;
        for (key, value) in parsed.entries(section) {
            writeln!(out, "  {key} = {value}{}", describe_path(dir, value))?;
        }
    }
    Ok(())
}

/// For values that look like paths (they contain a separator): where they resolve.
fn describe_path(dir: &GameDir, value: &str) -> String {
    if !value.contains(['\\', '/']) {
        return String::new();
    }
    match (ini::classify(value), ini::resolve(dir, value)) {
        (_, Ok(found)) => format!("  -> {}", found.display()),
        (WinPath::Relative(_), Err(_)) => "  (not found)".to_owned(),
        (WinPath::Unresolvable(reason), Err(_)) => format!("  (unresolvable: {reason})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_sections_and_resolves_paths() {
        let root = std::env::temp_dir().join(format!("park-tool-ini-{}", std::process::id()));
        std::fs::create_dir_all(root.join("DATA")).unwrap();
        std::fs::write(root.join("DATA/SIMPARK.SPD"), b"").unwrap();
        let dir = GameDir::new(&root).unwrap();
        let parsed =
            Ini::parse("[spud]\nmain=.\\data\\simpark.spd\nx=.\\none\n[t]\npath=C:\\a\nn=1\n");
        let mut out = Vec::new();
        write_ini(&mut out, &parsed, &dir).unwrap();
        let text = String::from_utf8(out).unwrap();
        let expected = format!(
            "[spud]\n  main = .\\data\\simpark.spd  -> {}\n  x = .\\none  (not found)\n\
             [t]\n  path = C:\\a  (unresolvable: absolute path on a drive)\n  n = 1\n",
            root.join("DATA/SIMPARK.SPD").display()
        );
        assert_eq!(text, expected);
        std::fs::remove_dir_all(root).unwrap();
    }
}

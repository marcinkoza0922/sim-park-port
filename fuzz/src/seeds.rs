//! Synthetic seed inputs for every fuzz target.
//!
//! Every seed is built here from scratch (no bytes come from the player's game files). Each one
//! says whether the parser should accept it, so a seed that stops matching its parser is caught
//! by `gen_seeds` and the unit tests instead of silently weakening the corpus.
//!
//! Adding a target: write `seeds/<target>.rs` with `seeds()` and `accepts()`, then add one
//! line to [`TARGETS`].

pub mod anim_def;
pub mod bmp;
pub mod call_text;
pub mod dwd;
pub mod email;
pub mod encyclopedia;
pub mod ini;
pub mod object_table;
pub mod pe_cursor;
pub mod prk;
pub mod rizzo_script;
pub mod smacker;
pub mod spd;
pub mod sprite;

use std::io;
use std::path::Path;

/// Whether the parser is expected to accept a seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    Valid,
    Invalid,
}

/// One seed input.
#[derive(Debug, Clone)]
pub struct Seed {
    /// Short descriptive name; the file is written as `seed-<name>`.
    pub name: String,
    pub data: Vec<u8>,
    pub expect: Expect,
}

impl Seed {
    pub fn valid(name: impl Into<String>, data: Vec<u8>) -> Self {
        Self { name: name.into(), data, expect: Expect::Valid }
    }

    pub fn invalid(name: impl Into<String>, data: Vec<u8>) -> Self {
        Self { name: name.into(), data, expect: Expect::Invalid }
    }
}

/// Seed generator and acceptance check for one fuzz target.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    /// The fuzz target's name, as `cargo fuzz list` prints it.
    pub name: &'static str,
    pub seeds: fn() -> Vec<Seed>,
    /// Whether the target's parser accepts the input.
    pub accepts: fn(&[u8]) -> bool,
}

/// Every target with a seed generator. One line per target, sorted by name.
pub const TARGETS: &[Target] = &[
    Target { name: "anim_def", seeds: anim_def::seeds, accepts: anim_def::accepts },
    Target { name: "bmp", seeds: bmp::seeds, accepts: bmp::accepts },
    Target { name: "call_text", seeds: call_text::seeds, accepts: call_text::accepts },
    Target { name: "dwd", seeds: dwd::seeds, accepts: dwd::accepts },
    Target { name: "email", seeds: email::seeds, accepts: email::accepts },
    Target { name: "encyclopedia", seeds: encyclopedia::seeds, accepts: encyclopedia::accepts },
    Target { name: "ini", seeds: ini::seeds, accepts: ini::accepts },
    Target { name: "object_table", seeds: object_table::seeds, accepts: object_table::accepts },
    Target { name: "pe_cursor", seeds: pe_cursor::seeds, accepts: pe_cursor::accepts },
    Target { name: "prk", seeds: prk::seeds, accepts: prk::accepts },
    Target { name: "rizzo_script", seeds: rizzo_script::seeds, accepts: rizzo_script::accepts },
    Target { name: "smacker", seeds: smacker::seeds, accepts: smacker::accepts },
    Target { name: "spd", seeds: spd::seeds, accepts: spd::accepts },
    Target { name: "sprite", seeds: sprite::seeds, accepts: sprite::accepts },
];

pub fn target(name: &str) -> Option<&'static Target> {
    TARGETS.iter().find(|t| t.name == name)
}

impl Target {
    /// Seeds whose parse result disagrees with their [`Expect`], described one per line.
    pub fn mismatches(&self) -> Vec<String> {
        (self.seeds)()
            .iter()
            .filter(|seed| (self.accepts)(&seed.data) != (seed.expect == Expect::Valid))
            .map(|seed| {
                format!(
                    "{}: seed-{} ({} bytes) expected {:?}",
                    self.name,
                    seed.name,
                    seed.data.len(),
                    seed.expect
                )
            })
            .collect()
    }

    /// Writes the seeds into `dir` (created if missing) as `seed-<name>` files, replacing
    /// earlier versions. Other files (libFuzzer's own corpus additions) are left alone.
    pub fn write(&self, dir: &Path) -> io::Result<usize> {
        std::fs::create_dir_all(dir)?;
        let seeds = (self.seeds)();
        for seed in &seeds {
            std::fs::write(dir.join(format!("seed-{}", seed.name)), &seed.data)?;
        }
        Ok(seeds.len())
    }
}

/// Little-endian byte writer for building seeds.
#[derive(Debug, Default, Clone)]
pub struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }

    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn i16(&mut self, v: i16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn raw(&mut self, v: &[u8]) -> &mut Self {
        self.0.extend_from_slice(v);
        self
    }

    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }
}

/// Overwrites four bytes at `at` with `v` (little-endian); out-of-range writes are ignored.
pub fn put_u32(data: &mut [u8], at: usize, v: u32) {
    if let Some(slot) = data.get_mut(at..at + 4) {
        slot.copy_from_slice(&v.to_le_bytes());
    }
}

/// Converts a length to `u32`, saturating (seed sizes are far below 4 GiB).
pub fn len32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seed_matches_its_expectation() {
        let mismatches: Vec<String> = TARGETS.iter().flat_map(Target::mismatches).collect();
        assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
    }

    #[test]
    fn seed_names_are_unique_and_file_safe() {
        for target in TARGETS {
            let seeds = (target.seeds)();
            let mut names: Vec<&str> = seeds.iter().map(|s| s.name.as_str()).collect();
            assert!(
                names.iter().all(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')),
                "{}: {names:?}",
                target.name
            );
            names.sort_unstable();
            let before = names.len();
            names.dedup();
            assert_eq!(before, names.len(), "{}: duplicate seed names", target.name);
        }
    }

    #[test]
    fn targets_are_sorted() {
        assert!(TARGETS.windows(2).all(|w| w[0].name < w[1].name));
    }

    #[test]
    fn seeds_are_deterministic() {
        for target in TARGETS {
            let a: Vec<Vec<u8>> = (target.seeds)().into_iter().map(|s| s.data).collect();
            let b: Vec<Vec<u8>> = (target.seeds)().into_iter().map(|s| s.data).collect();
            assert_eq!(a, b, "{}", target.name);
        }
    }
}

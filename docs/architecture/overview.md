# Architecture overview

Current state: M1 (asset access) in progress. There is no game yet; the root `sim-park-port`
binary is a placeholder.

## Crates

| Crate | Kind | Purpose |
|---|---|---|
| `crates/park-formats` | library | Parsers for the original data: `.SPD` archives (`spd`, with a `Builder` for synthetic test data), sprites (`sprite`), palettes (`palette`), DiamondWare audio (`dwd`), Windows-1252 text (`text`), and finding the game files with case-insensitive lookup (`game_dir`). No dependencies beyond `thiserror`. |
| `crates/park-tool` | binary | Command-line inspection and extraction: `ls`, `extract` (PNG/WAV/UTF-8), `sheet` (a sprite group on one image), `wav`. |
| `crates/ref-driver` | binary + library | Observation tooling, not part of the port: sets up a reference install of the original game under Wine, runs it in a headless gamescope, sends clicks and keys (XTEST), takes screenshots (GetImage) and reads the date and money from them. See `docs/research/observations/README.md`. |
| `fuzz/` | cargo-fuzz project, outside the workspace | `spd`, `sprite`, `dwd` targets. Nightly only: `cd fuzz && cargo +nightly fuzz run <target>`. |

## Data flow

```
SIMPARK/ (player's files, git-ignored)
  └─ game_dir::GameDir ── resolves paths ignoring case
       └─ spd::Archive (whole file in memory, index validated up front)
            ├─ sprite::Sprite ──(palette::Palette)──> RGBA
            ├─ dwd::Dwd ──> signed 8-bit PCM
            └─ text::decode ──> String
```

All parsers take untrusted bytes and return `park_formats::Error` instead of panicking; the
workspace lints enforce it (no `unwrap`, indexing or `panic!` outside tests).

## Tests

- Unit tests use synthetic data (`spd::Builder`, hand-built sprites and DWD headers).
- `crates/park-formats/tests/game_data.rs` decodes every entry of the player's files when it can
  find them (`$SIMPARK_DIR` or `SIMPARK/` at the workspace root) and skips otherwise.

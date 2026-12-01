# SimPark Source Port (`sim-park-port`)

A clean-room source port of **SimPark** (Maxis, 1996) written in Rust.

This repository contains no original game code, art, sound, video, or text. You supply the
original SimPark game files; the port reads all assets from them and runs natively on modern
64-bit systems.

## Features

- **Full deterministic simulation** (`park-sim`): plants, trees with growth stages, animals and food
  webs, seasons and regional climates, park visitors, random events, hazards (fire, garbage,
  kudzu, aliens), and Rizzo's park evaluations.
- **Faithful 8-bit palette rendering** (`park-render`, `park-platform`): draws to an 8-bit indexed
  framebuffer presented via `wgpu` + `winit` with crisp integer or fill-window fit scaling,
  letterboxing, a **resizable park view** (D6) that expands the visible park area on larger
  windows, and an optional native-DPI `egui` overlay pass.
- **Complete PDA**: Identa-Species, checklist, Field Guide encyclopedia, email, budget, Park
  Information, Name That Song, and About/credits, plus PNG export for the park view and PDA
  printable pages (`Park > Print...` and PDA print buttons).
- **Rizzo**: Smacker video playback (`park-smacker`), mouth and gesture scripts, spoken voice
  reports, and microphone queries.
- **Audio and streaming music** (`park-audio`): deterministic fixed-point integer mixer for sound
  effects and Rizzo's voice, streamed looping `BACKGND.DWD` music via `cpal`, and independent
  effects/music bus volume controls.
- **Saved parks & certificates**: portable Save/Open picker supporting both versioned `.spk` saves
  and importing original `.PRK` saved parks, plus **Elk Ranger Certificate** PNG export.
- **Desktop polish**: native-DPI **Options › Settings…** window (`egui`), Arrow/WASD keyboard
  viewport scrolling, persistent `config.ini` settings, and original custom tool cursors decoded
  from `SIMPARK.EXE`.

## Quick Start

### 1. Supply the original game files

Copy or symlink your original SimPark installation directory to `SIMPARK/` at the repository root
(git-ignored), or point the port at it with `SIMPARK_DIR` or `--game-dir`. File lookup is
case-insensitive.

```text
SIMPARK/
├── SIMPARK.SPD
├── SOUNDZ.SPD
├── COMPUTER.SPD
├── RIZZO.SPD
├── BACKGND.DWD
├── SIMPARK.INI
├── SIMPARK.EXE     (optional: used for custom tool cursors)
└── ...             (Smacker .SMK videos, etc.)
```

### 2. Build and run

On Linux, install the ALSA development headers (`libasound2-dev` on Debian/Ubuntu,
`alsa-lib-devel` on Fedora) for live audio, or pass `--no-default-features` to build without
`cpal` sound output.

```sh
# Run from the workspace root (uses ./SIMPARK or $SIMPARK_DIR)
cargo run --release

# Or run the park-game crate directly with an explicit game directory
cargo run --release -p park-game -- --game-dir /path/to/SIMPARK

# Open a saved park (.spk or original .PRK) directly, skipping the intro
cargo run --release -- MyPark.spk
```

### Command-line flags

| Flag / Argument | Description |
|---|---|
| `[SAVED_PARK]` | Saved park (`.spk` or `.PRK`) to open immediately, skipping the start-up sequence |
| `--game-dir <DIR>` | Path to the original SimPark files (default: `$SIMPARK_DIR`, then `./SIMPARK`) |
| `--save-dir <DIR>` | Directory used by Save / Open dialogs (default: current working directory) |
| `--scale <N>` | Initial window size as a multiple of 640 × 480 (default: `2`) |
| `--scaling <integer\|fit>` | Presentation scaling mode: `integer` (sharp pixels, default) or `fit` (fill window) |
| `--fullscreen` | Launch in fullscreen mode |
| `--mute` | Disable live audio output |
| `--seed <N>` | Fixed RNG seed for the simulation (default: seeded from the clock) |
| `--config <PATH>` | Path to a custom `config.ini` file |
| `--no-config` | Disable reading and writing `config.ini` |
| `--script <FILE>` | Headless mode: execute an input script instead of opening a window |
| `--out <DIR>` | Headless mode: output directory for `shot` PNG frames (default: `.`) |
| `--trace` | Headless mode: print final screen name and played sounds |
| `--trace-every <MS>` | Headless mode: log shell time, date, money, events, and sounds every `MS` ms |

### Configuration (`config.ini`)

Settings changed in **Options › Settings…**, toggled in the Options menu (Sound Off, Background
Sounds Off, Rizzo Off), and startup preferences are persisted in `config.ini`. CLI flags override
values in the file.

- **Linux**: `$XDG_CONFIG_HOME/simpark/config.ini` (or `~/.config/simpark/config.ini`)
- **macOS**: `~/Library/Application Support/SimPark/config.ini`
- **Windows**: `%APPDATA%\SimPark\config.ini`

Supported keys: `game_dir`, `save_dir`, `scale`, `scaling` (`integer` or `fit`), `fullscreen`,
`sound_off`, `music_off`, `rizzo_off`, `resizable_park_view`, `wasd_scroll`, `effects_volume`
(`0`–`100`), `music_volume` (`0`–`100`).

## Workspace Tools

- **`park-viewer`**: interactive (and headless `--screenshot`) browser for `.SPD` archives,
  sprites, frame animations, palettes, and structured/raw text & object-table resources.
  ```sh
  cargo run -p park-viewer -- --game-dir /path/to/SIMPARK
  ```
- **`park-tool`**: command-line inspection and extraction utility (`ls`, `extract`, `sheet`,
  `wav`, `smk`, `text`, `objects`, `ini`, `prk`).
  ```sh
  cargo run -p park-tool -- ls
  cargo run -p park-tool -- text --check
  ```
- **`sim-harness`**: headless simulation runner with a line-based scripting language, state dumps,
  and deterministic replay/hash verification (`scripts/m4.sim`, `scripts/wave3.sim`,
  `scripts/long_run.sim`).
  ```sh
  cargo run -p sim-harness -- crates/sim-harness/scripts/m4.sim
  ```

## Development & Testing

The repository uses a pinned Rust toolchain ([`rust-toolchain.toml`](rust-toolchain.toml)) and
[`cargo-nextest`](https://nexte.st/) for running tests.

```sh
# Format check
cargo fmt --all -- --check

# Clippy across all targets and features (warnings are errors)
cargo qlint

# Unit and integration tests (pass SIMPARK_DIR to also run game-data sweeps)
SIMPARK_DIR=/path/to/SIMPARK cargo qtest
```

### Target platforms

Designed for modern 64-bit little-endian platforms: **Linux** (`x86_64`, `aarch64`), **Windows**
(`x86_64`, `aarch64`), **macOS** (`aarch64` / Apple Silicon), and **Android** (`aarch64`). All
portable crates are cross-checked across these targets in [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

### Documentation map

- [`docs/architecture/overview.md`](docs/architecture/overview.md) — crate structure, layering, and data flow
- [`docs/design/`](docs/design/) — project goals, constraints, roadmap, and per-subsystem design docs (`sim.md`, `renderer.md`, `game-shell.md`, `pda.md`, `audio.md`, `platform.md`, `video-decoding.md`)
- [`docs/formats/`](docs/formats/) — byte-level specifications of original file formats (`.SPD`, sprites, `.DWD`, `.SMK`, `.PRK`, `.INI`, object table, text resources, PE cursors)
- [`docs/research/`](docs/research/) — clean-room behaviour specifications and observation notes

## Licensing & Provenance

- **SimPark source port**: licensed under the **GNU General Public License v3.0 or later**
  ([`LICENSE`](LICENSE)).
- **`crates/park-smacker`**: licensed under the **GNU Lesser General Public License v2.1 or
  later** ([`crates/park-smacker/LICENSE`](crates/park-smacker/LICENSE)), a Rust port of FFmpeg
  8.1.3's Smacker demuxer and video decoder (see
  [`crates/park-smacker/PROVENANCE.md`](crates/park-smacker/PROVENANCE.md)).
- **Bundled fonts**: Liberation Sans in `crates/park-game/fonts/` is licensed under the **SIL
  Open Font License 1.1** ([`crates/park-game/fonts/LICENSE`](crates/park-game/fonts/LICENSE)).
- **Clean-room policy**: all game logic is implemented from plain-language specifications and data
  observation following our two-team clean-room process; see
  [`docs/design/goals-and-constraints.md#clean-room-policy`](docs/design/goals-and-constraints.md#clean-room-policy).

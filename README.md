# SimPark Source Port

A clean-room, open-source Rust port of **SimPark** (Maxis, 1996) that lets you play the classic
park-building and ecology game natively on modern **Linux**, **Windows**, **macOS**, and
**Android** — no Windows 95 VM, DOSBox, or Wine required.

> **Bring your own game files:** This project contains **no** original game code, sprites, sounds,
> music, video, or text. You need a copy of the original 1996 SimPark files; the port reads all
> game assets directly from them.

---

## Quick Start (Prebuilt Releases)

### 1. Download a release

Grab the archive for your platform from the
[**Releases**](https://github.com/marcinkoza0922/sim-park-port/releases) page:

| Platform | Architecture | Archive |
|---|---|---|
| **Linux** | x64 (`x86_64`) | `sim-park-port-<version>-linux-x86_64.tar.gz` |
| **Linux** | ARM64 (`aarch64`) | `sim-park-port-<version>-linux-aarch64.tar.gz` |
| **Windows** | x64 (`x86_64`) | `sim-park-port-<version>-windows-x86_64.zip` |
| **Windows** | ARM64 (`aarch64`) | `sim-park-port-<version>-windows-aarch64.zip` |
| **macOS** | Apple Silicon (`aarch64`) | `sim-park-port-<version>-macos-aarch64.tar.gz` |
| **Android** | ARM64 (`arm64-v8a`) | `sim-park-port-<version>-android-aarch64.apk` |

### 2. Add your original SimPark files

Extract the release archive, then copy (or symlink) your original SimPark installation folder as
`SIMPARK/` right next to the `sim-park-port` executable — or drop `sim-park-port` directly into
your existing SimPark folder. File lookup is case-insensitive.

```text
SIMPARK/
├── BACKGND.DWD
├── SIMPARK.INI
├── SIMPARK.EXE     (optional: enables original custom tool cursors)
└── DATA/
    ├── SIMPARK.SPD
    ├── SOUNDZ.SPD
    ├── COMPUTER.SPD
    ├── RIZZO.SPD
    └── *.SMK       (Smacker intro and Rizzo videos)
```

You can also point the game anywhere on disk with `--game-dir /path/to/SIMPARK` or the
`SIMPARK_DIR` environment variable.

### 3. Play!

Run `sim-park-port` (or `sim-park-port.exe` on Windows):

```sh
# Launch normally (auto-detects ./SIMPARK, $SIMPARK_DIR, or SIMPARK/ next to the binary)
./sim-park-port

# Point to a specific game directory
./sim-park-port --game-dir /path/to/SIMPARK

# Jump straight into a saved park (.spk or original 1996 .PRK)
./sim-park-port MyPark.spk
```

<details>
<summary><strong>Platform notes (macOS Gatekeeper &amp; Linux audio)</strong></summary>

- **macOS:** Release builds are not Apple-notarized. If macOS blocks launching the downloaded
  binary, remove the quarantine attribute once from Terminal:
  ```sh
  xattr -dr com.apple.quarantine ./sim-park-port
  ```
- **Linux:** Audio output uses ALSA (`libasound2`, installed by default on most desktop Linux
  distributions). Pass `--mute` if running on a headless system without audio.

</details>

---

## What's Included

- **Complete SimPark simulation** — plants, trees with multi-stage growth, animals and food webs,
  regional climates and seasons, park visitors, random events, hazards (fire, garbage, kudzu,
  aliens), and Rizzo's evaluations.
- **Faithful 8-bit visuals on modern displays** — renders to the original 8-bit indexed palette
  framebuffer via `wgpu` + `winit`, with crisp **integer** or **fit-to-window** scaling,
  fullscreen mode, original custom tool cursors decoded from `SIMPARK.EXE`, and an optional
  **resizable park view** that shows more of your park on larger monitors.
- **Full PDA & Rizzo** — Identa-Species, Species Checklist, Field Guide encyclopedia, Email,
  Budget, Park Information (Census & Population Graphs), Name That Song, Smacker video playback,
  spoken voice reports, and microphone queries.
- **Audio & streaming music** — fixed-point mixer for sound effects and Rizzo's voice, looping
  `BACKGND.DWD` background music, and separate effects/music volume sliders.
- **Saves & PNG exports** — built-in Save/Open picker supporting both modern `.spk` saves and
  importing original 1996 `.PRK` saved parks, plus PNG export for the park view
  (**Park › Print…**), PDA printable reports, and your **Elk Ranger Certificate**.
- **Modern quality-of-life touches** — native-DPI **Options › Settings…** menu (`egui`),
  **Arrow / WASD** viewport scrolling, **mouse-wheel scrolling** in PDA lists and the file picker,
  menu bar hover highlighting, and persistent `config.ini` preferences.

---

## Controls & Settings

- **Pan the park:** click/drag the minimap, edge-scroll, or use **Arrow keys** / **WASD** (WASD
  can be toggled in Settings).
- **Scroll lists:** use the scrollbar arrows, drag the scrollbar thumb, or spin the **mouse wheel**
  inside PDA lists (Identa-Species, Checklist, Email, Census, Population Graphs) and the Save/Open
  file picker.
- **Settings menu:** open **Options › Settings…** in the top menu bar to adjust scaling mode
  (`Integer` / `Fit`), fullscreen, resizable park view, WASD scrolling, and independent Effects /
  Music volume sliders.

Settings are saved automatically in `config.ini` (CLI flags override saved values for that run):

- **Linux:** `$XDG_CONFIG_HOME/simpark/config.ini` (default `~/.config/simpark/config.ini`)
- **macOS:** `~/Library/Application Support/SimPark/config.ini`
- **Windows:** `%APPDATA%\SimPark\config.ini`

Supported keys: `game_dir`, `save_dir`, `scale`, `scaling` (`integer` or `fit`), `fullscreen`,
`sound_off`, `music_off`, `rizzo_off`, `resizable_park_view`, `wasd_scroll`, `effects_volume`
(`0`–`100`), `music_volume` (`0`–`100`).

<details>
<summary><strong>Command-line flags</strong></summary>

| Flag / Argument | Description |
|---|---|
| `[SAVED_PARK]` | Saved park (`.spk` or `.PRK`) to open immediately, skipping the start-up sequence |
| `--game-dir <DIR>` | Path to the original SimPark files (default: `$SIMPARK_DIR`, `./SIMPARK`, or next to the binary) |
| `--save-dir <DIR>` | Directory used by Save / Open dialogs (default: current working directory) |
| `--scale <N>` | Initial window size as a multiple of 640 × 480 (default: `2`) |
| `--scaling <integer\|fit>` | Presentation scaling mode: `integer` (sharp pixels, default) or `fit` (fill window) |
| `--fullscreen` | Launch in fullscreen mode |
| `--touch` | Enable touch-friendly overlays and finger gestures (for testing Android UX on desktop) |
| `--mute` | Disable live audio output |
| `--seed <N>` | Fixed RNG seed for the simulation (default: seeded from the clock) |
| `--config <PATH>` | Path to a custom `config.ini` file |
| `--no-config` | Disable reading and writing `config.ini` |
| `--script <FILE>` | Headless mode: execute an input script instead of opening a window |
| `--out <DIR>` | Headless mode: output directory for `shot` PNG frames (default: `.`) |
| `--trace` | Headless mode: print final screen name and played sounds |
| `--trace-every <MS>` | Headless mode: log shell time, date, money, events, and sounds every `MS` ms |

</details>

---

## Building from Source

Requires the Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (installed
automatically by `rustup`). On Linux, install ALSA development headers (`libasound2-dev` on
Debian/Ubuntu, `alsa-lib-devel` on Fedora) for audio, or pass `--no-default-features` to build
without live sound output.

```sh
# Build and run in release mode
cargo run --release

# Or pass an explicit game directory
cargo run --release -- --game-dir /path/to/SIMPARK

# Preview touch-friendly menus and finger gestures on desktop
cargo run --release -- --touch
```

### Android (ARM64)

The Android port (`crates/park-android` + `android/`) uses landscape immersive fullscreen,
touch-friendly native-DPI menus (Settings, Save/Load, Game Menu, confirmations, Ranger Name
entry, and first-run data setup), 1-/2-finger isometric map panning, finger-scrollable PDA
lists and card strip, Back-button navigation, and automatic audio pause + `autosave.spk` on
suspend.

Requires the Android NDK (`ANDROID_NDK_HOME`), the `aarch64-linux-android` Rust target, and
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk):

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk
./android/build-apk.sh release
```

Install the resulting APK and copy your original `SIMPARK/` folder into
`/Android/data/io.github.simparkport/files/SIMPARK/` on the device (the app shows an
interactive setup screen with the exact path if the files aren't found on first launch).

### Workspace Tools & Testing

The repository also includes developer tools for inspecting game archives and running headless
simulation scripts:

- **`park-viewer`** — browse `.SPD` archives, sprites, animations, palettes, and structured text /
  object tables:
  ```sh
  cargo run -p park-viewer -- --game-dir /path/to/SIMPARK
  ```
- **`park-tool`** — CLI inspector and extractor (`ls`, `extract`, `sheet`, `wav`, `smk`, `text`,
  `objects`, `ini`, `prk`):
  ```sh
  cargo run -p park-tool -- ls
  ```
- **`sim-harness`** — headless simulation runner for deterministic scripted replays:
  ```sh
  cargo run -p sim-harness -- crates/sim-harness/scripts/m4.sim
  ```

Run the full check suite (uses [`cargo-nextest`](https://nexte.st/)):

```sh
cargo fmt --all -- --check
cargo qlint
SIMPARK_DIR=/path/to/SIMPARK cargo qtest
```

### Documentation

- [`docs/architecture/overview.md`](docs/architecture/overview.md) — crate structure, layering, and data flow
- [`docs/design/`](docs/design/) — project goals, constraints, roadmap, and per-subsystem design docs
- [`docs/formats/`](docs/formats/) — byte-level specifications of original file formats (`.SPD`, sprites, `.DWD`, `.SMK`, `.PRK`, `.INI`, object table, text resources, PE cursors)
- [`docs/research/`](docs/research/) — clean-room behaviour specifications and observation notes

---

## Licensing & Provenance

- **SimPark source port:** licensed under the **GNU General Public License v3.0 or later**
  ([`LICENSE`](LICENSE)).
- **`crates/park-smacker`:** licensed under the **GNU Lesser General Public License v2.1 or
  later** ([`crates/park-smacker/LICENSE`](crates/park-smacker/LICENSE)), a Rust port of FFmpeg
  8.1.3's Smacker demuxer and video decoder (see
  [`crates/park-smacker/PROVENANCE.md`](crates/park-smacker/PROVENANCE.md)).
- **Bundled fonts:** Liberation Sans in `crates/park-game/fonts/` is licensed under the **SIL Open
  Font License 1.1** ([`crates/park-game/fonts/LICENSE`](crates/park-game/fonts/LICENSE)).
- **Clean-room policy:** all game logic is implemented from plain-language specifications and data
  observation following our two-team clean-room process; see
  [`docs/design/goals-and-constraints.md#clean-room-policy`](docs/design/goals-and-constraints.md#clean-room-policy).

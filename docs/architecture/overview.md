# Architecture overview

Current state: milestones M0–M9 complete. The workspace root binary (`sim-park-port`) delegates
directly to `park_game::cli::run()`, launching SimPark windowed or headless (`--script`).
`park-game` implements the full game shell (start-up sequence, launch screens, resizable D6 park
view, PDA, Rizzo, portable Save/Open picker for `.spk` and original `.PRK`, Elk Ranger Certificate
PNG export, persistent `config.ini`, custom tool cursors, minimize and close-request veto) on top
of `park-platform`, `park-sim`, `park-render`, `park-audio`, `park-smacker`, `park-assets` and
`park-formats`. All portable port crates pass `cargo check` across Linux x64/arm64, Windows
x64/arm64, macOS arm64 and Android arm64, with CI in `.github/workflows/ci.yml`.

## Crates

| Crate | Kind | Purpose |
|---|---|---|
| `src/` (`sim-park-port`) | binary | Top-level workspace launcher delegating to `park_game::cli::run()` so `cargo run` starts SimPark. |
| `crates/park-formats` | library | Parsers for the original data: `.SPD` archives (`spd`, with a `Builder` for synthetic test data), sprites (`sprite`), palettes (`palette`), DiamondWare audio (`dwd`), Windows-1252 text (`text`), structured text resources (`anim_def`, `call_text`, `encyclopedia`, `email`, `rizzo_script`), 8-bit Windows bitmaps (`bmp`), PE `RT_GROUP_CURSOR` / `RT_CURSOR` resources (`pe_cursor`), saved parks (`prk`, `.PRK`: read and written back byte for byte), the object table (`object_table`), `SIMPARK.INI` with Windows paths mapped onto the game directory (`ini`), and finding the game files with case-insensitive lookup (`game_dir`). No dependencies beyond `thiserror`. |
| `crates/park-assets` | library | The game data loaded once (`GameData`): the four archives, the screen palette (master palette with the Windows system colours in 0–9 and 246–255), the object table, all animation definitions, decoded tool cursors from `SIMPARK.EXE` (`GameData::cursor`), and sprites (decoded on first use), sounds and other resources by **flat ID** across archives (`FlatIndex`). Shared by the game, the renderer and the tools. |
| `crates/park-sim` | library | The simulation, headless and deterministic: `Sim` (commands in, events out, 125 ms ticks, 40-tick weeks with R1's climate update, per-species phases and year-end), `ParkView` (terrain, fixed objects with footprints and use phases, creatures per tile with walking and turning state, calendar, money, O(1) live counts and per-tile lookups), `Tables` (what the sim takes from the game data). Rules: purchases and free units, placement for every category with footprints, entrances and path joins, the bulldozer, Net and Water tool, terrain changes, card availability and ratings, the arrival queue and the weekly arrival, cheats, random maps and the start origin, our own versioned `.spk` save format, and original `.PRK` import (`Sim::import_prk`, `Sim::open_prk`, `Sim::open_any`). Subsystems: `plants` (3A), `animals` (3B), `visitors` (3C), `events` (3D), `hazards` (3E), `rizzo` (3G). Design: [`../design/sim.md`](../design/sim.md). |
| `crates/sim-harness` | binary + library | Headless sim runs: a line-based script language (setup, `open` for `.PRK` / `.spk`, placement, bulldozer, cheats, the wave 3 commands, ticks, `until`, `dump`, `expect`), summary or full state dumps per tick or week, a recorded command log that replays a run and checks its state hash, the built-in M4 (`scripts/m4.sim`) and wave 3 (`scripts/wave3.sim`) scenarios with pinned hashes, and multi-decade (25+ year) determinism, save/load invariance and multi-climate stress tests (`scripts/long_run.sim`, `tests/long_run.rs`). Syntax in [`../design/sim.md`](../design/sim.md#sim-harness). |
| `crates/park-render` | library | The park renderer into the 8-bit framebuffer (`docs/design/renderer.md`): `ParkRenderer` paints a `ParkView` in the original's painter order (terrain, map edge, seasonal and dead looks, layer markers, paths and bridges, facilities and in-use overlays, creature strips, visitor colours), takes creature, in-use and fire frames from the sim's motion and use state (no clock of its own), picks pixel-exactly, draws the footprint outline and builds the overview image. `blit` and `Camera` are shared with the interface; `synthetic` and `demo` provide art and a showcase park for tests and tools. |
| `crates/park-smacker` | library, **LGPL-2.1-or-later** | Smacker video: a Rust port of FFmpeg 8.1.3's demuxer and video decoder, frame-exact with it. Frames come out as 8-bit indices plus the 256-colour palette. Provenance in its `PROVENANCE.md`; design in `docs/design/video-decoding.md`. |
| `crates/park-audio` | library | Audio runtime: a deterministic fixed-point mixer (voices with volume, loops, fades and a voice limit with stealing; effects and music buses), streamed looping music (`BACKGND.DWD`), `SoundBank` (sounds by game sound number), an offline renderer with WAV export, and cpal output behind the `cpal` feature. The game thread talks to the mixer through lock-free queues only. Design in `docs/design/audio.md`; `examples/play.rs` plays or renders any sound. |
| `crates/park-tool` | binary | Command-line inspection and extraction on `park-assets` and the raw archives: `ls`, `extract` (PNG in the screen palette, WAV, UTF-8; only type 4 is a palette), `sheet` (a sprite group by flat ID, from any archive, on one image), `wav`, `smk` (video frames to PNG), `text` (parsed text resources; `--check` parses them all), `objects` (the object table as a table or CSV), `ini` (the parsed INI and where its paths resolve). |
| `crates/park-platform` | library | Platform layer on winit + wgpu: the `Game` trait and `Config` (including `exit_on_close`), `Context` (custom RGBA8 cursors cached by ID, minimize, quit, pacing, window size, scale factor, display safe-area `Insets`, soft-keyboard requests), an 8-bit indexed `Framebuffer` and per-frame `Palette` presented by a shader (R8 index texture + palette texture), optional native-DPI `egui` overlay pass (`feature = "egui"`), integer and aspect-preserving fit scaling with letterboxing (`scaling`), input mapped to framebuffer pixels (`Event`, `Key`, `Event::ImeCommit`), frame pacing (`pacing`), the window lifecycle with surface recreation on suspend/resume (`window`, plus `run_android` and `PlatformBridge` on `target_os = "android"`), and a headless path (`headless`: offscreen GPU render to PNG, CPU reference in `convert`). Design: [`../design/platform.md`](../design/platform.md). |
| `crates/park-game` | binary + library | The game shell: start-up sequence (logo, Smacker intro videos with tap-to-skip, title), launch screens (main menu, name and difficulty, location, map choice) and the resizable D6 park view (tool and category columns, card strip with touch swipe paging, compass, date and money, park map window, menu bar, message boxes, portable Save/Open file picker for `.spk` and `.prk`, Elk Ranger Certificate & park/PDA PNG export, persistent `config.ini`, custom tool cursors, minimize and close-request veto, suspend audio pause & `autosave.spk`), native-DPI touch-friendly `egui` overlays (`settings_ui`, `touch_ui`: Save/Load picker, Game Menu sheet, floating HUD pills, modal confirmations, top-anchored Ranger Name editor, first-run Data Setup), multi-touch gesture routing (`touch`, `park/pan`: 1-/2-finger isometric map panning, finger-scrollable PDA lists, active-tool rings, long-press tooltips, DPI-aware park view sizing, `--touch` desktop test mode), the PDA (`pda`), and Rizzo (`rizzo`) as a screen state machine on `park-platform`'s `Game` trait. Fonts: bundled Liberation Sans (OFL). `--script` runs scripted input headless and writes frames. Design: [`../design/game-shell.md`](../design/game-shell.md), PDA: [`../design/pda.md`](../design/pda.md). |
| `crates/park-android` | cdylib + rlib | Android `NativeActivity` entry point (`android_main`), resolving internal/external app storage paths for `SIMPARK/`, saves, and `config.ini`, launching `park_game::touch_ui::BootstrapGame` on `park_platform::run_android`. Packaged by the Gradle project in `android/` (`MainActivity.java` configures landscape immersive fullscreen, display cutouts, and keep-screen-on). |
| `crates/park-viewer` | binary | Asset browser on `park-platform` and `park-assets`: archives, sprite groups and frames (by flat ID), animation playback, the screen palette (default), the master palette as stored and a grey ramp, a palette view; `--screenshot` renders one frame headless. |
| `crates/ref-driver` | binary + library | Observation tooling (Linux only, not part of the portable port): sets up a reference install of the original game under Wine, runs it in a headless gamescope, sends clicks, keys and interpolated drags (XTEST), moves the focus away and back (`_NET_ACTIVE_WINDOW`), takes screenshots and bursts (GetImage), reads the date and money and the park-map view origin from them; `sample` logs date and money every N s for long runs. The game's sound goes to a per-root null sink, its stream pinned there and watched by a guard process so it never reaches the speakers; `record` captures it to WAV, timed against `logs/actions.log`. Everything is per install root (`$SIMPARK_REF`), so two instances can run at once. See `docs/research/observations/README.md`. |
| `fuzz/` | cargo-fuzz project, outside the workspace | `spd`, `sprite`, `dwd`, `bmp`, `smacker`, `anim_def`, `call_text`, `email`, `encyclopedia`, `rizzo_script`, `object_table`, `ini`, `prk`, `pe_cursor` targets. Synthetic seed corpora for every target from `gen_seeds` (`src/seeds/`), and `fuzz_all` runs every target for a time budget. Nightly only; see `fuzz/README.md`. |

## Data flow

```
SIMPARK/ (player's files, git-ignored)
  └─ park_assets::GameData ── everything below, loaded once, flat IDs across archives
       ├─ park_sim::Tables ──> park_sim::Sim ── commands, ticks ──> ParkView
       └─ park_render::ParkRenderer ── ParkView + Camera ──> Framebuffer (park-platform)

Inside park-formats:
SIMPARK/
  └─ game_dir::GameDir ── resolves paths ignoring case
       └─ spd::Archive (whole file in memory, index validated up front)
            ├─ sprite::Sprite ──(palette::Palette)──> RGBA
            ├─ dwd::Dwd ──> signed 8-bit PCM
            └─ text::decode ──> String ──> anim_def, call_text, encyclopedia, email, rizzo_script
```

All parsers take untrusted bytes and return `park_formats::Error` instead of panicking; the
workspace lints enforce it (no `unwrap`, indexing or `panic!` outside tests).

## Tests

- Unit tests use synthetic data (`spd::Builder`, hand-built sprites and DWD headers).
- `crates/park-formats/tests/game_data.rs` decodes every entry of the player's files when it can
  find them (`$SIMPARK_DIR` or `SIMPARK/` at the workspace root) and skips otherwise;
  `tests/text_resources.rs` parses every structured text resource and checks their
  cross-references the same way.

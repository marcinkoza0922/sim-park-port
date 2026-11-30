# Architecture overview

Current state: M1 done, M2 crates done; wave 2 (M4, the first playable slice) is nearly done.
`park-game` is the game: start-up, the launch screens and the park view, on the simulation core
(`park-sim`) and the park renderer (`park-render`). The weekly ecology (plants, animals,
visitors), email, disasters, the PDA pages and Rizzo are wave 3, which plugs them into the
core contract 3S built (`docs/design/sim.md`, Wave 3 contract). The root `sim-park-port`
binary is a placeholder.

## Crates

| Crate | Kind | Purpose |
|---|---|---|
| `crates/park-formats` | library | Parsers for the original data: `.SPD` archives (`spd`, with a `Builder` for synthetic test data), sprites (`sprite`), palettes (`palette`), DiamondWare audio (`dwd`), Windows-1252 text (`text`), structured text resources (`anim_def`, `call_text`, `encyclopedia`, `email`, `rizzo_script`), 8-bit Windows bitmaps (`bmp`), saved parks (`prk`, `.PRK`: read and written back byte for byte), the object table (`object_table`), `SIMPARK.INI` with Windows paths mapped onto the game directory (`ini`), and finding the game files with case-insensitive lookup (`game_dir`). No dependencies beyond `thiserror`. |
| `crates/park-assets` | library | The game data loaded once (`GameData`): the four archives, the screen palette (master palette with the Windows system colours in 0–9 and 246–255), the object table, all animation definitions, and sprites (decoded on first use), sounds and other resources by **flat ID** across archives (`FlatIndex`). Shared by the game, the renderer and the tools. |
| `crates/park-sim` | library | The simulation, headless and deterministic: `Sim` (commands in, events out, 125 ms ticks, 40-tick weeks with R1's climate update, per-species phases and year-end), `ParkView` (terrain, fixed objects with footprints and use phases, creatures per tile with walking and turning state, calendar, money), `Tables` (what the sim takes from the game data). Rules: purchases and free units, placement for every category with footprints, entrances and path joins, the bulldozer, Net and Water tool, terrain changes, card availability and ratings, the arrival queue and the weekly arrival, cheats, random maps and the start origin, our own versioned save format. The wave 3 contract (3S): the tick order (creature tick, visitors, week, disaster roll, evaluation test), the session (clock, `Elapsed`, Rizzo, screen, view, *I*) kept across new and opened parks, the evaluation clock with the census, event sources and Rizzo's scheduler state, population histories, cause tallies, food marks, the mailbox, spawning and killing, live presence in the passes, and the `Subsystem` trait with every hook the wave 3 subsystems (plants, animals, visitors, hazards, events, Rizzo) fill in. Subsystems so far: `plants` (3A: health, growth, seeding, aging, dead plants, kudzu spread), `animals` (3B: walking and turning, foraging and feeding, fights, breeding, aging, the food census and pools, jumping fish; the microphone's `AnimalReport`), `visitors` (3C: arrivals, walking and paths, facilities in use, litter and Garbage, gazebo rentals and microphone remarks for 3D and 3G), `events` (3D: the census, the mail ratings and mail step, the mail commands' money, gifts and rentals, promotions, EMAIL; `park_sim::events` says which messages ask Yes/No), `hazards` (3E: the disaster roll, fire, the Garbage Dump and rats, kudzu's start, the alien pictures, HIALIENS, CATSNDOGS, SDI, PAVEME), `rizzo` (3G: the appearance scheduler and peeks, the Rizzo ratings, *Z* and *H*, line usage records, appearances with every draw made, the microphone report, RIZME). Design: [`../design/sim.md`](../design/sim.md). |
| `crates/sim-harness` | binary + library | Headless sim runs: a line-based script language (setup, placement, bulldozer, cheats, the wave 3 commands, ticks, `until`, `dump`, `expect`), summary or full state dumps per tick or week, a recorded command log that replays a run and checks its state hash, and the built-in M4 scenario (`scripts/m4.sim`) with a pinned hash. Syntax in [`../design/sim.md`](../design/sim.md#sim-harness). |
| `crates/park-render` | library | The park renderer into the 8-bit framebuffer (`docs/design/renderer.md`): `ParkRenderer` paints a `ParkView` in the original's painter order (terrain, map edge, seasonal and dead looks, layer markers, paths and bridges, facilities and in-use overlays, creature strips, visitor colours), takes creature, in-use and fire frames from the sim's motion and use state (no clock of its own), picks pixel-exactly, draws the footprint outline and builds the overview image. `blit` and `Camera` are shared with the interface; `synthetic` and `demo` provide art and a showcase park for tests and tools. |
| `crates/park-smacker` | library, **LGPL-2.1-or-later** | Smacker video: a Rust port of FFmpeg 8.1.3's demuxer and video decoder, frame-exact with it. Frames come out as 8-bit indices plus the 256-colour palette. Provenance in its `PROVENANCE.md`; design in `docs/design/video-decoding.md`. |
| `crates/park-audio` | library | Audio runtime: a deterministic fixed-point mixer (voices with volume, loops, fades and a voice limit with stealing; effects and music buses), streamed looping music (`BACKGND.DWD`), `SoundBank` (sounds by game sound number), an offline renderer with WAV export, and cpal output behind the `cpal` feature. The game thread talks to the mixer through lock-free queues only. Design in `docs/design/audio.md`; `examples/play.rs` plays or renders any sound. |
| `crates/park-tool` | binary | Command-line inspection and extraction on `park-assets` and the raw archives: `ls`, `extract` (PNG in the screen palette, WAV, UTF-8; only type 4 is a palette), `sheet` (a sprite group by flat ID, from any archive, on one image), `wav`, `smk` (video frames to PNG), `text` (parsed text resources; `--check` parses them all), `objects` (the object table as a table or CSV), `ini` (the parsed INI and where its paths resolve). |
| `crates/park-platform` | library | Platform layer on winit + wgpu: the `Game` trait and `Config`, an 8-bit indexed `Framebuffer` and per-frame `Palette` presented by a shader (R8 index texture + palette texture), integer scaling with letterboxing (`scaling`), input mapped to framebuffer pixels (`Event`, `Key`), frame pacing (`pacing`), the window lifecycle with surface recreation on suspend/resume (`window`), and a headless path (`headless`: offscreen GPU render to PNG, CPU reference in `convert`). Design: [`../design/platform.md`](../design/platform.md). |
| `crates/park-game` | binary + library | The game shell: start-up sequence (logo, Smacker intro videos, title), launch screens (main menu, name and difficulty, location, map choice) and the park view (tool and category columns, card strip, compass, date and money, park map window, menu bar, message boxes), the PDA (`pda`: its frame and every page, Identa-Species, checklist, field guide, email, budget, park information with its sub-pages, Name That Song, and the About box with the credits), Rizzo (`rizzo`: peek and appearance videos mapped onto the game palette, mouth and gesture scripts, the voice channel and microphone reports, dismissal and the clock stall) as a screen state machine on `park-platform`'s `Game` trait. Sends `park_sim::Command`s, ticks the sim every 125 ms, maps events to `park-audio` sounds, draws the park through `park-render`. Fonts: bundled Liberation Sans (OFL). `--script` runs scripted input headless and writes frames. Design: [`../design/game-shell.md`](../design/game-shell.md), PDA: [`../design/pda.md`](../design/pda.md). |
| `crates/park-viewer` | binary | Asset browser on `park-platform` and `park-assets`: archives, sprite groups and frames (by flat ID), animation playback, the screen palette (default), the master palette as stored and a grey ramp, a palette view; `--screenshot` renders one frame headless. |
| `crates/ref-driver` | binary + library | Observation tooling, not part of the port: sets up a reference install of the original game under Wine, runs it in a headless gamescope, sends clicks, keys and interpolated drags (XTEST), moves the focus away and back (`_NET_ACTIVE_WINDOW`), takes screenshots and bursts (GetImage), reads the date and money and the park-map view origin from them; `sample` logs date and money every N s for long runs. The game's sound goes to a per-root null sink, its stream pinned there and watched by a guard process so it never reaches the speakers; `record` captures it to WAV, timed against `logs/actions.log`. Everything is per install root (`$SIMPARK_REF`), so two instances can run at once. See `docs/research/observations/README.md`. |
| `fuzz/` | cargo-fuzz project, outside the workspace | `spd`, `sprite`, `dwd`, `bmp`, `smacker`, `anim_def`, `call_text`, `email`, `encyclopedia`, `rizzo_script`, `object_table`, `ini`, `prk` targets. Synthetic seed corpora for every target from `gen_seeds` (`src/seeds/`), and `fuzz_all` runs every target for a time budget. Nightly only; see `fuzz/README.md`. |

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

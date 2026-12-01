# Roadmap

What needs to be built, in what order, and how we'll know each piece works. Goals and
constraints, including the clean-room policy, are in
[`goals-and-constraints.md`](goals-and-constraints.md).

Sizes are relative effort: **S** about a day or two, **M** about a week, **L** several weeks,
**XL** months. They will be wrong; they're for ordering, not promises.

## Principles

1. **Tools before engine.** Every format gets a dumper or viewer before the game uses it. A
   format isn't done until a tool can show it and a test over the player's data opens every
   instance.
2. **Vertical slices.** Each milestone ends with something runnable on real data.
3. **The original is the oracle.** Behaviour questions are settled by observing the original
   game (patched for true colour, under Wine, windowed via `[Options] RunInWindow=1`), not by
   guessing.
4. **Headless, deterministic simulation.** The sim runs without a window, on a fixed tick with
   a seeded RNG and ordered collections, so it can be tested, replayed and diffed.
5. **Portable by default.** Platform code stays behind small `#[cfg]` modules (see `AGENTS.md`).

## Decisions needed

| # | Decision | Options | Recommendation |
|---|---|---|---|
| D1 | **Project licence** | — | ✅ **Decided: GPL-3.0-or-later** (2026-11-29). Allows porting LGPL references (D2). |
| D2 | **Smacker video** | — | ✅ **Decided: port FFmpeg's LGPL-2.1+ Smacker decoder to Rust** (2026-11-29), in its own crate licensed LGPL-2.1-or-later. The local `ffmpeg` is the bit-exact oracle. |
| D3 | **Window and presentation** | — | ✅ **Decided: winit + wgpu** (2026-11-29): one 8-bit framebuffer uploaded as a texture, palette applied in a shader. |
| D4 | **Audio output** | — | ✅ **Decided: cpal** (2026-11-29), with our own mixer (8-bit 22 kHz mono sources). |
| D5 | **Saved parks (`.PRK`)** | — | ✅ **Decided & Done** (2026-12-01): own versioned `.spk` format plus full original `.PRK` import (`Sim::open_any`), documented in `docs/formats/prk.md`. |
| D6 | **Window size** | — | ✅ **Decided & Done** (2026-12-01): 640×480 menus/launch screens, resizable park view up to 1920×1200 when the window allows (`park_view_size`). |
| D7 | **Default branch** | — | ✅ **Decided: `main`** (2026-11-29). |
| D8 | **Toolchain** | — | ✅ **Decided: pinned 1.100.1** in `rust-toolchain.toml`; bump deliberately. |
| D9 | **Interface fonts** | — | ✅ **Decided: bundle Liberation Sans** Regular and Bold (SIL Open Font License, licence file alongside) in `crates/park-game/fonts/` (2026-11-30), as metric-compatible stand-ins for the original's Arial. |

## Milestones

### M0 — Foundation ✅
Workspace, lint policy, `AGENTS.md`, clean-room policy and research log. Research task R0: a
true-colour patch for the original (kept outside the repo) so it can be observed under Wine.

### M1 — Asset access (S–M) ✅ (2026-11-30)
Done:
- `park-formats`: `.SPD` reader (with a `Builder` for synthetic archives), sprite decoder,
  palettes, `.DWD` reader, Windows-1252 text, game-directory discovery (`--game-dir`,
  `SIMPARK_DIR`, then `./SIMPARK`) with case-insensitive lookup.
- Specs: `docs/formats/spd.md`, `sprite.md`, `dwd.md`.
- `park-tool`: `ls`, `extract` (sprites as PNG, sounds as WAV, text as UTF-8, palettes as `.pal`
  plus a swatch PNG), `sheet`, `wav`.
- Tests over the player's data: every entry of all four archives decodes (2,319 sprites, 4
  palettes, 653 sounds, 628 texts) plus `BACKGND.DWD`.
- Fuzz targets for the `.SPD`, sprite and `.DWD` parsers (unseeded so far).

Done in wave 1:
- Text resource parsers for types 1, 2, 6, 7, 8 and 9, plus `park-tool text`
  (`docs/formats/text-resources.md`).
- The object table (type 3) and `SIMPARK.INI`, plus `park-tool objects` and `park-tool ini`
  (`docs/formats/object-table.md`, `ini.md`).
- An 8-bit BMP reader for `SIMPARK.SMK`, the ranger certificate.

Remaining:
- ~~Palette selection~~: settled 2026-11-29. The master palette is stored BGR
  (`docs/formats/sprite.md#palettes`).
- ~~Fuzz seed corpora~~: done 2026-11-29 (`fuzz/README.md`).
- ~~Exit: `park-tool` writes all sprites with correct colours.~~ Done 2026-11-30 (wave 2,
  2E): the tools use `park-assets`'s screen palette with the system colours, and the three
  768-byte sprites in groups 38251, 38351 and 38401 are drawn as sprites.

### M2 — Video, window, audio (M) ✅ (2026-11-30, waves 1–2)
- `park-smacker` crate (LGPL-2.1-or-later, with `PROVENANCE.md`): Smacker decoder ported
  from FFmpeg, checked frame-by-frame against `ffmpeg`.
- Platform layer on winit + wgpu and cpal: window, 8-bit framebuffer to screen with integer
  scaling, palette changes, mouse input, audio device and mixer.
- Exit: the logo sequence plays with sound, then the main-menu background is shown.

### M3 — Research ✅ (2026-11-30, waves 1–3)
Research-role subagents, one subsystem each, producing reviewed behaviour specs in
`docs/research/behaviour/`: R1–R13 (clock and money, park rendering, interface, objects,
plants, animals, visitors, events, hazards, Rizzo, PDA screens, and follow-up clarifications),
plus observation runs in `docs/research/observations/`.

### M4 — Park view slice (L) ✅ (2026-11-30, wave 2)
Terrain and climate selection, isometric park renderer and map view, placing objects with
costs, a headless sim skeleton (fixed tick, seeded RNG) with the clock from spec 1.
Exit: start a new park, plant trees, watch the months pass.

### M5 — Simulation (XL) ✅ (2026-11-30, wave 3)
Plants (3A), animals (3B), visitors (3C), email and promotions (3D), disasters and cheats (3E),
Rizzo scheduler (3G), and combined 5-year (`wave3.sim`) plus 25-year (`long_run.sim`, 4D)
headless harness tests verifying determinism, invariants, and save/load invariance.

### M6 — Interface and PDA (L) ✅ (2026-11-30, waves 3–4)
All screens and controls from specs R3 & R11, including every PDA page (Identa-Species,
checklist, field guide, email, budget, park information and population graphs, Name That Song,
About box), portable Save/Open file picker, persistent `config.ini`, D6 resizable park view,
and PDA scrollbar thumb dragging (4C).

### M7 — Rizzo, sound and polish (M) ✅ (2026-12-01, waves 3–4)
Rizzo's animation, peeks, appearances, mouth/gesture scripts and voice channel (3G), full
sound effects and music loops, Elk Ranger Certificate PNG export (4C), and custom tool cursors
from `SIMPARK.EXE`, Park › Minimize, and window close-request veto (4B + 4D).

### M8 — Saved parks (M) ✅ (2026-12-01, wave 4)
Versioned `.spk` save format plus full original `.PRK` parser (`park-formats::prk`), importer
(`park-sim`: `Sim::open_any` / `open_prk` / `import_prk`), `sim-harness open` command, and
`park-game` file picker + CLI loading (4A + 4C + 4D), plus multi-decade (25+ year) determinism
and save/load invariance tests (`sim-harness/tests/long_run.rs`).

### M9 — Other platforms (M) ✅ (2026-12-01, wave 4)
All portable port crates (`park-formats`, `park-assets`, `park-sim`, `park-render`,
`park-smacker`, `park-audio`, `park-platform`, `park-game`, `park-tool`, `park-viewer`,
`sim-harness`, `sim-park-port`) pass `cargo check` for Linux x64/arm64, Windows x64/arm64,
macOS arm64 and Android arm64 (with `park_platform::run_android`), wired into
`.github/workflows/ci.yml`.

## First steps

1. ~~Settle D1–D4.~~ Done 2026-11-29.
2. ~~Add `park-formats` and `park-tool`.~~ Done 2026-11-29.
3. ~~Write `docs/formats/spd.md` and `sprite.md` and the matching parsers.~~ Done 2026-11-29;
   the rest of M1 is listed above.
4. ~~Run wave 1 of [`parallel-work.md`](parallel-work.md).~~ Done 2026-11-30: all of
   1A–1F and O1 merged; R1–R4 specs reviewed, reconciled with each other and committed.
5. ~~Wave 2 (M4)~~: done 2026-11-30 ([`parallel-work.md`](parallel-work.md#wave-2-the-first-playable-slice-m4)).
   `park-game` starts a park, scrolls, places and bulldozes, and runs the calendar and money
   against the reference game; R5–R11 specs are reviewed and committed.
6. ~~Wave 3 (M5–M7)~~: done 2026-11-30 (3S, 3A–3H): all simulation subsystems, PDA, Rizzo,
   and combined `wave3.sim` scenario merged and passing.
7. ~~Wave 4 (M8–M9)~~: done 2026-12-01 (4A–4D): `.PRK` import, PE cursors / platform hooks /
   Android entry, certificate export / file picker / `config.ini` / D6 park view, 25-year
   determinism and save/load tests, cross-platform checks on all 6 targets, and CI workflow.

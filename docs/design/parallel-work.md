# Parallel work plan

How the [roadmap](roadmap.md) splits into tasks that subagents can run at the same time without
stepping on each other. Each task has an ID; the coordinator launches, reviews and merges them.

## Ground rules for every parallel task

- **Isolation**: each implementation task runs in its own git worktree on a branch named
  `wave<N>/<task>` and ends with commits on that branch. The coordinator merges into `main` one
  branch at a time.
- **File ownership**: a task only creates or edits the files listed as its own. Shared files
  get small additive edits only:
  - `crates/park-formats/src/lib.rs`: one `pub mod …;` line per module
  - `[workspace.dependencies]` in `Cargo.toml`: add entries, never change existing ones
  - `docs/formats/README.md`: the task's own rows
  - `crates/park-tool/src/main.rs`: one subcommand variant and one dispatch arm
  - `Cargo.lock`: regenerated when merging

  Anything beyond that is flagged in the hand-off instead of done.
- **Game data**: worktrees don't contain the git-ignored `SIMPARK/`. Every brief exports
  `SIMPARK_DIR=/home/marcink/Repos/sim-park-port/SIMPARK`. No game bytes or anything derived
  from them (extracted images, sounds, text dumps) gets committed.
- **Clean room** ([policy](goals-and-constraints.md#clean-room-policy)): every brief states a
  role. Implementation tasks learn formats from the data files and behaviour from reviewed specs
  and observation only. Research tasks never touch the repo except their spec and log row.
- **Done means**: `cargo qlint` and `cargo qtest` pass; unit tests on synthetic data; a test over
  the player's files that opens every instance of the format (skipped without game data); a
  spec in `docs/formats/` for every format; a design note in `docs/design/` for non-obvious
  choices; `AGENTS.md` rules (500-line files, `#[expect]` not `#[allow]`).
- **Parsers carry their fuzz updates**: a task that adds or changes a parser adds or updates its
  target in `fuzz/` and checks it with `cargo +nightly check --manifest-path fuzz/Cargo.toml`.
- **One build directory per worktree**: never share `CARGO_TARGET_DIR` between worktrees.
- **Desktop-bound tasks run one at a time**: anything that runs the original game under Wine
  (observation tasks, saved-park captures) opens windows on the player's desktop. Never run two
  at once, and never alongside a task that takes screenshots.
- **Scratch hygiene**: extracted files go in the task's scratch directory and are deleted once
  inspected.
- **Hand-off**: what's done, what's unknown, which shared files were touched, follow-ups.

## Task kinds

| Kind | Role | Runs where | Output |
|---|---|---|---|
| Implementation | implementation | own worktree | code, format specs, design notes |
| Observation (O) | either | main checkout, uses the desktop | `docs/research/observations/`, format specs for files the original writes |
| Research (R) | research | `~/simpark-research/<subsystem>/`, own Ghidra project | `docs/research/behaviour/<subsystem>.md` + log row |
| Spec review | implementation | fresh session that reads only the spec | approve, or return for rewriting |

Research tasks each import `SIMPARK.EXE` into their own Ghidra project (projects can't be
opened by two processes at once). Run at most four at a time: Ghidra is memory-hungry.

## Critical path

```
R1 clock ─┐
R2 render ┼─ reviews ─> 2A sim core ─┐
R3 UI ────┤             2B renderer ─┼─> wave 3: simulation subsystems, PDA, Rizzo ─> wave 4
R4 objects┘             2C game shell┘
1C video, 1D platform, 1E audio, 1A text ──────┘
```

Behaviour specs gate everything from M4 on, so research starts in wave 1 alongside the
remaining format and platform work, and research for wave 3 starts in wave 2.

## Wave 1: finish asset access, build the platform, start research

**Status: done 2026-11-30.** Every task is merged, and R1–R4 are reviewed and committed.
Lessons for the next waves:
- After a spec review, put cross-spec contradictions back to the research agents, letting
  one agent fix whichever spec is wrong, then re-review only the diff.
- Worktree agents should keep `Cargo.lock` changes out of rebases. The permission check
  blocks discarding them, which left the 1A rebase half-done.
- Keep `/tmp` usage low: it is a shared 7.7 GB tmpfs.

Follow-ups carried into wave 2:
- The R3 PDA inner screens need a short research task before 3F. The O1 screen tour helps.
- The questions still open in `interface.md` and `park-rendering.md`.
- Fuzz seeds for `bmp` and `smacker`.
- Stop treating the three 768-byte sprites as palettes in `park-tool` and `park-viewer`.
- Substitute the system colours for palette entries 0–9 and 246–255.
- O1 timed a game month at about 15–40 s, while R1 says 20 s. Check this with a timed
  `ref-driver` run.

Depends only on what's merged (M1 so far). Batch suggestion at the end.

### Implementation

| ID | Task | Roadmap | Owns | Size |
|---|---|---|---|---|
| **1A** | **Text resources.** Parsers and spec for animation definitions (type 1: `Animal`/`Building`, `BaseID`, `Speed`, `Toward`/`Away`/`Loop`/`Turn` frame ranges, `EntryTile`, …), encyclopedia pages (type 6: `*`-separated sections), email (type 7), Rizzo scripts (types 8, 9: token streams), call text and credits (type 2). `park-tool text` subcommand. | M1 | `park-formats/src/{anim_def,encyclopedia,email,rizzo_script,call_text}*`, `docs/formats/text-resources.md` | S–M |
| **1B** | **Object table and INI.** Record layout of the type-3 table (207 records: name, numeric fields) from the data alone, cross-referenced with encyclopedia names and sprite group IDs; meanings that the data can't show are listed as questions for R4. `SIMPARK.INI` reader (sections, keys, Windows paths). `park-tool objects`. | M1 | `park-formats/src/{object_table,ini}*`, `docs/formats/{object-table,ini}.md` | M |
| **1C** | **Video.** New crate `park-smacker` (LGPL-2.1-or-later, `PROVENANCE.md`): Rust port of FFmpeg's Smacker demuxer and video decoder, frame-exact against the local `ffmpeg` on all 19 `.SMK` files (none has audio tracks). A Windows BMP reader for `SIMPARK.SMK` (8-bit only) in `park-formats`. `park-tool smk` (frames to PNG). | M2 | `crates/park-smacker/`, `park-formats/src/bmp*`, `docs/formats/bmp.md`, `docs/design/video-decoding.md` | M–L |
| **1D** | **Platform and viewer.** New crate `park-platform` (winit + wgpu): window lifecycle, an 8-bit indexed 640×480 framebuffer uploaded as a texture with the palette applied in a shader, integer scaling with letterboxing, mouse input mapped to logical coordinates, palette updates per frame, and a **headless screenshot mode** so agents can check output without a display. New binary `park-viewer`: browse archives, sprite groups and frames, play frame sequences, show palettes. | M2 | `crates/park-platform/`, `crates/park-viewer/`, `docs/design/platform.md` | L |
| **1E** | **Audio runtime.** New crate `park-audio`: cpal output behind a cargo feature (so cross-target `cargo check` stays free of system libraries), a mixer for signed 8-bit 22,050 Hz sources (volume, looping, stop, voice limit), streamed music (`BACKGND.DWD`). An example that plays any archive sound. | M2 | `crates/park-audio/`, `docs/design/audio.md` | M |
| **1F** | **Fuzz seeds and smoke runs.** Synthetic seed corpora for every target, generated from `spd::Builder` and small hand-built sprites and DWD files (a `gen_seeds` binary); a `fuzz_all` binary that runs each target for a time budget. | M1 | `fuzz/` | S |

### Observation (desktop: one at a time)

| ID | Task | Output | Size |
|---|---|---|---|
| **O1** | **Reference install and driver.** A patched, windowed copy of the game at `~/simpark-reference/` (built with the R0 patcher), and a way for agents to drive it under Wine: send clicks and keys, take window screenshots, read the game's clock and money from the screen. Only MSVC Windows targets are installed (no mingw), so the helper's toolchain is part of the task. Documented in `docs/research/observations/README.md`. Then a first **screen tour**: every reachable screen, described, with where each control sits. | `docs/research/observations/{README,screen-tour}.md`; tools under `crates/ref-driver/` if written in Rust | M |

### Research (at most four at once)

| ID | Subsystem | Spec | Feeds | Size |
|---|---|---|---|---|
| **R1** | **Clock and money**: tick rate, game speeds and pause, calendar and seasons, the budget (starting money by setup choices, income and expenses, when each is applied). | `clock-and-money.md` | 2A | M |
| **R2** | **Park view rendering**: the isometric grid (tile size, map size, coordinates), terrain types and climates from the setup screens, how sprites are positioned (hotspot use) and ordered, scrolling and the map view, and every runtime palette change (seasons, colour cycling, fades). Settles the colour question in `docs/formats/sprite.md`. | `park-rendering.md` | 2B, O2 | M–L |
| **R3** | **Interface flow and layout**: main menu, new-park setup screens, park-view controls (tool buttons, card strip, map, date and money display), cursor modes, the PDA's screens and navigation. Positions, states and what each control does. | `interface.md` | 2C, 3F | L |
| **R4** | **Objects and placement**: what each object-table field means (answering 1B's questions), placement rules (terrain, spacing, paths), costs and refunds, bulldozing, which sprite group and animation definition an object uses. | `objects.md` | 2A, 2B | M |

Each spec gets a **spec review** (fresh implementation-role session) before it's merged.

### Merge order

1F first (fuzz seeds help every parser task), then 1A, 1B (they share `park-tool` and
`lib.rs`; conflicts are mechanical), then 1C, 1D, 1E in any order. Specs merge after review.

## Wave 2: the first playable slice (M4)

Starts once wave 1 is merged and R1–R4 are approved. Before launching, the coordinator commits
a **contract**: skeleton crates `park-sim` and `park-render` with the public types the three
tasks share (park grid, objects, commands from the interface to the sim, the view of the sim
the renderer reads), so 2A–2C can proceed in parallel against it.

### Implementation

| ID | Task | Specs and inputs | Owns | Size |
|---|---|---|---|---|
| **2A** | **Simulation core.** `park-sim`: deterministic fixed-tick simulation (seeded RNG, ordered collections), park grid and terrain, placing and removing objects with costs, clock, calendar, seasons and money; our own save format. **`sim-harness`** binary: run headless with scripted commands, dump state per tick, record and replay. | R1, R4, 1B | `crates/park-sim/`, `crates/sim-harness/`, `docs/design/sim.md` | L |
| **2B** | **Park renderer.** `park-render` on `park-platform`: isometric terrain and objects with correct draw order, animation from 1A's definitions, scrolling, the map view, runtime palette changes. | R2, 1A, 1D | `crates/park-render/`, `docs/design/renderer.md` | L |
| **2C** | **Game shell.** `park-game` binary: intro video and logo, main menu, new-park setup, park view with tool buttons, card strip and date/money display, wired to 2A and 2B; sound effects and music through 1E. | R3, 1C, 1D, 1E | `crates/park-game/`, `docs/design/game-shell.md` | L |
| **2D** | **Saved parks.** The `.PRK` format, learned from saves made in the reference install with controlled differences (one tree added, a month passed, …); parser, spec, `park-tool prk`. Desktop-bound. | O1 | `park-formats/src/prk*`, `docs/formats/prk.md` | M |

### Observation

| ID | Task | Output | Size |
|---|---|---|---|
| **O2** | **Colour check**: screen colours of known sprites across seasons and screens, compared with `park-tool` output; confirms or corrects R2's palette rules. | observations + `docs/formats/sprite.md` update | S–M |

### Research (for wave 3; at most four at once)

| ID | Subsystem | Spec | Size |
|---|---|---|---|
| **R5** | **Plants**: growth stages, aging and death, health and what affects it, seasonal looks, spreading | `plants.md` | M–L |
| **R6** | **Animals**: arrival and leaving, attraction to plants and habitats, populations, movement, interactions | `animals.md` | L |
| **R7** | **Visitors, buildings and income**: arrival, fees, rides and concessions, happiness, paths, litter | `visitors.md` | L |
| **R8** | **Email, events and promotions**: what triggers each message, choices and consequences, ranger levels and the certificate | `events.md` | M |
| **R9** | **Hazards and specials**: fire, aliens, other special events | `hazards.md` | M |
| **R10** | **Rizzo**: when he appears, how scripts drive head and body videos, voice lines, hints | `rizzo.md` | M |

## Wave 3: simulation and interface (M5–M7)

Each simulation subsystem owns its own module directory in `park-sim` and registers through
one line in the sim's subsystem list; they run in parallel against 2A's core.

| ID | Task | Specs | Owns | Size |
|---|---|---|---|---|
| **3A** | Plants | R5 | `park-sim/src/plants*` | L |
| **3B** | Animals | R6 | `park-sim/src/animals*` | L |
| **3C** | Visitors, buildings, income | R7 | `park-sim/src/visitors*` | L |
| **3D** | Email, events, promotions | R8, 1A | `park-sim/src/events*` | M |
| **3E** | Hazards and specials | R9 | `park-sim/src/hazards*` | M |
| **3F** | PDA screens: encyclopedia, email, checklist, species identifier, money | R3, 1A | `park-game/src/pda*` | L |
| **3G** | Rizzo: videos, lip-sync scripts, voice | R10, 1A, 1C | `park-game/src/rizzo*` | M |
| **O3** | Behaviour comparison: scripted scenarios in the reference install vs `sim-harness` dumps, for each subsystem as it lands (desktop-bound) | all | `docs/research/observations/` | M, ongoing |

## Wave 4: completeness and other platforms (M8–M9)

`.PRK` import into the game, the ranger certificate as an image export, options and settings,
long-run determinism and fidelity tests, then Windows, macOS and Android builds with CI
cross-checks (once the repository has a remote).

## Batch suggestion for wave 1

Eleven tasks are too many to run at once and review well. Start the long poles and the research
first, then fill freed slots:

1. **Batch 1**: R1, R2, R3, R4 (research), O1 (desktop), 1C, 1D (longest implementation).
2. **Batch 2** as slots free: 1A, 1B, 1E, 1F, then the four spec reviews as specs arrive.

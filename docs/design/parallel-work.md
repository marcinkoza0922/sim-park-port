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
- **The reference game runs headless**:
  - Since O1, the original runs through `ref-driver` inside a headless gamescope, not on the
    player's desktop (`docs/research/observations/README.md`).
  - Each task that runs it uses its own install root (`SIMPARK_REF`).
  - The instance limit is set per wave.
  - Tasks never open visible windows; they check their output through headless modes.
  - If gamescope or the GPU stops working, tasks stop and report it. They never try another
    compositor or display server as a workaround: those share the player's desktop
    configuration (O3c's `kwin_wayland --virtual` test wrote into `~/.config/kwinrc`).
- **Scratch hygiene**: extracted files go in the task's scratch directory and are deleted once
  inspected.
- **Hand-off**: what's done, what's unknown, which shared files were touched, follow-ups.

## Task kinds

| Kind | Role | Runs where | Output |
|---|---|---|---|
| Implementation | implementation | own worktree | code, format specs, design notes |
| Observation (O) | either | own worktree if it writes code, else main checkout; own `SIMPARK_REF` | `docs/research/observations/`, format specs for files the original writes |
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

**Status: done 2026-11-30.** Step 0, 2A–2E and three tasks added during the wave are
merged:
- 2F brought the merged sim and renderer in line with R5–R7;
- 2G added `ref-driver` sound hygiene, `record`, interpolated `drag`, `burst`, focus and
  `origin`;
- 2H fixed the four differences O3a found;
- 2I applied R12's answers (card sort quirk, hint counter, row-wrap masks, session-only
  MERRYMERRY and free units, off-map strips, music, the clock stopping when the window is
  inactive).

R5–R11 are reviewed and committed, O2 and O3a (the M4 side-by-side, a task added for the
done condition) are written up, and the M4 scenario runs in `park-game` and in `sim-harness`
(hash `0x083f_443a_60b9_eabc` after 2I). R12 answered the wave's questions from implementation in place
(reviewed), and 2I brought the code in line with those answers.

Lessons for the next waves:
- **Concurrent spec edits work if each task marks its hunks.**
  - Several research tasks corrected the same shared specs at once. Requiring the Edit tool
    (never whole-file rewrites) and a "(corrected …, cross-check with R*n*)" marker on every
    hunk let the coordinator commit one task's reviewed hunks and leave the others'.
  - Filter `git diff -U0` by marker and apply with `git apply --cached --unidiff-zero`.
- **Contradictions go to one owner.** When two drafts contradicted each other (pause and tick
  order between R6 and R7, the identification counter between R8 and R11), one task got both
  sides and fixed whichever spec was wrong.
- **Re-reviews go back to the same reviewer** with the fix list, and only check the diff.
- **A side-by-side run of the slice is worth its cost.** O3a found four real bugs that unit
  tests and per-screen comparisons had missed (one of them a week-late season change).
  Plan one per wave.
- **Every observation task should also measure what it doesn't look for.** O3a listed only
  bottom-edge Rizzo peeks, which briefly looked like a spec contradiction.
- **The reference-game lock is retired.** Since 2E each install root has its own pinned,
  low-priority sound sink; at most two instances run at once.

Follow-ups carried into wave 3:
- 3E: fires animate one frame per sim tick (`hazards.md` §2); the renderer still times them
  by `RenderTime`.
- 3C: the "reserved" facility state (`visitors.md` §5) isn't in `InUse` yet.
- 3D: `park-game` uses a local adapter for the email count; it needs a `park-sim` API.
- `park-platform`: a cursor API and a PE resource reader for the original's cursors (cursor
  modes exist but can't be shown), vetoing `CloseRequested`, minimising.
- M8 (`.PRK` import):
  - the original doesn't save the view origin, the layer mask, pause or free units
    (`docs/formats/prk.md`);
  - the Rizzo usage-record chunk's byte layout still needs documenting in `docs/formats/`.
- Long observation runs that `ref-driver sample` now makes practical:
  - O2's unreachable items (gift units, promotions, squirrel arrival, elm growth);
  - events.md's mail odds;
  - rizzo.md open question 4.
- `cargo fmt` isn't enforced; `park-assets` and `park-render` have unformatted code.

**Goal (M4 exit):** in `park-game`, start a new park (name, difficulty, climate, generated
map), scroll around it, plant trees, place a bench and a path, bulldoze something, and watch
the months and seasons pass with the date, money and seasonal sprites correct. The same
scenario runs headless in `sim-harness`, and a side-by-side check against the reference game
(`ref-driver`) shows no unexplained differences. Plant growth, animals, visitors, email,
disasters, the PDA and Rizzo are wave 3.

**Inputs:**
- reviewed specs: [`clock-and-money.md`](../research/behaviour/clock-and-money.md) (R1),
  [`park-rendering.md`](../research/behaviour/park-rendering.md) (R2),
  [`interface.md`](../research/behaviour/interface.md) (R3),
  [`objects.md`](../research/behaviour/objects.md) (R4);
- wave 1 crates: `park-formats` (1A, 1B), `park-smacker` (1C), `park-platform` (1D),
  `park-audio` (1E);
- `ref-driver` and the screen tour (O1).

### Step 0: the contract (coordinator, before anything launches)

**Status: done 2026-11-30.** As built, it differs from the sketch below in these ways
(`docs/design/sim.md` has the decisions):
- `Command::NewMap` regenerates the terrain; `NewPark { name, difficulty, climate }` starts a
  park on the current terrain, since the setup preview needs the map before the park exists.
- Commands that act on "the topmost thing under the pointer" carry the renderer's pick:
  `Bulldoze { tile, target }`, `Net { target }`, `Microphone { tile, target }`.
- Added `CardsShown` (free units are used when a card page is built), `SetLayers` (the layer
  mask is saved park state, so it lives in the sim) and `Sim::cards(category)`.
- The seed is a `u32`. `ParkView` is a working store with index-keeping methods, so 2B can
  build synthetic parks without waiting for 2A.
- `park-render`: `draw(fb, view, camera, RenderTime)`, the outline as a separate
  `draw_outline` call after it, `pick(view, camera, x, y, layers)`, and
  `overview(view, layers, background)`. `blit` (R2 §6) and `Camera` (R2 §2) are complete,
  so 2C can draw interface sprites from day one.

The coordinator commits three skeleton crates. They hold the public types 2A–2C share, plus
trivial implementations: no `todo!()`, so lints pass and every task builds from day one.
Ownership passes to 2A (`park-sim`) and 2B (`park-render`) at launch; `park-assets` stays
with the coordinator.

**`park-assets`** (coordinator-owned, a real implementation, small):
- `GameData`: the four archives opened once from a `GameDir`; the master palette as RGB, with
  the Windows system colours substituted for entries 0–9 and 246–255 per R2 §1; the object
  table; the animation definitions (by type number); sounds by sound number.
- Sprites by **flat ID**: group ID + entry index, per R3's numbering. This is the lookup 1B
  asked for.
- Used by 2B, 2C and later the tools. `park-tool` and `park-viewer` move to it in 2E.

**`park-sim`** (types):
- **Map:** `MAP_SIZE = 128`, `Tile { x, y }`, terrain per tile (`Level`: land, shallow,
  deep; `moist`), and the developed/occupied derivations of R4.
- **Objects:**
  - `ObjectType(u16)`: the object-table type number.
  - `ObjectId(u32)`: an instance handle, assigned in increasing order and never reused, so
    ordered collections iterate deterministically.
  - Placed objects: type, anchor tile, `Look` (summer, autumn, winter, dead, per R2 §4).
  - Creatures: type, tile, progress *v* 0–48, facing 1–8, side, visitor colour set. Empty in
    wave 2, but the renderer is built and tested against them.
- **Clock:** `Calendar` (step *s*; year, month, week and *t* per R1), `Climate` (the 9
  regions), the vegetation state, the cold level (0–3).
- **Money and setup:** `Money` and the seven budget lines, `Difficulty`, `RangerClass`, the
  free-credit counts, the layer visibility mask (7 category bits).
- **`Command`:** `NewPark { name, difficulty, climate, map }`, `Place { kind, tile }`,
  `Bulldoze { tile }`, `Net { tile }`, `Microphone { tile }`, `SetPaused(bool)`,
  `Cheat(word)`.
- **`Event`:** what the shell reacts to, e.g. `Placed`, `Refused(reason)` (the shell plays
  the refusal sound), `DateChanged`, `MoneyChanged`, `YearEnd`; wave 3 extends it.
- **`Sim`:**
  - `Sim::new(&GameData-derived tables, seed)`, `apply(Command) -> Vec<Event>`, `tick()`,
    `view() -> &ParkView` (the read-only state the renderer draws from), `state_hash()`.
  - Save and load in our own format (D5).

**`park-render`** (types): `Camera` (view origin in tiles, view size in pixels), `Layers`,
`ParkRenderer::new(&GameData)`, `draw(&mut Framebuffer, &ParkView, &Camera, render_time)`,
`pick(px, py) -> Pick` (tile, object, creature), `overview(&ParkView) -> 128×128 indices`
(for the map window and the setup preview), and the placement outline.

**Decisions fixed by the contract** (recorded in `docs/design/sim.md`, which 2A then fills
in):
- **Tick and week.** One sim tick = one 125 ms frame (8 Hz), as in R1. A week is 40 ticks. Its
  work runs at once on its last tick, and the date changes then, so the start-up jitter and
  work batching aren't reproduced (R1's recommendation). Pause stops ticks. There is no speed
  control, as in the original, but `sim-harness` may run ticks as fast as it likes.
- **Randomness.** Our own small seeded generator inside `park-sim` (no dependency). It is
  seeded at new park and saved with the park. The original's sequences (R1 Q4) are not
  reproduced.
- **Determinism.** Ordered collections only. No floats in sim state, since R2's
  floating-point formulas are rendering-only. The same seed and commands give the same
  `state_hash` on every platform.
- **Who owns what:**
  - The sim owns creature tile, progress, facing and "in use" states.
  - The renderer owns idle and looping animation frames, driven by `render_time`, so the
    sim has no frame counters for decoration.
  - Map generation (R2 §13) is a sim function, because it consumes the sim's generator.
- **Changing the contract.** 2A and 2B may **add** to their crate's public API during the
  wave. Renaming or removing anything needs the coordinator. 2C only consumes; anything
  missing goes in its hand-off, with a local adapter in the meantime.

### Implementation

| ID | Task | Specs and inputs | Owns | Size |
|---|---|---|---|---|
| **2A** | **Simulation core.** Covers: <br>• calendar, climate temperature, vegetation state and cold level (R1); <br>• money, budget lines, year-end grant and visitor income (visitor count 0 until 3C), purchases, free credits and gifts, the WARBUCKS cheat (R1); <br>• terrain and tile states, placement and removal rules for every category, footprints and entrances, paths and bridges with connection masks, terrain changes by bulldozer and water tool, card availability, suitability rating and ranger class gating (R4); <br>• random map generation (R2 §13); <br>• save and load; <br>• a **`sim-harness`** binary: scripted commands from a text file, run N ticks headless, dump state per tick as text, record and replay, state-hash checks. <br>Not in scope: R4's weekly ecology (health, feeding, reproduction, growth, arrivals). That is 3A/3B against R5/R6. Leave a subsystem hook that runs once per week. | R1, R2 §13, R4, 1B | `crates/park-sim/`, `crates/sim-harness/`, `docs/design/sim.md` | L |
| **2B** | **Park renderer.** On `park-assets` and `park-platform`'s framebuffer, R2 §2–§12: <br>• terrain with water edge masks and the map edge; <br>• seasonal and dead looks, snow levels; <br>• objects with footprints and facility offsets; <br>• creatures with sub-tile positions, mirroring and strip depth sorting (tested with synthetic creatures); <br>• visitor colour substitution, including the BEAUREGARD quirk; <br>• hidden-layer markers, the placement outline, pixel-exact picking; <br>• the overview image for the map views; <br>• idle animation from 1A's definitions. <br>Plus headless golden tests against the CPU path, and a `park-viewer` mode or example that renders a generated park. | R2, R4 (images), 1A, 1D | `crates/park-render/`, `docs/design/renderer.md` | L |
| **2C** | **Game shell.** A `park-game` binary on `park-platform`, R3 up to and including the park view: <br>• start-up sequence (logo, `INTRO.SMK` via `park-smacker`, title, `BOSS.SMK`), main menu, name/difficulty, location and map-choice screens; <br>• park view with tool and category columns, card strip with paging, frames and tooltips, compass scrolling and the eye, date and money panel, new-mail flag (inactive), park map window, our own drawn menu bar (top 10 px) with Pause; <br>• cursor modes, drag-repeat rules, exit and save confirmations; <br>• fonts and text labels, sounds and music through `park-audio`; <br>• config for the game data location (no hard-coded paths, per `AGENTS.md`). <br>Each screen is compared with a `ref-driver` screenshot of the same screen; the comparison method goes in the design doc. The PDA opens an empty frame (3F); Rizzo is 3G. | R3, R1 (display), 1C, 1D, 1E, O1 | `crates/park-game/`, `docs/design/game-shell.md` | L |
| **2D** | **Saved parks (`.PRK`).** The format learned from saves made with `ref-driver` under controlled differences (empty park, one tree added, a path, a month passed, each difficulty and climate, money changed with WARBUCKS). Parser, `docs/formats/prk.md`, `park-tool prk`, fuzz target and seeds. It also confirms R2's terrain byte and R1's "what a save stores" against real files. Import into the game is M8. | O1, R1, R2, R4 | `park-formats/src/prk*`, `docs/formats/prk.md` | M |
| **2E** | **Cleanups from wave 1.** <br>• `park-tool` and `park-viewer` move to `park-assets` (system colours; the three 768-byte sprites stop being palettes); <br>• fuzz seeds for `bmp` and `smacker`; <br>• 1B's game-data test uses 1A's `encyclopedia` and `anim_def` parsers; <br>• `ref-driver`: per-root PulseAudio sink name and session state, so two reference instances can run at once; <br>• `ref-driver sample`: screenshot plus date and money every N s, for long runs. | 1B, 1F, O1 | `crates/park-tool/`, `crates/park-viewer/`, `crates/ref-driver/`, `fuzz/` | S–M |

### Observation

Each observation task uses its own reference install (`SIMPARK_REF=~/simpark-reference-<task>`,
built by `ref-driver setup`). Since 2E, up to two instances run at once (see "Batches and
limits").

| ID | Task | Output | Size |
|---|---|---|---|
| **O2** | **Verify the wave 1 specs.** Run every "How to verify" item of R1–R4 that the reference game can reach, with `ref-driver`. Include the month length (O1 measured about 15–40 s against R1's 20 s), the system colours and seasonal sprite swaps (the old colour check), and the first date, starting money and year-end. Each item gets confirmed, contradicted (with evidence) or unreachable. Contradictions go back to research as "Questions from implementation" in the spec concerned. | `docs/research/observations/verify-wave1.md` | M |

### Research (for wave 3; at most four at once)

Every brief names the reviewed specs the new one must agree with. A research agent that finds
an existing spec wrong corrects it in place, marked "(corrected <date>, cross-check with
R<n>)", and the reviewer reviews that diff too. Each review also checks consistency with all
reviewed specs, not just the policy.

| ID | Subsystem | Starts from (already covered) | Must settle | Spec | Size |
|---|---|---|---|---|---|
| **R5** | **Plants** | R4's weekly sketch: health, cold, rainfall, crowding, growth chain, aging, death, revival | <br>• exact weekly and monthly rules for every plant category; <br>• seeding and spreading; <br>• kudzu growth; <br>• whether new maps start moist (R4 open question); <br>• dead-plant lifetime; <br>• which plant category pass B covers (R1) | `plants.md` | M–L |
| **R6** | **Animals** | R4: feeding for flyers, food groups, reproduction, arrival queue | <br>• foraging and movement of non-flyers, appetite; <br>• the insect food pool; <br>• leaving and death; <br>• overpopulation; <br>• Net and Microphone on animals; <br>• what `Toward`, `Away`, `Loop`, `Turn`, `Loop 0` and the 8/12-value `Turn` lists mean (1A open questions 3, 4, 6) | `animals.md` | L |
| **R7** | **Visitors and structures** | R1: $10 per visitor per year; R2: visitor drawing and colour sets; R4: footprints, entrances, visitor draw | <br>• arrival and leaving; <br>• colour-set assignment (R2 open question); <br>• path following; <br>• structure use (the in-use loop, `EntryTile` and `LLinger`, how long visitors stay); <br>• litter and garbage, garbage dump; <br>• happiness, if any; <br>• Microphone on visitors | `visitors.md` | L |
| **R8** | **Email, events, promotions** | R1: email money, gift credits, promotion bonuses, gazebo rentals; R4: ranger class unlocks | <br>• what triggers each of the 104 emails, and accept/decline consequences; <br>• eco awards and promotions (R4 open question); <br>• the test email in group 1 (1A open question 8); <br>• the ranger certificate (`SIMPARK.SMK`) and "Print Certificate" | `events.md` | M |
| **R9** | **Hazards and specials** | R1: the 5 s disaster rolls; R4: fire, kudzu, garbage, alien tile and rats as object types | <br>• trigger odds and conditions; <br>• spread, damage and end; <br>• the player's counters (bulldozer, water); <br>• UberGarbage; <br>• the alien event; <br>• the remaining cheats (BEAUREGARD aside) | `hazards.md` | M |
| **R10** | **Rizzo** | 1A: script token streams; 1C: `RIZHEAD`/`RIZBOD` decoding; R1: the low-money hint; R3: microphone report chaining | <br>• when he appears and what triggers each line; <br>• how mouth and gesture scripts pick video frames (tokens `R`, `W`, `S` and `W`'s time unit, 1A open question 1); <br>• position on screen; <br>• hints; <br>• gaps between chained clips | `rizzo.md` | M |
| **R11** | **PDA screens** (new; fills R3's gap) | R3: PDA frame, tabs, page backgrounds; O1's screen tour of all seven screens | <br>• each page's layout, controls and behaviour: Identa-Species with the decision trees (1A), Species Checklist, Field Guide (including encyclopedia section 4, 1A open question 7), Email list, Budget (R1's lines), Park Information and its sub-pages, Name That Song; <br>• the credits layout (1A open question 9); <br>• plus the open questions left in `interface.md` (12–14) and `park-rendering.md` (3) | `pda.md` (+ answers in place) | M |

### Batches and limits

- **Machine budget:** 15 GB RAM shared with other projects, and `/tmp` is a 7.7 GB tmpfs.
  - At most **three** implementation worktrees building at once, with `CARGO_BUILD_JOBS=6`.
  - At most **four** research tasks running Ghidra, each with `MAXMEM=1536M`.
  - At most **two** reference-game instances (one until 2E landed).
- **Reference-game lock** (retired by 2E): every install root (`SIMPARK_REF`) now has its
  own sound sink and session state, so instances under different roots run side by side with
  no lock, at most **two** at a time. Before `ref-driver start`, count the running ones with
  `pactl list short sinks | grep -c simpark_ref_` (one sink per running instance); at two, work
  on something else and retry later. Never start two instances on the same root.
- **Batch 1** (after step 0): 2A, 2B, 2C; R5, R6, R7; O2 (reference instance).
  - Launched 2026-11-30 with three research tasks rather than four: with three Rust builds
    and the reference game also running, memory was the limit. R11 moves to batch 2.
- **Batch 2**, as slots free:
  - 2E first, since it unblocks a second reference instance;
  - R11 with the first free research slot;
  - then 2D (reference instance);
  - R8, R9, R10;
  - spec reviews as specs arrive.

### Merge order

1. Step 0 contract.
2. 2E: small, and touches tools only.
3. 2A, then 2B: each rebases on the contract as it was merged.
4. 2C last: wires the real sim and renderer in, adapting to anything 2A and 2B added.
5. 2D any time.

Specs merge after review. O2's findings merge as they come, and any contradiction opens a
question in the spec it concerns.

### Wave 2 is done when

- The M4 scenario runs in `park-game`, and as a `sim-harness` script with a stable state
  hash.
- A side-by-side `ref-driver` comparison of the same scenario is recorded in
  `docs/research/observations/` with no unexplained differences.
- R5–R11 are reviewed and committed, and O2 is written up.
- `cargo qlint` and `cargo qtest` pass, and `fuzz/` builds.

## Wave 3: simulation and interface (M5–M7)

**Status:** 3S (step 0) merged 2026-11-30; its as-built contract, with the deviations below,
is in [`sim.md`](sim.md) "Wave 3 contract". 3F merged 2026-11-30 (design note
[`pda.md`](pda.md)). 3A and 3B merged 2026-11-30 (M4 hash `0xcc51_711e_8f2c_7e55`; plants and animals
scenarios pinned). O4 merged 2026-11-30 ([`long-runs.md`](../research/observations/long-runs.md):
no spec contradicted; plants.md question 3 opened). 3C merged 2026-11-30 (M4 hash
`0x33a5_b274_4ecc_ae8a`: the bench's visitor now pays at the year-end, as in O3a). 3D merged
2026-11-30 (M4 hash `0x31f9_4769_9215_f6a4`); until 3G merges, its guard limits
hint-forced mail steps to one per 120 s. 3E merged 2026-11-30 (M4 hash
`0x50ae_1a0a_0d96_142c`, hazards scenario pinned). O3b merged 2026-11-30
([`ecology-comparison.md`](../research/observations/ecology-comparison.md): no port bugs, no
unexplained differences; `prk.md`'s history rings corrected). 3G merged 2026-11-30: every
implementation task is in (M4 hash `0x9b55_22b7_de02_3f0d`; the M4 money check accepts
19,370 or 19,380, depending on whether the bench's visitor is seated at the year-end). R13
(answers to wave 3's questions) and O3c (hazards and mail side by side) running.

Blocked 2026-11-30: the NVIDIA Vulkan driver fails `vkCreateDevice` for every program, so
gamescope, and with it the reference game, can't start. 3G's comparison of a peek and an
appearance with the reference game (follow-ups in `game-shell.md`, `rizzo.md` questions 3–4)
and O3c's reference side wait for it. O3c's port side is merged
([`hazards-mail-comparison.md`](../research/observations/hazards-mail-comparison.md): 100-seed
distributions match the specs; the reference protocol, steps 1–11, is written and ready, with
`ref-driver save` and `menu`).

R13 (answers to wave 3's questions, Rizzo's included) reviewed and committed 2026-11-30, and
3H merged the same day: the port follows R13 (failed rentals still pay and complete, the
census sort, Play Again, list-arrow repeat, cause totals not saved, `SAVE_VERSION` 5, the
brood coin, the promotion's Rizzo rating, terrain-hint clearing, the snack scene), `prk.md`'s
`NSPC` record is complete, and the combined scenario `scripts/wave3.sim` is pinned
(`0x42bb_8bc5_3304_7ee8`; M4 `0x4376_86b4_d76f_ec6f`).

**Left for wave 3:** done 2026-11-30 (during wave 4, once Vulkan/GPU recovered and the R0
display patcher was rebuilt):
- O3c's reference side, steps 1–11 of
  [`hazards-mail-comparison.md`](../research/observations/hazards-mail-comparison.md) (confirmed
  `STAT +0x2b` ranger class 0–2, discovered `STAT +0x29` bit 1 = No Disasters, opened
  `hazards.md` question 3 on Garbage Dump removal/recovery);
- O3d's Rizzo and remaining PDA comparison in
  [`rizzo-pda-comparison.md`](../research/observations/rizzo-pda-comparison.md) (100% foreground
  RGB match across Rizzo clips; 3 port bugs fixed on `main`; opened `rizzo.md` question 5).

Follow-ups for later waves: dragging a PDA list's thumb (`pda.md` open question); how long
the snack scene's leftover frame stays (3H keeps it until the view scrolls or an overlay
opens); `cargo fmt` still isn't enforced (`park-assets`, `park-game/src/park.rs`,
`ref-driver`, `sim-harness/src/dump.rs`).

Follow-ups from 3F: 3D replaces the PDA's local `adapter::asks(entry)` (which emails ask
Yes/No) with a sim function, and gives tests a way to deliver a message; compare the Identa
result boxes, a Yes/No message and the Name That Song game-over page with the reference game
(O3); printing; the PDA's absolute coordinates under a larger park view (D6).

3S's deviations, accepted: an extra `disaster_roll` hook and the stages `Census`, `Pass` and
`Rerated`; No Disasters and the mailbox storage in the core (3E and 3D own the rules);
`World`, `State` and `Subsystem` public; `RenderTime` removed from `park-render`. Known
transient: until 3G merges, a pending terrain hint forces an evaluation on every tick (nothing
clears it without Rizzo), so with 3D merged and 3G not, three refused placements in a row
mean a mail step per tick. 3D and 3G merge close together.

**Goal (M5–M7 exit):** a park in `park-game` lives on its own: plants grow, seed, age and
die; animals walk, forage, breed, starve and arrive; visitors walk the paths, use facilities,
drop litter and pay at the year-end; mail arrives and promotions raise the ranger class;
disasters start, spread and end; the PDA's pages work; Rizzo peeks, appears and speaks, and the
microphone reports. `sim-harness` runs a scripted park for years with a stable hash, and
side-by-side runs against the reference game show no unexplained differences.

**Inputs:** the reviewed specs R5–R11 (`plants.md`, `animals.md`, `visitors.md`, `events.md`,
`hazards.md`, `rizzo.md`, `pda.md`), R1–R4 where they point, wave 2's `park-sim`,
`park-render`, `park-game` and `sim-harness`.

### Step 0: the wave 3 contract

Wave 2's registry only has weekly hooks, and the subsystems share a lot of state: population
histories and cause tallies (plants, animals, events, PDA, Rizzo), the evaluation clock and its
source list (events, Rizzo), spawning and killing (every task), the disaster note (hazards,
events). Step 0 puts all of that in the core, with trivial implementations, before the tasks
launch, so no two tasks edit the same file. A coupling inventory of the specs (coordinator,
2026-11-30) is the basis; its decisions:

**Clocks** (all driven by commands and ticks, so a recorded command list still replays):
- **Tick order** (`animals.md` §1, `visitors.md` §2, `events.md` §1): each running tick does
  (1) the creature tick, (2) on the week's last tick the week's work, (3) on the week's last
  tick, after the week, the disaster roll, (4) the evaluation test.
- **Creature tick:** every type in table order, visited if it has individuals *at its turn*
  (`hazards.md` §2: fires started earlier in the tick are reached), individuals in id order;
  then every visitor, in id order. Plants do nothing.
- **The 5 s cycle** (disaster roll): the original's free-running 5 s wall-clock cycle is
  replaced by "every 40 running ticks, after the week's work". Rolls are lost during pauses in
  the original too, so only the phase within the week differs.
- **Session clock** for the 120 s evaluation, Rizzo's idle time, park age and peek retries:
  `Session::ms`, advanced 125 ms by every running tick and by `Command::Elapsed { ms }`, which
  the shell sends for wall time that passes with a park open but no ticks (paused, window
  inactive, Rizzo stalling the clock), coalesced to one command per stretch. So pausing for
  three minutes still makes an evaluation on resume, as in the original. `sim-harness` gets an
  `elapse MS` statement. Session state: not saved, not reset by a new or opened park.
- **Evaluation** (`events.md` §1, `rizzo.md` §1): in core `evaluation.rs`. The census (lazy:
  only if a tick ran since the last one), then every source rates itself, then the Rizzo
  scheduler, then the mail step unless a Rizzo try is under way. The terrain hint forces
  evaluations while it's pending and Rizzo is on.

**Floats.** `sim.md` said no floats in sim state. The specs define the cause tallies in single
precision (their slow underflow is behaviour: the climate line fires on any non-zero value,
`animals.md` §13) and the disaster pressures in double precision. Decision: **f32 and f64 are
allowed where a spec defines the arithmetic**, with basic IEEE operations only (+ − × ÷,
comparisons, exact integer conversions; no `mul_add`, no transcendental functions, no
`f32::powi`), saved with `to_bits`. These are deterministic on every target we build (all
64-bit, SSE2/NEON). Nowhere else.

**Shared state in the core** (step 0 writes the storage, the accessors and the bookkeeping
that has no randomness; the subsystems write the rules):
- `history.rs`: per-type population history (`pda.md` §9: the rings and the counter), sampled
  for every type in the final pass; graph sums (tree stages, water forms) and the graph
  population lookup. `on_added`'s attraction rule switches to it (`objects.md`, Attraction,
  as corrected by R6).
- `tallies.rs`: per-type cause tallies (climate, water, disturbance, predation, starvation,
  total; weekly sums and decayed running values, `plants.md` §11, `animals.md` §13).
  `record(type, cause, amount)` maps stages to the mature type and water forms to the land
  form; the decay runs in the final pass.
- `food.rs`: the per-tile food marks, derived on demand (`plants.md` §10, `animals.md` §9).
- `spawn.rs`: `spawn_fixed`, `spawn_creature` (individual, start motion, visitor colours), with
  or without `on_added`; `kill(id)`: plant death (dead plant if the type has a dead or winter
  image, else removal, `plants.md` §5), animal death. Every task spawns and kills through
  these.
- `session.rs`: what lives for the program run and survives Park > Open: the session clock,
  the identification count *I* (`events.md` §2), the disaster note (`hazards.md` §7), Rizzo
  on/off, the current screen (park view or other), the view rectangle (`animals.md` §17),
  plus wave 2's free units and MERRYMERRY.
- Park state: identified marks, the hint's last refused species (`rizzo.md` terrain hint),
  `UsePhase::Reserved` (`visitors.md` §5), the graph slots (`pda.md` §9). The ranger class
  stays in `ParkView`; 3D writes it.
- Population is **live** everywhere: `World::population` stops counting dead plants, and the
  species passes A–D draw from all types and test live presence at the draw (`plants.md` §1),
  so a type that gains its first individual mid-pass is visited.

**`Subsystem` additions** (all with empty defaults): `tick_species(world, type)`,
`tick_visitors(world)`, `evaluate(world, stage, &mut Evaluation)` for the rate, schedule and
mail stages, `command(world, &Command) -> bool` for the commands a subsystem owns,
`cheat(world, word) -> bool`, `place_arrival(world, type) -> bool` (visitors take their own
arrivals), `new_park`, and `save_session`/`load_session` so session state survives `Sim::open`
and is hashed. Registry order: visitors, plants, animals, hazards, events, Rizzo (so park-wide
1 runs visitors before plants, `visitors.md` §8, `plants.md` §6).

**The sim/shell boundary.**
- **Rizzo is split.** The sim (`park-sim/src/rizzo/`) owns the scheduler, the Rizzo-only
  sources, line usage records (saved), building an appearance (every random draw made up
  front, including the snack roll, fillers and greeting), the microphone report and RIZME. The
  shell (`park-game/src/rizzo/`) plays it: videos, voice, mouth and gesture scripts, dismissal,
  and stalling (no ticks while he's on screen, then `Elapsed`). The shell tells the sim how a
  peek ended and when an appearance is over.
- **Sources** (`rizzo.md` §5, `events.md` §3): one list in `evaluation.rs` (`Source` enum,
  current order, mail and Rizzo ratings). 3D rates the mail-capable sources (promotion, boss
  reminders, general mail, gazebo requests) and runs the mail step; 3G rates the Rizzo-only
  ones and picks the lines.
- **Randomness on PDA pages** (Identa-Species scans, Field Guide, Name That Song) and the
  certificate code: a shell-side generator (`pda.md` "Edge cases" allows it); only outcomes go
  to the sim (`Identify`).
- New **commands**: `Elapsed { ms }`, `Touch` (a press in the park view, for idle time),
  `SetScreen`, `SetViewRect`, `StartDisaster(kind)`, `SetNoDisasters(bool)`,
  `SetRizzo(bool)`, `RizzoPeekEnded { clicked }`, `RizzoDone`, `Mail { id, action }` (leave,
  back, delete, yes, no), `Identify(type)`, `SetClimate` (Change Park Location),
  `SetGraphSlots`.
- New **events**: `DisasterStarted(kind)`, `MailArrived`, `Promoted(class)`,
  `FacilitySound { sound, facility }`, `RizzoPeek { … }`, `RizzoAppearance(Appearance)`,
  `MicReport(clips)`, `Remark(clip)`, `MicKudzu`; new `Removal` causes `Fire`, `Eaten`,
  `Died`, `Disaster` (made `#[non_exhaustive]`).
- New **accessors**: mailbox, identified marks and count, graph values and populations, graph
  slots, tallies, disaster state and the No Disasters option, any fire.

**Smaller decisions** (spec gaps):
- Disaster pressures: zeroed by a new park and by `Sim::load` (a new session), kept by
  `Sim::open` (`hazards.md` §1 says they appear to carry over).
- 500 failed tries (rats, rental visitors): stop quietly; a rental that places nobody emits
  nothing (the shell shows nothing).
- The tally total *U* is saved with the rest of the tallies.
- An animal's voice variant (`animals.md` §2, "effectively arbitrary") is its handle's low bit.
- The mailbox is trimmed when a message arrives, not lazily (`events.md` §4.2); messages have
  stable ids, since the list can change while the PDA is open.
- **Renderer:** step 0 draws fires from the sim's frame (`InUse { Using, frame }`, the wave 2
  follow-up) and `Reserved` as the still, so park-render needs no wave 3 owner.
- `SAVE_VERSION` 4. No converter: v3 saves only existed in development.

Step 0 is implemented by one task (**3S**) in its own worktree and merged after the
coordinator's review. It owns all of `park-sim` outside the subsystem directories,
`park-render`, `sim-harness`, and the shell edits the new events and commands need
(`Elapsed` from the park view, the mailbox accessor in place of `reactions::mail_count`).
After it, the core files are coordinator-owned again: tasks that need more from them say so in
the hand-off and use a local helper meanwhile, or ask the coordinator mid-task.

### Implementation

Every task: role **implementation**; reviewed specs and observation only; its own worktree and
branch `wave3/<id>-<name>`; adds its subsystem with one line in `weekly::registry()`; tests on
synthetic tables plus a `sim-harness` scenario over the player's data; updates `sim.md` (one
subsection per subsystem: decisions, deviations, open questions) or `game-shell.md`; spec
contradictions go to "Questions from implementation" in the spec concerned. A rule change that
moves the M4 hash re-records it with the reason.

**Scenario checks** (decided after 3C, whose visitors changed the animals scenario's random
draws): a scenario's pinned hash fixes its exact run; its plausibility checks must hold for
any run the rules allow, not for one lucky draw order. Each merged subsystem shifts the shared
generator, so a check that fails after a rebase is loosened or made statistical (several
seeds), never re-tuned to the new trajectory. 3C loosened the animals scenario's cottontail
boom (seen in about 1 seed in 8) to "the cottontails breed".

| ID | Task | Specs | Owns | Size |
|---|---|---|---|---|
| **3S** | **Step 0 contract**, above. | inventory, all | core `park-sim`, `park-render`, `sim-harness`, small `park-game` edits | M |
| **3A** | **Plants**: health, growth, seeding, aging and death, dead plants' revival and removal, kudzu spread, the climate/water/disturbance tallies. | R5 | `park-sim/src/plants/` | L |
| **3B** | **Animals**: the creature tick for animals (walking, turning, decisions, passability, targets), the weekly update (health, fights, foraging, eating, flyers' prey), breeding, the food census and the insect and fish pools, overpopulation, death and leaving, the arrival of animals, jumping fish, the Net. Exposes what the microphone report needs (food types present). | R6 | `park-sim/src/animals/` | L |
| **3C** | **Visitors and structures**: arrivals (placement), the visitor step and path following, facilities in use (reserved, arriving, using, leaving, the facility sound), litter and Garbage's regain, remarks for the microphone, the year-end count. | R7 | `park-sim/src/visitors/` | L |
| **3D** | **Email, census and promotions**: the census, the mail-capable sources and the mail step, the mailbox and its commands (gifts, rentals with their visitors and deer, money on first read), promotions, the EMAIL cheat; the new-mail flag in the shell. | R8 | `park-sim/src/events/`, `park-game/src/park/extras.rs` (the mail flag) | M |
| **3E** | **Hazards**: the disaster roll, fire (start, spread, burn-out, hydrants, the Water tool), the Garbage Dump and rats, kudzu's start, the alien invasion, the cheat words; the Disasters menu and fire ambience in the shell. | R9 | `park-sim/src/hazards/`, the Disasters menu items in `park-game/src/park/menu.rs` | M |
| **3F** | **PDA**: every page of R11 (Identa-Species, Species Checklist, Field Guide, Email, Budget, Park Information with its three sub-pages, Name That Song), the About box and credits. Can start before 3S merges: local adapters for the missing accessors, replaced when it rebases. | R3, R11, 1A | `park-game/src/pda/` (and the PDA frame moving there from `park/extras.rs`) | L |
| **3G** | **Rizzo**: the sim side (scheduler, Rizzo-only sources, usage records, appearances, the microphone report, RIZME) and the shell side (videos, voice, lip-sync, peeks, dismissal, clock stalls, Options › Rizzo Off). After 3D, whose sources it shares. | R10, 1A, 1C | `park-sim/src/rizzo/`, `park-game/src/rizzo/` | M–L |

Shared shell files (`park-game/src/park.rs`, `park/menu.rs`, `screen.rs`): small additive
edits only (a field, a match arm, a menu item), flagged in the hand-off; the coordinator
resolves conflicts at merge.

### Observation

| ID | Task | Output | Size |
|---|---|---|---|
| **O4** | **Long runs**, the wave 2 follow-ups that `ref-driver sample` makes practical: O2's unreachable items (gift units, promotions, squirrel arrival, elm growth), the mail odds of `events.md`, `rizzo.md` open question 4. Contradictions become questions in the spec concerned. | `docs/research/observations/long-runs.md` | M |
| **O3** | **Side-by-side runs** of each subsystem as it lands, as O3a did for M4: the same scripted park in `park-game`/`sim-harness` and the reference game, every difference classified. One write-up per comparison. | `docs/research/observations/<subsystem>-comparison.md` | M, ongoing |

### Batches and limits

Same machine budget as wave 2: at most three implementation worktrees building at once
(`CARGO_BUILD_JOBS=6`), at most two reference-game instances.

- **Batch 0:** 3S, 3F (adapters), O4.
- **Batch 1** (after 3S merges): 3A and 3B, with 3F still running; then 3C, 3D, 3E as slots
  free; 3G after 3D.
- O3 comparisons as subsystems merge: plants and animals together, then visitors, events,
  hazards.

### Merge order

3S first. Then 3A, 3B, 3C in any order (each rebases on the previous), 3D, 3E, 3G after 3D;
3F any time after 3S (it swaps its adapters for the real accessors when it rebases).

### Wave 3 is done when

- Every task is merged and the subsystems run together in `park-game` and `sim-harness`.
- A multi-year `sim-harness` scenario (plants, animals, visitors, mail, a disaster) has a
  pinned hash, and its record/replay matches.
- The O3 comparisons are written up with no unexplained differences; O4 is written up.
- `cargo qlint` and `cargo qtest` pass, and `fuzz/` builds.

## Wave 4: completeness and other platforms (M8–M9)

**Status: done 2026-11-30.** All four implementation tasks (4A, 4B, 4C, 4D) and both remaining
reference comparisons (O3c-ref, O3d) are merged into `main`, with O3d's three port bugs fixed
and O3c's `.PRK` `STAT +0x29` No Disasters flag wired into `park-formats`, `park-tool`, and
`park-sim`. Two open spec questions remain for a future short research check (R14): `hazards.md`
question 3 (Garbage Dump vanishing at health 0 and health recovery timing) and `rizzo.md`
question 5 (dismissed snack-scene `2703` blocking/redraw mechanism).

**Goal (M8–M9 exit):** `.PRK` parks saved by the original game load and play cleanly in
`park-game` and `sim-harness`; the Elk ranger certificate exports to PNG; the player has
in-game Save/Open file dialogs, persistent settings, a resizable park view (D6), original tool
cursors (from `SIMPARK.EXE` PE resources), `Park > Minimize`, close-window confirmation, and
draggable PDA scrollbar thumbs; multi-decade determinism and save/load invariance tests pass;
every port crate checks cleanly for Linux (x64/arm64), Windows (x64/arm64), macOS (arm64) and
Android (arm64), with a CI workflow ready for a remote; and the remaining wave 3 reference
comparisons (O3c and O3d) are written up with no unexplained differences.

### Implementation

| ID | Task | Specs and inputs | Owns | Size |
|---|---|---|---|---|
| **4A** | **`.PRK` import (M8).** `Sim::import_prk` / `Sim::open_prk` / `Sim::open_any` (auto-detecting `MIFF` vs `.spk`), restoring terrain, budget/money/step/climate/ranger class, `CRET` individuals (paths, dead plants, structures in use, footprints), `PERS` visitors, `NSPC` histories/tallies/identified marks (updating session *I*), `EML ` mailbox and `GRAF` slots. `sim-harness` `open` support for `.prk`/`.spk`. Unit tests on synthetic `.PRK`s + real-save tests (`SIMPARK_PRK_DIR`). | `prk.md`, `events.md`, `animals.md`, `plants.md`, `visitors.md`, `pda.md` | `crates/park-sim/src/prk_import*`, `crates/park-sim/tests/prk_import.rs`, `crates/sim-harness/`, `docs/design/sim.md` | M |
| **4B** | **Platform polish, PE cursors and Android entry (M9).** PE resource cursor parser (`park-formats/src/pe_cursor*`, `docs/formats/pe-cursor.md`, fuzz target + seed) reading `RT_GROUP_CURSOR`/`RT_CURSOR` from `SIMPARK.EXE` (metadata/resources only, clean-room compliant); `park-assets` cursor loader (optional when `SIMPARK.EXE` is absent); `park-platform` custom cursor API (`CursorImage`, `Context::set_cursor`), `Context::minimize()`, close-request veto (`Config::exit_on_close`), and `#[cfg(target_os = "android")]` `run_android` entry point. | `interface.md` (Executable resources, Menu bar), `platform.md` | `crates/park-formats/src/pe_cursor*`, `crates/park-assets/`, `crates/park-platform/`, `fuzz/`, `docs/formats/pe-cursor.md`, `docs/design/platform.md` | M–L |
| **4C** | **Game shell completeness.** Ranger certificate PNG export (`events.md` §6, Park > Print Certificate at Elk class); portable in-game drawn Save/Open file picker (`.spk` and `.prk`); persistent settings/config file (small `#[cfg]` config-dir module, `--config`/`--no-config`); D6 larger park view (menus 640×480, park view resizes to window, PDA/About/dialogs centred); PDA list scrollbar thumb dragging (`pda/list.rs`). | `events.md` §6, `interface.md`, `pda.md`, `game-shell.md`, D6 | `crates/park-game/`, `docs/design/game-shell.md`, `docs/design/pda.md` | L |
| **4D** | **Integration, long-run fidelity, cross-platform checks and CI (M8–M9).** After 4A, 4B, 4C, O3c and O3d merge: wire `.PRK` import into `park-game`'s Open dialog and CLI (plus any `No Disasters` `.PRK` field O3c finds); wire `4B`'s tool cursors, `Park > Minimize` and close-request veto into `park-game`; fix any port bugs from O3c/O3d; multi-decade determinism and save/load-invariance `sim-harness` tests; `cargo check` across Linux/Windows/macOS/Android targets; clean up root `src/main.rs`; `cargo fmt`; `.github/workflows/ci.yml`; update `overview.md` and `roadmap.md`. | 4A, 4B, 4C, O3c, O3d | integration across workspace, `.github/workflows/ci.yml`, `src/main.rs`, `docs/architecture/overview.md`, `docs/design/roadmap.md` | M |

### Observation (finishing wave 3; at most two reference instances)

| ID | Task | Output | Size |
|---|---|---|---|
| **O3c-ref** | **Hazards and mail reference side.** Steps 1–11 of `hazards-mail-comparison.md` on `SIMPARK_REF=~/simpark-reference-o3c` (including Duck→Owl save `STAT +0x2b` and No Disasters on/off save diff). Classify every difference. | `docs/research/observations/hazards-mail-comparison.md` | M |
| **O3d** | **Rizzo and PDA reference comparison.** Compare a Rizzo peek and appearance (positions, frame timing, clock stall, snack-scene leftovers, dismissal) plus the three uncompared PDA states (Identa result boxes, Yes/No email, Name That Song game-over) against `park-game --script` on `SIMPARK_REF=~/simpark-reference-o3d`. | `docs/research/observations/rizzo-pda-comparison.md` | M |

### Batches and merge order

- **Batch 1**: 4A, 4B, 4C (3 implementation worktrees, `CARGO_BUILD_JOBS=6`) + O3c-ref, O3d (2 reference instances).
- **Merge order**: 4B, then 4A, then 4C (disjoint files); O3c-ref and O3d as they finish.
- **Batch 2**: 4D (plus a focused research task if O3c-ref or O3d uncovers a spec contradiction).

### Wave 4 is done when

- `.PRK` files from the original game open and run cleanly in `park-game` and `sim-harness`.
- The Elk certificate exports to PNG, the Save/Open dialogs, settings, D6 larger park view,
  tool cursors, Minimize, close confirmation and PDA thumb drag all work and are tested.
- Multi-decade determinism and save/load invariance tests pass.
- O3c and O3d are written up with no unexplained differences.
- Every port crate passes `cargo check` for Linux, Windows (x64 & arm64), macOS (arm64) and
  Android (arm64); `cargo qlint`, `cargo qtest`, `cargo fmt --check` and `fuzz/` build pass.

## Batch suggestion for wave 1

Eleven tasks are too many to run at once and review well. Start the long poles and the research
first, then fill freed slots:

1. **Batch 1**: R1, R2, R3, R4 (research), O1 (desktop), 1C, 1D (longest implementation).
2. **Batch 2** as slots free: 1A, 1B, 1E, 1F, then the four spec reviews as specs arrive.

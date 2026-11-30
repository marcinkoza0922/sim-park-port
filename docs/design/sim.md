# Simulation (`park-sim`)

How the port runs a park: a headless, deterministic simulation driven by commands and fixed
ticks. Behaviour comes from the reviewed specs in `docs/research/behaviour/`
(`clock-and-money.md` R1, `park-rendering.md` §3, §11 and §13 R2, `objects.md` R4); this note
records the decisions the port makes on top of them.

Status: wave 2 task 2A. Calendar and climate, money, placement and removal for every
category, terrain changes, path joins, card availability and ratings, the arrival queue's
enqueue rules, random maps, saves and the `sim-harness` binary are in. The weekly ecology
(health, feeding, reproduction, growth, arrivals) is wave 3 (3A–3E), against later specs;
the hook it plugs into is in place.

## Decisions fixed by the contract

These are fixed for the wave. Changing them needs the coordinator.

### Tick and week

- One sim tick is one 125 ms frame (8 Hz), as in R1. The shell calls `Sim::tick` once per
  frame while the park view is open and the park isn't paused.
- A week is 40 ticks (5 s). The whole week's work runs at once on the week's last tick, and
  the date changes then. The original's work batching, its 0–5 s start-up jitter and the
  date change landing ~4.5 s into the week are not reproduced (R1 says a port need not).
- Pause (`Command::SetPaused`) stops ticks. There is no speed control, as in the original;
  `sim-harness` may run ticks as fast as it likes.

### Randomness

- Our own small seeded generator inside `park-sim` (`Rng`), no dependency. It is the LCG
  R2 §13 describes (state · 1 103 515 245 + 12 345, output bits 16–30), which keeps the map
  generator's statistics exact, but the original's sequences are not reproduced (R1 Q4):
  different draw orders elsewhere are fine.
- The seed is a `u32` given to `Sim::new`. The generator state is saved with the park.
- Map generation (R2 §13) and the new park's start origin (R2 §11) are sim functions,
  because they consume the generator. The setup screen's "New map" is `Command::NewMap`, and
  `Command::NewPark` starts a park on the current terrain.

### Determinism

- Ordered collections only (`BTreeMap`, `Vec`); `clippy::iter_over_hash_type` is on.
- No floats in sim state. R2's floating-point formulas (map-window clicks) are the shell's
  and the renderer's. R4's cold stress (a fraction) will be done in integers by wave 3.
- Instance handles (`ObjectId`) come from one counter, increase and are never reused.
- The same seed and commands give the same `Sim::state_hash` on every platform. The hash is
  FNV-1a over the save bytes, so the save covers the whole state.

### Who owns what

- The sim owns creature tile, progress, facing, motion and "in use" states.
- The renderer owns idle and looping animation frames, driven by its `RenderTime`, so the
  sim has no frame counters for decoration.
- The layer mask is sim state (`Command::SetLayers`) because it's saved with the park. The
  map window's own layer choice is the shell's until the window closes.
- Picking is the renderer's: commands that act on "the topmost visible thing under the
  pointer" (`Bulldoze`, `Net`, `Microphone`) carry the picked `ObjectId`.
- The sim emits semantic `Event`s; the shell maps them to sounds and messages
  (`objects.md`, Sounds). Refusals of natural species (`Refused` with `CantAfford` or
  `Terrain`) play 20065; People Stuff refusals are silent.

## The contract

- `Sim::new(Tables, seed)`, `apply(Command) -> Vec<Event>`, `tick() -> Vec<Event>`,
  `view() -> &ParkView`, `cards(Category) -> Vec<Card>`, `state_hash()`, `save()`,
  `load(Tables, &[u8])`.
- Added by 2A (all additive): `view_mut` (tools and tests), `seed`, `rng_state`,
  `tick_in_week`, `park_open`, `individual(id)` (health and age), `arrival_queue`,
  `merry_cheat`, `is_available`, `price`, `rating`, `entrance(id)`, `is_occupied`,
  `is_developed`; free functions `generate_map`, `edge_mask`, `cold_level`, `year_end`,
  `fnv1a`; `Climate::temperature`, `Vegetation::for_temperature`, `Budget::new_game`,
  `ParkView::creature_tiles`; constants `CHEAT_MONEY`, `MONEY_CAP`, `QUEUE_LEN`,
  `HINT_AFTER`, `SAVE_VERSION`, the gated card numbers.
- `Tables` holds the object table, per-type art flags (card, autumn, winter, dead images) and
  animation definitions; `Tables::from_game_data` builds it from `park_assets::GameData`, and
  tests build it by hand.
- `ParkView` is the state the renderer and the shell read. Scalar state is in public fields;
  terrain, fixed objects and creatures sit behind methods that keep the per-tile indexes
  (footprint occupancy, creatures per tile in arrival order) consistent. Tools and tests can
  build one directly.
- `Event` is `#[non_exhaustive]`: wave 3 adds variants.
- Saves use our own format (roadmap D5); `.PRK` import is M8.

## Structure

| Module | What |
|---|---|
| `lib.rs` | `Sim`: command dispatch, the tick, accessors, save/load entry points |
| `state.rs` | `State` (everything saved: the `ParkView`, generator, tick in week, individuals, hint counter, arrival queue, cheat flag) and `World` (tables + state + the events of one command or week), with the tile-state helpers (occupied, developed, accepts) and removal |
| `place.rs` | buying from the card strip: natural species, structures and paths, the Water tool, the hint counter, charging |
| `remove.rs` | the bulldozer, the Net, the cheat words |
| `terrain.rs` | level changes with cascades, edge masks and removal of what can't stand |
| `paths.rs` | entrances and path join masks |
| `cards.rs` | availability, price, rating, free units, the card strip |
| `arrivals.rs` | the arrival queue's enqueue rules |
| `weekly.rs` | the week's order, the climate update, the year-end, and the subsystem registry |
| `mapgen.rs` | random terrain and the start origin |
| `save.rs`, `save/codec.rs` | the save format |
| `clock.rs`, `money.rs`, `object.rs`, `tile.rs`, `view.rs`, `tables.rs`, `command.rs`, `rng.rs` | contract types and their formulas |
| `tests.rs`, `tests/` | rule tests on synthetic tables (`tests/support.rs` builds them) |

## The week and the subsystem registry

`weekly::run_week` follows R1's order:

1. climate update for the current *t*: temperature, vegetation state, cold level
   (`VegetationChanged`, `ColdLevelChanged` when they change);
2. per-species passes A (all), B (trees only), C (only when *w* = 0) and D (all);
3. park-wide updates 1 and 2;
4. the final per-species pass;
5. *s* + 1 (`DateChanged`); if *s* is now a multiple of 48, the year-end budget in R1's
   order (`YearEnd`, then `MoneyChanged`).

A per-species pass visits the species present in the park (any fixed object or creature of
the type, dead plants included; visitors aren't species) in a fresh random order: pick a
random unvisited entry, move the last unvisited entry into its place. Absent species cost no
draws (the original drew for some of them; we don't reproduce sequences).

**Adding a subsystem** (wave 3): implement `weekly::Subsystem` in the subsystem's own module
directory (`park-sim/src/plants/`, …) and add one line to `weekly::registry()`:

```rust
pub fn registry() -> Vec<Box<dyn Subsystem>> {
    vec![
        Box::new(plants::Plants::default()),
    ]
}
```

- `species(world, phase, species)` is called once per present species in each per-species
  phase; within a phase every subsystem sees a species before the next one is visited, in
  registry order.
- `park_wide(world, phase)` is called once in each park-wide phase.
- `name()` tags the subsystem's save section; `save`/`load` write and read its own state
  (the section must be read completely). Per-individual health and age are already in
  `State::individuals`; a subsystem keeps anything else it needs.
- `World` gives the tables, the whole `State` (view, generator, individuals, queue) and the
  event list, plus the shared rules (`remove_object`, `remove_creature`, `add_individual`,
  `on_added` for the arrival queue, `change_level`, `population`, `accepts`).

## Decisions made without a spec

Each of these is a reasonable reading where a spec is silent or ambiguous; the ones worth
checking against the original are repeated under [Open questions](#open-questions).

**Park lifecycle**

- `Sim::new` has no park: placement and the bulldozer are refused (`NotAllowed`), cheats
  are ignored and ticks do nothing until `NewPark` (or a load of a saved park).
- `NewMap` replaces the whole park with a fresh map and closes any open park. `NewPark` keeps
  the current terrain (all land if no map was generated), resets everything else, and sets
  the temperature for the start step. The vegetation stays green and the cold level 0 until
  the first weekly update, as R1 says.
- **New maps and moisture:** only water tiles start moist (R4 leaves it open, R5 is asked to
  settle it). This is also the literal reading of "water, or water since it was generated".
- **Moisture survives saving.** R4 says moist means "water since generated *or loaded*",
  which suggests the original resets it on load. Our saves keep it, so a load is exact and
  the state hash is meaningful. `.PRK` import (M8) may reset it.

**Placement**

- A card must be available (card picture, ranger class, MERRYMERRY) to be placed; anything
  else is refused `NotAllowed`.
- The four water-form species are found from the data: a card whose offspring type is a
  different type of special kind 6.
- Validity of natural species: terrain first (refusal `Terrain`, counted for the hint), then
  occupied land and, for plants, any fixed object (refusal `Occupied`, silent, not counted).
- **Hint counter:** counted only for attempts on land tiles; attempts on water neither count
  nor reset it. The hint fires when the count reaches exactly 3; the count keeps rising, so
  there is no second hint until the tile state changes or a placement succeeds. Any
  successful placement (natural species, structure or path) resets it; the Water tool
  doesn't.
- **Structures:** footprint tiles off the map or holding a fixed object give `Occupied`;
  otherwise a tile whose level the type doesn't allow gives `Terrain`. Both are silent.
- Structures remove the animals and visitors on their **land** footprint tiles (cause
  `Terrain`). **Paths don't** remove anything: creatures stand and walk on paths.
- **Water tool:** charges its $100 price to People Stuff when it changes the tile; on deep
  water it does nothing (refused `Terrain`) and charges nothing.
- **People Stuff free units** (never granted in the shipped game): treated like natural
  species, one unit per click and the item is free. The original's quirk (a second unit on
  success, or the full price charged without an affordability check) is not reproduced,
  so money can't go negative.
- Free-unit entries are removed from `ParkView::free_units` when they reach 0.
- A new animal stands at its tile's centre (`PROGRESS_CENTRE`), `Standing`, with a random
  facing 1–8 (one generator draw). Plants and animals get an `Individual` at full health
  (*h*<sub>max</sub>) and age 0; structures get none.
- The attracts rule uses the **placed** type (the sapling for a tree card), as "its type"
  reads in R4.

**Removal and terrain**

- The bulldozer's target is used if it is a fixed object; a stale handle or a creature
  falls back to the object on the tile.
- `TerrainChanged` reports `Bulldozer` for the bulldozer's own tile and `Terrain` for the
  Water tool and every cascaded change; objects removed by a level change report `Terrain`.
- **Edge masks after edits** use the true edge neighbours (sides off the map never set).
  The generator's row-wrap quirk (R2 §3) only exists on freshly generated maps.
- Visitors aren't in the object table; terrain changes never remove them. The Net ignores
  them.

**Money, cards and cheats**

- Climate ratings follow R4's formula as written (see the Black Spruce question below).
- MERRYMERRY makes the Merry-Go-Round available at $200 for the rest of that park (saved
  with it, cleared by `NewPark` and `NewMap`). Ranger class Wolf makes it available at its
  table price ($200 too).
- Cheat words match ignoring case and only with a park open. WARBUCKS, MERRYMERRY and
  BEAUREGARD act and emit `Event::Cheat(word)`; the other words (R9's) are ignored for now.
- The year-end visitor count is the number of visitor creatures in the park.
- Pass B visits trees ("one plant category", R1; R5 is asked to confirm).

## Save format (version 1)

Little-endian throughout; counts are u32; strings are a u32 length and UTF-8 bytes. Enums are
stored as their index in declaration order (`Difficulty`, `Climate` in setup-screen order,
`Vegetation`, `RangerClass`, terrain level land 0 / shallow 1 / deep 2).

| Part | Contents |
|---|---|
| header | `SPRK`, version u32 = 1 |
| sim | seed u32, generator state u32, tick in week u32, park open u8, MERRYMERRY u8 |
| hint | has-last u8, last tile state (level u8, edges u8, soil, moist, developed, occupied u8 each), count u32 |
| arrivals | count, type u16 each |
| park | name, difficulty u8, climate u8, step u32, temperature i32, vegetation u8, cold level u8, money i32, the 7 budget lines i32 (panel order), ranger class u8, free units (count, type u16 + units u16), layers u8, BEAUREGARD u8, paused u8, start origin 2 × i32 |
| terrain | 16 384 bytes, row-major: bits 0–1 level, bit 2 soil, bit 3 moist, bits 4–7 edge mask |
| objects | next handle u32; count; per object in handle order: handle u32, type u16, anchor x u8 y u8, footprint u8, dead u8, joins u8, in-use u8, visitor handle u32, colour set u8 |
| creatures | count; per creature grouped by tile (row-major) in arrival order: handle u32, type u16, tile x u8 y u8, progress u8, facing u8, motion u8 (0 standing, 1 turning, 2 walking), axis u8 (0 x, 1 y), toward u8, has colours u8, colour set u8 |
| individuals | count; handle u32, health u8, age u32 |
| subsystems | count; per subsystem: name, length u32, its bytes |

Loading checks the magic and version, every enum and flag, tiles on the map, footprints free
and handles unique and below the next handle, and refuses trailing bytes or a subsystem
section no registered subsystem claims. A later version bumps `SAVE_VERSION` and either
converts or refuses older saves.

## sim-harness

`crates/sim-harness`, a binary with a library (so tests drive it in-process):

```
sim-harness [--game-dir DIR] run SCRIPT [OPTIONS]    # run a script
sim-harness [--game-dir DIR] replay LOG [OPTIONS]    # run a recorded log (checks its hash)
sim-harness [--game-dir DIR] m4 [OPTIONS]            # the built-in M4 scenario
sim-harness show-m4                                  # print the M4 script
OPTIONS: --seed N  --dump none|events|week|tick  --full  --terrain  --out FILE  --record LOG
```

**Script syntax.** One statement per line; `#` starts a comment; words are separated by
spaces, and double quotes group a word with spaces. Types are an object-table number or the
record's exact name in quotes; handles are a number or `last` (the last `Placed` handle).

| Statement | Effect |
|---|---|
| `seed N` | the seed for `Sim::new` (decimal or `0x` hex); only before the first sim statement; default 1; `--seed` overrides it |
| `newmap` | `Command::NewMap` |
| `newpark "NAME" DIFFICULTY CLIMATE` | `Command::NewPark`; difficulty `easy`, `medium`, `hard`; climate `tropical`, `subtropical`, `maritime`, `continental-warm`, `continental-cool`, `semi-arid`, `arid`, `mountain`, `mediterranean` |
| `place TYPE X Y` | `Command::Place` (the Water tool too) |
| `bulldoze X Y [HANDLE]` | `Command::Bulldoze`, with an optional picked target |
| `net HANDLE` / `net X Y` | `Command::Net`; with a tile, the animal that arrived there last |
| `mic X Y [HANDLE]` | `Command::Microphone` |
| `cards-shown TYPE…` | `Command::CardsShown` |
| `pause on\|off` | `Command::SetPaused` |
| `layers MASK` | `Command::SetLayers` |
| `cheat WORD` | `Command::Cheat` |
| `tick [N]` | N ticks (default 1) |
| `week [N]` | N × 40 ticks |
| `until STEP` | tick until the calendar step is at least STEP (fails if the clock is stopped) |
| `dump` | write the full state |
| `expect-hash H` | fail unless the state hash is H |
| `expect money\|step\|objects\|creatures N` | fail unless the value is N |

**Output.** `--dump week` (the default) writes one summary line per date change; `tick`
one per tick; `events` only the commands and events; `none` only `dump` statements. Commands
are echoed as `> place 3 52 54` and events follow, indented. A summary line reads
`tick 40 step 18 May '00 w2 money 14370 temp 103 veg Green cold 0 objects 9 creatures 0
queue 5 hash a2d5…`. `--full` writes the full state instead: park, date, climate, money and
budget, free units, flags, generator, arrival queue, every object and creature (with health
and age), terrain counts, `--terrain` adds the map (`.` land, `~` shallow, `#` deep), and the
state hash. Everything is in handle or row order, so two dumps diff cleanly.

**Record and replay.** `--record LOG` writes the run as a canonical script: the seed, every
command applied with types as numbers and picks resolved to handles, `tick N` for the ticks
between commands, and a final `expect-hash`. `replay LOG` (or `run`) re-runs it and fails if
the hash differs.

**The M4 scenario** (`crates/sim-harness/scripts/m4.sim`): seed 1996, a generated map, an
Easy Continental Warm park, three trees, a bench with a three-tile path from its entrance,
two daisies, a pond tile dug and filled in, the maple bulldozed a month later, then on past
the first year-end to step 50. `tests/m4.rs` runs it twice, checks the output and hash are
identical and equal to the recorded hash, and replays its log. A rule change that changes
the scenario updates the recorded hash in the same commit, saying why.

## Testing

- Unit tests on synthetic tables (`src/tests/`): every placement, removal and terrain rule,
  path joins, free units and the hint counter, cards and ratings, cheats, the week's order
  and the subsystem phases (with a probe subsystem), the year-end, map generation and the
  start origin, save round trips and corrupt saves.
- `tests/game_data.rs` over the player's files (skipped without them): card counts per
  category and class, every card placeable on suitable terrain, real placements (elm
  sapling, Mallard's water form, Swingset entrance joining a path), Tropical ratings.
- `sim-harness`: script parsing, record and replay on an empty table, and the M4 scenario.

## Open questions

Questions for research (also in the 2A hand-off):

1. **Black Spruce rating.** R4's verify item 11 expects Black Spruce *poor* in a Tropical
   park, but its record (cold limit 0, rainfall wet) gives *p* = 510 under R4's formula,
   which rates it *good*. Is there an upper bound (too warm), or is the verify item wrong?
2. **Water tool price.** Is the $100 charged per use, to People Stuff, only when the tile
   changes? What happens on deep water?
3. **Hint counter.** After the hint at the third attempt, does the count reset or keep
   counting? Do invalid attempts on water tiles reset it? Do structure placements or the
   Water tool reset it?
4. **Edge masks after edits** at x = 0 and x = 127: does the original's edit code use the
   row-wrap neighbours like the generator?
5. **Paths and creatures.** Does placing a path remove the animals and visitors on its tile,
   as R4's structure rule reads literally?
6. **MERRYMERRY.** Does it persist across new parks in a session, and is it saved?
7. **Moisture** on new maps (R5 already has it) and whether loading a park resets it.
8. **Rating, moist case.** "Classes shifted one step drier": confirmed as the plant's
   classes shifted down one bit (wet → moderate, moderate → dry)?
9. **New animals:** initial facing and sub-tile position at placement (R6).
10. **Temperature before the first weekly update** of a new park: what does the original
    hold (it matters only for displays)?

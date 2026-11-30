# Simulation (`park-sim`)

How the port runs a park: a headless, deterministic simulation driven by commands and fixed
ticks. Behaviour comes from the reviewed specs in `docs/research/behaviour/`
(`clock-and-money.md` R1, `park-rendering.md` §3, §11 and §13 R2, `objects.md` R4,
`plants.md` R5, `animals.md` R6, `visitors.md` R7); this note records the decisions the port
makes on top of them.

Status: wave 2 tasks 2A, 2F, 2H and 2I. Calendar and climate, money, placement and removal for every
category, terrain changes, path joins, card availability and ratings, the arrival queue's
enqueue rules, random maps, saves and the `sim-harness` binary are in. 2F brought them in
line with R5–R7 and added the creature and facility state the renderer draws from (turning
states, use phases). 2H moved the climate update to the start of the week and made occupied
land a terrain refusal (the M4 comparison's differences A and B). 2I applied R12's answers
(card order, the hint counter, row-wrap masks after edits, what is session state rather than
park state). The weekly ecology (health, feeding, reproduction, growth, arrivals)
and the per-tick movement of animals, visitors and facility animations are wave 3 (3A–3E);
the hooks they plug into are in place.

## Decisions fixed by the contract

These are fixed for the wave. Changing them needs the coordinator.

### Tick and week

- One sim tick is one 125 ms frame (8 Hz), as in R1. The shell calls `Sim::tick` once per
  frame while the park view is open and the park isn't paused.
- A week is 40 ticks (5 s). The week's work runs at once, in R1's order, split at the date
  change so that what's on screen matches the original:
  - on the week's last tick: R1 steps 3–6 of the week (the species passes, the park-wide
    updates, the final pass, the step increment and the year-end if due), then at once R1
    step 2 of the *next* week, its climate update (temperature, vegetation, cold level);
  - a new park runs its first climate update when it starts (`Command::NewPark`).

  So the vegetation and snow for step *t* show with *t*'s date, as in the original, where
  the climate update runs about half a second after the date change (O3a, the M4
  comparison's difference B: Continental Cool trees go bare in Sep '00 in both games). The
  year-end still runs before January's climate update. The season icon is a function of the
  date alone and is unaffected (it changes 10 s after the month in both games).
- The original's work batching, its 0–5 s start-up jitter and the date change landing ~4.5 s
  into the week are not reproduced (R1 says a port need not). A save holds the climate of
  the step it was saved in, so loading needs no climate update.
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

- The sim owns creature tile, progress and motion (walking direction, or turning state 1–8
  and the tick within the turn), and a facility's use state (phase and frame position).
  These are movement state in the original too (`animals.md` §2, `visitors.md` §5), and the
  renderer picks walking, turning and in-use frames from them alone.
- The renderer owns only the idle animation the specs leave open (the fires' loop), driven
  by its `RenderTime`, so the sim has no frame counters for decoration.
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
- Changed by 2F (R5–R7):
  - added: `TurnState` (1–8 with `from`, `to`, `group`, `mirrored`, `between`), `UsePhase`,
    `Motion::side`, `mirrored` and `heading`, `ObjectType::PACKED_EARTH`, `GARBAGE` and
    `is_ground_covering` (inside the crate, `World::start_motion` for wave 3's births and
    arrivals, and `arrivals::take_next`);
  - breaking: `Motion` is `Walking(Dir)` or `Turning { state, tick }` (no `Standing`;
    `Axis` and `Facing` are gone, and so is `Creature::facing`); `InUse` is
    `{ colours, phase, frame }` (no visitor handle); `Terrain` has no `soil` (it was the
    moist bit), nor has `TileState`; `ColourSet::COUNT` is 108; `Sim::arrival_queue` lists
    newest first; `SAVE_VERSION` is 2.
- Changed by 2I (R12):
  - added: `Sim::open(&mut self, bytes)` (Park > Open within a session: keeps the session's
    free units), `Sim::terrain_hint_count`, and inside the crate `World::clear_terrain_hint`
    for wave 3's Rizzo;
  - changed: `SAVE_VERSION` is 3 (no MERRYMERRY flag, no free units), and `state_hash` hashes
    the save followed by those two; `Sim::load` starts a new session (no free units);
  - behaviour: the card sort quirk, the final pass over every type, the hint raised on every
    attempt from the third, only natural successes resetting the count, row-wrap edge masks
    after edits, free units surviving `NewMap` and `NewPark`, MERRYMERRY cleared by them
    and by loading.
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
| `state.rs` | `State` (the `ParkView`, generator, tick in week, individuals, hint counter, arrival queue, all saved; the MERRYMERRY flag and the view's free units, not saved) and `World` (tables + state + the events of one command or week), with the tile-state helpers (occupied, developed, accepts) and removal |
| `place.rs` | buying from the card strip: natural species, structures and paths, the Water tool, the hint counter, charging |
| `remove.rs` | the bulldozer, the Net, the cheat words |
| `terrain.rs` | level changes with cascades, edge masks and removal of what can't stand |
| `paths.rs` | entrances and path join masks |
| `cards.rs` | availability, price, rating, free units, the card strip |
| `arrivals.rs` | the arrival queue's enqueue rules (a stack, newest first) |
| `motion.rs` | creature motion: walking directions, the turning states 1–8 and their turn groups |
| `weekly.rs` | the week's order, the climate update, the year-end, and the subsystem registry |
| `mapgen.rs` | random terrain and the start origin |
| `save.rs`, `save/codec.rs`, `save/motion.rs` | the save format |
| `clock.rs`, `money.rs`, `object.rs`, `tile.rs`, `view.rs`, `tables.rs`, `command.rs`, `rng.rs` | contract types and their formulas |
| `tests.rs`, `tests/` | rule tests on synthetic tables (`tests/support.rs` builds them) |

## The week and the subsystem registry

A week follows R1's order:

1. climate update for the current *t*: temperature, vegetation state, cold level
   (`VegetationChanged`, `ColdLevelChanged` when they change). `weekly::climate_update`,
   run when the week starts: at the end of the previous week's `run_week`, or by `NewPark`;
2. per-species passes A (all), B (trees only), C (only when *w* = 0) and D (all);
3. park-wide updates 1 and 2;
4. the final per-species pass, over every type in the table;
5. *s* + 1 (`DateChanged`); if *s* is now a multiple of 48, the year-end budget in R1's
   order (`YearEnd`, then `MoneyChanged`).

`weekly::run_week` runs 2–5 on the week's last tick, then step 1 of the next week (see
"Tick and week").

Passes A–D visit the species present in the park (any fixed object or creature of the type,
dead plants included; visitors aren't species), the **final pass every type in the table**,
absent ones included (settled by R12, `plants.md` §1: it is where the population histories
are sampled and the cause tallies decay, so absent species need their visit). Each pass goes
in a fresh random order: pick a random unvisited entry, move the last unvisited entry into
its place. In A–D absent species cost no draws. The original visits the first species it
draws in each of A–D without checking that it is present, which costs a work unit and does
nothing; we don't reproduce draw sequences, so the port skips it.

**Adding a subsystem** (wave 3): implement `weekly::Subsystem` in the subsystem's own module
directory (`park-sim/src/plants/`, …) and add one line to `weekly::registry()`:

```rust
pub fn registry() -> Vec<Box<dyn Subsystem>> {
    vec![
        Box::new(plants::Plants::default()),
    ]
}
```

- `species(world, phase, species)` is called once per present species in passes A–D and
  once per type in the table in the final pass; within a phase every subsystem sees a species before the next one is visited, in
  registry order.
- `park_wide(world, phase)` is called once in each park-wide phase.
- `name()` tags the subsystem's save section; `save`/`load` write and read its own state
  (the section must be read completely). Per-individual health and age are already in
  `State::individuals`; a subsystem keeps anything else it needs.
- `World` gives the tables, the whole `State` (view, generator, individuals, queue) and the
  event list, plus the shared rules (`remove_object`, `remove_creature`, `add_individual`,
  `on_added` for the arrival queue, `change_level`, `population`, `accepts`).

## Creatures and facilities

What the renderer draws from (2F; the rules that change it are wave 3's):

- **`Creature`**: type, tile, progress *v* (0–48, 24 the centre), `Motion` and, for
  visitors, a `ColourSet` (0–107). There is no standing state: animals and visitors are
  always walking or turning (`animals.md` §2, `visitors.md` §3).
- **`Motion::Walking(Dir)`**: NE (−*y*), SE (+*x*), SW (+*y*) or NW (−*x*). The frame is
  ⌊*p* / *S*⌋ into `Toward` or `Away` (`animals.md` §6), so the progress is the walking
  animation; nothing else counts.
- **`Motion::Turning { state, tick }`**: the turning state 1–8 of `animals.md` §5 (R2's
  "facing values"), from one direction to a perpendicular one, and the ticks spent in the
  turn from 0. A turn lasts max(*m*, 1) ticks, *m* = ⌊`Turn` entries / 4⌋; the movement
  rules that advance it are 3B's and 3C's. `TurnState` carries R6's table: `from`, `to`,
  the turn `group` (0, 1, 2, 3, 3, 0, 1, 2) and `mirrored` (5–8).
- **New animals** (placement here; births and arrivals in wave 3) start at the centre, turn
  tick 0, walking in a random direction (`animals.md` §8): birds without an `Away` list SE
  or SW, birds with one and the jumping fish NE or NW, everything else any of the four. One
  draw.
- **`InUse { colours, phase, frame }`** on a facility (`visitors.md` §5): `UsePhase`
  `Arriving` (`Toward`), `Using` (`Loop`) or `Leaving` (`Away`), and the entry of that list
  shown now, advancing one per tick. The visitor inside isn't a creature while it lasts, so
  there is no visitor handle; the facility keeps its colour set. "Free" is `None`. R7's
  "reserved" state (a visitor walking in from the entrance, still drawn as the still) is left
  to 3C, which will add it alongside the walking rules.

## Decisions made without a spec

Each of these is a reasonable reading where a spec is silent or ambiguous; the ones worth
checking against the original are repeated under [Open questions](#open-questions).

**Park lifecycle**

- `Sim::new` has no park: placement and the bulldozer are refused (`NotAllowed`), cheats
  are ignored and ticks do nothing until `NewPark` (or a load of a saved park).
- `NewMap` replaces the whole park with a fresh map and closes any open park. `NewPark` keeps
  the current terrain (all land if no map was generated), resets everything else, and runs
  the first week's climate update at once (temperature, vegetation and cold level for the
  start step), since the port starts the first week when the park starts.
  - **What a new park inherits** (settled by R12, `clock-and-money.md` "Vegetation state"
    and its question 10): in the original, the session has one park record, and starting a
    park doesn't reset *T*, the vegetation state or the cold level. Until the first climate
    update, 0–5 s after the park view opens, a new park shows the previous park's values
    (only the session's first park starts green with *T* = 0 and cold level 0), and a loaded
    park its saved vegetation and *T* with the previous park's cold level. Nothing reads *T*
    before that update, which recomputes all three.
  - **Decision (2I): keep 2H's behaviour.** The spec says a port may start each park with
    that week's computed values, and that is what `NewPark` does. Reproducing the inherited
    look would mean carrying three values across parks only to show them for at most 5 s
    (and to save them if the player saved in that window), with no effect on play. A load
    restores the saved vegetation, *T* and cold level together, consistent with the step
    they were saved at.
- **Moisture** (settled by `plants.md` §7): new maps start moist on water and on land
  below height 110 (R2's "soil bit" is the moist bit, so `Terrain` has one flag). Making a
  tile water sets it, nothing clears it, and it is saved and loaded with the park.

**Placement**

- A card must be available (card picture, ranger class, MERRYMERRY) to be placed; anything
  else is refused `NotAllowed`.
- The four water-form species are found from the data: a card whose offspring type is a
  different type of special kind 6.
- Validity of natural species: the tile must *accept* the card (`objects.md`, "Terrain and
  tile states"): its level allowed and not occupied land. Failing that is refusal `Terrain`
  (sound 20065, counted for the hint), for plants and animals alike, so an elm on a bench's
  tile plays 20065 as in the original (M4 comparison, difference A). Then, for plants only,
  any fixed object on the tile (another plant, a path or other ground covering) gives
  `Occupied`, silent and not counted.
- **Hint counter** (settled by R12, `objects.md` Natural species step 4): counted only for
  attempts on land tiles; refusals on water neither count, reset it, nor change the
  remembered tile state. `Event::TerrainHint` is raised at the third matching attempt and
  again at every further one (the count doesn't stop at 3): in the original the hint stays
  pending until Rizzo acts on it. Only a successful natural-species placement resets the
  count; structures, paths, the Water tool, the bulldozer, the Net and refusals for money
  leave it alone. **Clearing:** when Rizzo acts on the hint (wave 3, `rizzo.md` "Terrain
  hint"), it calls `World::clear_terrain_hint`, which zeroes the count and keeps the
  remembered state (so the next matching attempt counts 1). If Rizzo ends up in the shell
  rather than the sim, it gets a command that does the same. `Sim::terrain_hint_count` reads
  the count.
- **Structures:** footprint tiles off the map or holding a fixed object give `Occupied`;
  otherwise a tile whose level the type doesn't allow gives `Terrain`. Both are silent.
- Structures remove the animals and visitors on their **land** footprint tiles (cause
  `Terrain`). **Ground coverings** (Dirt Path, Packed Earth, Garbage; settled by
  `objects.md`, People Stuff step 4) remove nothing and make land developed but not
  occupied. They are recognised by type number (173, 174, 188), as the spec names them:
  Packed Earth is plain People Stuff in the table.
- **Water tool** (confirmed by R12, `objects.md` People Stuff step 2): charges its $100
  price to People Stuff on each use that changes the tile, with sound 20027 (from
  `TerrainChanged`); with too little money nothing happens. On deep water it does nothing:
  refused `Terrain`, which is silent for People Stuff, and nothing charged. It doesn't touch
  the hint count. Dragging is the shell's: one use per new tile entered.
- **People Stuff free units** (never granted in the shipped game): treated like natural
  species, one unit per click and the item is free. The original's quirk (a second unit on
  success, or the full price charged without an affordability check) is not reproduced,
  so money can't go negative.
- Free-unit entries are removed from `ParkView::free_units` when they reach 0.
- **Free units are session state** (settled by R12, `objects.md` and `clock-and-money.md`
  Gifts): the original keeps them in the session's object table, doesn't save them, and
  neither Park > New nor Open resets them, so a pending gift carries over into later parks
  of the session and is lost on restart. The port does the same: `NewMap` and `NewPark`
  keep `ParkView::free_units`, `Sim::open` (the shell's Park > Open) keeps them, and
  `Sim::load` (a new session) starts with none.
  - **Decision (2I) for our saves (D5): don't save them**, as the original doesn't. Saving
    them would clash with the in-session rule: loading would have to either replace the
    session's count with the saved one (a gift could then be used twice, by saving before
    using it and loading after) or ignore what was saved. Keeping them out of the save keeps
    one rule. `Sim::state_hash` still covers them (they are hashed after the save bytes).
- A new animal starts walking from its tile's centre as `animals.md` §8 says (see
  [Creatures and facilities](#creatures-and-facilities)). Plants and animals get an
  `Individual` at full health (*h*<sub>max</sub>) and age 0; structures get none.
- The attracts rule uses the **placed** type (the sapling for a tree card), as "its type"
  reads in R4.

**Removal and terrain**

- The bulldozer's target is used if it is a fixed object; a stale handle or a creature
  falls back to the object on the tile.
- `TerrainChanged` reports `Bulldozer` for the bulldozer's own tile and `Terrain` for the
  Water tool and every cascaded change; objects removed by a level change report `Terrain`.
- **Edge masks after edits** (settled by R12, `objects.md` Terrain changes): the edited
  tile's mask is recomputed and each neighbour's facing bit set or cleared, with the
  generator's storage-order neighbours for the NW and SE sides (`terrain::mask_neighbour`):
  at *x* = 0 the NW side looks at the last tile of the row above, at *x* = 127 the SE side
  at the first tile of the row below. The *y* edges don't wrap. The deep/land knock-on uses
  the real neighbours only, so it never crosses the wrap, and a deep tile can end up
  storage-adjacent to land. (Before 2I edits used the real neighbours for the masks too.)
- Visitors aren't in the object table. Their built-in type is land only (`visitors.md`
  §7), so a tile turning to water removes them like a land animal. The Net ignores them.

**Money, cards and cheats**

- Climate ratings follow R4's formula as written, with no upper bound (R12 confirmed:
  Black Spruce is good in a Tropical park). On moist ground the tolerated rainfall is the
  classes OR the classes shifted down one bit (R12), which is what `cards::rating` tests.
- **Card order** (R12, `objects.md` "Sort quirk"): natural types sorted by name in byte
  order, except the category's last available type in table order, which stays at the end
  (Sycamore, Violet and Snapping Turtle in the data). People Stuff isn't sorted, so the
  quirk doesn't apply there.
- **MERRYMERRY** (settled by R12, `objects.md`): makes the Merry-Go-Round available at $200
  until the next park start. Not saved; `NewMap`, `NewPark` and loading clear it, as the
  original reapplies the ranger-class unlocks at every park start. So after Park > New
  (class Skink) or Open, the card is there only from Wolf class up, at its table price
  ($200 too). The ranger class itself is saved with the park and reset by `NewPark`.
- Cheat words match ignoring case and only with a park open. WARBUCKS, MERRYMERRY and
  BEAUREGARD act and emit `Event::Cheat(word)`; the other words (R9's) are ignored for now.
- The year-end visitor count is the number of visitor creatures in the park; visitors
  inside facilities aren't creatures, so they aren't counted, as `visitors.md` §10 says.
- Pass B visits trees (confirmed by R5; `clock-and-money.md` is corrected).

**The arrival queue** (settled by `objects.md` and `visitors.md` §1): a stack of at most
20 types, each at most once. `State::arrivals` is stored newest first: a new type goes in at
the front, the weekly arrival (wave 3) takes the front, and adding to a full queue first
drops the oldest entry at the back. A type already queued stays where it is.

## Save format (version 3)

Little-endian throughout; counts are u32; strings are a u32 length and UTF-8 bytes. Enums are
stored as their index in declaration order (`Difficulty`, `Climate` in setup-screen order,
`Vegetation`, `RangerClass`, terrain level land 0 / shallow 1 / deep 2).

| Part | Contents |
|---|---|
| header | `SPRK`, version u32 = 3 |
| sim | seed u32, generator state u32, tick in week u32, park open u8 |
| hint | has-last u8, last tile state (level u8, edges u8, moist, developed, occupied u8 each), count u32 |
| arrivals | count, type u16 each, newest (next to arrive) first |
| park | name, difficulty u8, climate u8, step u32, temperature i32, vegetation u8, cold level u8, money i32, the 7 budget lines i32 (panel order), ranger class u8, layers u8, BEAUREGARD u8, paused u8, start origin 2 × i32 |
| terrain | 16 384 bytes, row-major: bits 0–1 level, bit 2 clear, bit 3 moist, bits 4–7 edge mask |
| objects | next handle u32; count; per object in handle order: handle u32, type u16, anchor x u8 y u8, footprint u8, dead u8, joins u8, in-use u8, colour set u8, phase u8 (0 arriving, 1 in use, 2 leaving), frame u8 (the last three 0 when free) |
| creatures | count; per creature grouped by tile (row-major) in arrival order: handle u32, type u16, tile x u8 y u8, progress u8 (0–48), motion u8 (0 walking, 1 turning), direction u8 (walking: 0 NE, 1 SE, 2 SW, 3 NW) or turning state u8 (1–8), turn tick u8 (0 when walking), has colours u8, colour set u8 (0–107) |
| individuals | count; handle u32, health u8, age u32 |
| subsystems | count; per subsystem: name, length u32, its bytes |

Loading checks the magic and version, every enum and flag, tiles on the map, footprints free
and handles unique and below the next handle, and refuses trailing bytes or a subsystem
section no registered subsystem claims. A later version bumps `SAVE_VERSION` and either
converts or refuses older saves. Version 2 (2F) refuses version 1 saves, and version 3
(2I) refuses version 2: there is no converter, since both only existed during wave 2.

Version 3 dropped the MERRYMERRY flag and the free units, which are session state (see
Placement and Money, cards and cheats). `Sim::state_hash` hashes the save followed by them:
MERRYMERRY u8, then the free units (count, type u16 + units u16 each, in type order).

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
the scenario updates the recorded hash in the same commit, saying why. 2F re-recorded it
(`0xe3a8_74fb_8730_7abd`): save version 2, moist low land on the generated map, and the
queue stored newest first. 2H re-recorded it (`0xaf94_1d4e_2d6e_c616`): the climate update
moved to the start of the week, so the final state holds step 50's climate, not step 49's.
2I re-recorded it twice: `0x31db_2f7a_16ac_46af` for save version 3 (no MERRYMERRY byte,
free units hashed after the save instead of inside it), then `0x083f_443a_60b9_eabc` because
the final pass now visits all 207 types, which draws more from the generator. The
scenario's play is unchanged (same money, objects and dates).

## Testing

- Unit tests on synthetic tables (`src/tests/`): every placement, removal and terrain rule,
  path joins, free units and the hint counter, cards and ratings, cheats, the week's order
  and the subsystem phases (with a probe subsystem), the year-end, map generation and the
  start origin and moist land, the arrival stack, ground coverings, new animals' directions,
  turning states and their groups, save round trips of every motion and use phase, and
  corrupt saves.
- `tests/game_data.rs` over the player's files (skipped without them): card counts per
  category and class, every card placeable on suitable terrain, real placements (elm
  sapling, Mallard's water form, Swingset entrance joining a path), Tropical ratings.
- `sim-harness`: script parsing, record and replay on an empty table, and the M4 scenario.

## Open questions

Questions for research (also in the 2A hand-off):

1. ~~**Black Spruce rating.**~~ Answered by R12 (`objects.md` Q19): no upper bound; the
   verify item was wrong, Black Spruce is good in a Tropical park.
2. ~~**Water tool price.**~~ Answered by R12 (Q20): $100 per use that changes the tile, to
   People Stuff; on deep water nothing (no sound, no charge). Already so.
3. ~~**Hint counter.**~~ Answered by R12 (Q21): it keeps counting and re-raising until Rizzo
   acts; water doesn't touch it; only natural successes reset it. Changed in 2I.
4. ~~**Edge masks after edits.**~~ Answered by R12 (Q22): row-wrap neighbours for the masks,
   no wrap for the knock-on. Changed in 2I.
5. ~~**Paths and creatures.**~~ Answered (`objects.md`, People Stuff step 4): Dirt Path,
   Packed Earth and Garbage are ground coverings and remove nothing.
6. ~~**MERRYMERRY.**~~ Answered by R12 (Q23): neither; lost at Park > New or Open unless the
   class is Wolf or higher. Changed in 2I (no longer saved).
7. ~~**Moisture.**~~ Answered (`plants.md` §7): water and land below height 110 start moist;
   it is saved and loaded, never cleared.
8. ~~**Rating, moist case.**~~ Answered (`plants.md` §7): wet → moderate, moderate → dry.
9. ~~**New animals.**~~ Answered (`animals.md` §8): at the centre, walking in a random
   direction chosen by species.
10. ~~**Temperature before the first weekly update.**~~ Answered by R12
    (`clock-and-money.md` question 10): the previous park's values until the first climate
    update; a port may compute them at once. Kept as 2H made it (see Park lifecycle).

Questions from 2F (the sync with R5–R7):

11. **Reserved facilities.** `visitors.md` §5's "reserved" state (from a visitor setting
    off from the entrance until it enters) isn't in `InUse` yet; 3C adds it, either as a
    fourth phase that draws no frame or as its own flag. Both fit the save layout's phase
    byte.
12. **Speed before a definition is read** (`animals.md` §7, `visitors.md` §6): the port
    reads every definition at load, so species move at their real `Speed` from the start,
    as both specs allow. Worth remembering when comparing walks with the reference game.

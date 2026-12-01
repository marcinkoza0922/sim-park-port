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
park state). 3S (wave 3 step 0) put in the contract the wave 3 subsystems build against:
the tick order, the session clock and the evaluation clock, the shared state (population
histories, cause tallies, food marks, the mailbox, identified species, the census and the
event sources), spawning and killing, live presence in the passes, the weekly arrival, the
new commands and events, and save version 4 ([Wave 3 contract](#wave-3-contract)). The
rules themselves (plants, animals, visitors, hazards, mail, Rizzo) are 3A–3G's; plants
(3A), animals (3B) and visitors (3C) are in.

## Decisions fixed by the contract

These are fixed for the wave. Changing them needs the coordinator.

### Tick and week

- One sim tick is one 125 ms frame (8 Hz), as in R1. The shell calls `Sim::tick` once per
  frame while the park view is open and the park isn't paused. The order within a tick is
  in [Wave 3 contract](#tick-order).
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
- **Floats** (decided for wave 3, `parallel-work.md`): `f32` and `f64` are allowed in sim
  state **only where a spec defines the arithmetic** in floating point: the cause tallies
  (`f32`, `animals.md` §13; their slow underflow is behaviour) and the disaster pressures
  (`f64`, `hazards.md` §1). Basic IEEE operations only (+ − × ÷, comparisons, exact integer
  conversions); no `mul_add`, no transcendental functions, no `powi`. Saved as their bits
  (`to_bits`), and a loaded NaN or infinity is refused. These are deterministic on every
  target we build (64-bit, SSE2/NEON). Everywhere else integers: R2's floating-point
  formulas (map-window clicks) are the shell's and the renderer's, and R4's cold stress is
  done in integers.
- Instance handles (`ObjectId`) come from one counter, increase and are never reused.
- The same seed and commands give the same `Sim::state_hash` on every platform. The hash is
  FNV-1a over the save bytes, so the save covers the whole state.

### Who owns what

- The sim owns creature tile, progress and motion (walking direction, or turning state 1–8
  and the tick within the turn), and a facility's use state (phase and frame position).
  These are movement state in the original too (`animals.md` §2, `visitors.md` §5), and the
  renderer picks walking, turning and in-use frames from them alone.
- The renderer has no clock: every frame comes from sim state. Fires keep their loop entry
  in `InUse { phase: Using, frame }`, advanced by the hazards subsystem one per tick
  (`hazards.md` §2; 3S removed the renderer's `RenderTime`).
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
- Changed by 3S (wave 3 step 0), the list the wave 3 briefs quote is in
  [Wave 3 contract](#the-api-3s-added).
- `Tables` holds the object table, per-type art flags (card, autumn, winter, dead images) and
  animation definitions; `Tables::from_game_data` builds it from `park_assets::GameData`, and
  tests build it by hand.
- `ParkView` is the state the renderer and the shell read. Scalar state is in public fields;
  terrain, fixed objects and creatures sit behind methods that keep the indexes
  (footprint occupancy, creatures per tile in arrival order, individuals per type)
  consistent. Tools and tests can
  build one directly.
- `Event` is `#[non_exhaustive]`: wave 3 adds variants.
- Saves use our own format (roadmap D5); `.PRK` import is M8.

## Structure

| Module | What |
|---|---|
| `lib.rs` | `Sim`: the tick, save/load/open, the state hash, the subsystem registry it builds from |
| `apply.rs` | `Sim::apply`: command dispatch and the park lifecycle (new map, new park) |
| `access.rs` | `Sim`'s read accessors |
| `state.rs` | `State` (the `ParkView`, generator, tick in week, individuals, hint counter, arrival queue, identified species, graph slots, No Disasters, mailbox, histories, tallies: all saved; the `Session` and the view's free units: not saved) and `World` (tables + state + the events of one command or week), with the tile-state helpers (occupied, developed, accepts), population and removal |
| `session.rs` | `Session`: the session clock, *I*, the disaster note, Rizzo on/off, the screen, the view rectangle, idle and park-age stamps, MERRYMERRY, the `Evaluation` |
| `tick.rs` | one running tick: creature tick, week, disaster roll, evaluation test |
| `evaluation.rs`, `evaluation/sources.rs` | the evaluation clock and stages, the census, running totals, Rizzo's scheduler state; the `Source` list with its ratings |
| `subsystem.rs` | the `Subsystem` trait and the session carry-over helpers |
| `history.rs` | population histories, graph values and sums, the population lookup |
| `tallies.rs` | cause tallies |
| `food.rs` | tile food marks |
| `spawn.rs` | `spawn_fixed`, `spawn_creature`, `kill` |
| `mailbox.rs` | the mailbox storage |
| `place.rs` | buying from the card strip: natural species, structures and paths, the Water tool, the hint counter, charging |
| `remove.rs` | the bulldozer, the Net, the cheat words |
| `terrain.rs` | level changes with cascades, edge masks and removal of what can't stand |
| `paths.rs` | entrances and path join masks |
| `cards.rs` | availability, price, rating, free units, the card strip |
| `arrivals.rs` | the arrival queue's enqueue rules (a stack, newest first) and the weekly arrival |
| `motion.rs` | creature motion: walking directions, the turning states 1–8 and their turn groups |
| `weekly.rs` | the week's order, the climate update, the final pass's history and tally bookkeeping, the year-end, and the subsystem registry |
| `mapgen.rs` | random terrain and the start origin |
| `save.rs`, `save/codec.rs`, `save/motion.rs`, `save/park.rs` | the save format (`park.rs`: the wave 3 park sections) |
| `prk_import.rs` | original `.PRK` import (`Sim::import_prk`, `Sim::open_prk`, `Sim::open_any`) |
| `clock.rs`, `money.rs`, `object.rs`, `tile.rs`, `view.rs`, `tables.rs`, `command.rs`, `rng.rs` | contract types and their formulas |
| `tests.rs`, `tests/` | rule tests on synthetic tables (`tests/support.rs` builds them, `tests/probe.rs` is a subsystem that logs every hook) |

## The week and the subsystem registry

A week follows R1's order:

1. climate update for the current *t*: temperature, vegetation state, cold level
   (`VegetationChanged`, `ColdLevelChanged` when they change). `weekly::climate_update`,
   run when the week starts: at the end of the previous week's `run_week`, or by `NewPark`;
2. per-species passes A (all), B (trees only), C (only when *w* = 0) and D (all);
3. park-wide updates 1 and 2 (2 starts with the core's weekly arrival);
4. the final per-species pass, over every type in the table: the core samples each type's
   population history and decays its cause tallies, then the subsystems see it;
5. *s* + 1 (`DateChanged`); if *s* is now a multiple of 48, the year-end budget in R1's
   order (`YearEnd`, then `MoneyChanged`).

`weekly::run_week` runs 2–5 on the week's last tick, then step 1 of the next week (see
"Tick and week").

Each pass draws in a fresh random order: pick a random unvisited entry, move the last
unvisited entry into its place. Passes A–D draw **every type** in the table (B: every tree
type) and visit a type only if it has a **live** individual when it is drawn (`plants.md`
§1, 3S): a type emptied earlier in the pass is skipped, one that gained its first individual
earlier in the pass is visited. Dead plants don't make a type present; visitors aren't
species. The **final pass visits every type**, absent ones included (settled by R12,
`plants.md` §1). The original visits the first type it draws in each of A–D without the
check, which costs a work unit and does nothing; we don't reproduce draw sequences, so the
port skips it. (Before 3S, A–D precomputed the present types, dead plants included, so
absent types cost no draws.)

**The weekly arrival** (3S; `objects.md`, Attraction and arrivals), at the start of
park-wide 2: the core pops the front of the queue and offers it to the subsystems
(`place_arrival`, registry order; visitors are 3C's). With no taker, a natural type appears
on a random tile with 1 ≤ *x*, *y* ≤ 126 (*x* drawn first) if the tile accepts it and, for
a plant, holds no fixed object (lost otherwise), as a new individual with the attraction
rules applied; a visitor nobody takes is lost.

**Adding a subsystem** (wave 3): implement `Subsystem` (`subsystem.rs`) in the subsystem's
own module directory (`park-sim/src/plants/`, …) and add one line to `weekly::registry()`,
in the order visitors, plants, animals, hazards, events, Rizzo (so park-wide 1 runs the
visitors' litter before the plants' dead-plant pass, `visitors.md` §8, `plants.md` §6):

```rust
pub fn registry() -> Vec<Box<dyn Subsystem>> {
    vec![
        Box::new(plants::Plants::default()),
    ]
}
```

The hooks are listed in [Wave 3 contract](#the-hooks). `World` gives the tables, the whole
`State` (view, generator, individuals, queue, histories, tallies, mailbox, session…) and the
event list, plus the shared rules (`remove_object`, `remove_creature`, `add_individual`,
`spawn_fixed`, `spawn_creature`, `kill`, `on_added`, `change_level`, `population`,
`population_lookup`, `record_loss`, `food_marks`, `accepts`, `start_motion`).

## Creatures and facilities

What the renderer draws from (2F and 3S; the rules that change it are wave 3's):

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
- **New animals** (placement, births, arrivals) start at the centre, turn tick 0, walking in
  a random direction (`animals.md` §8): birds without an `Away` list SE or SW, birds with one
  and the jumping fish NE or NW, everything else any of the four. One draw. **New visitors**
  (`spawn_creature`) draw a direction (one draw, any of the four), then a colour set
  `rand(108)` (`visitors.md` §1).
- **`InUse { colours, phase, frame }`** on a facility (`visitors.md` §5): `UsePhase`
  `Reserved` (a visitor walking in from the entrance: drawn as the plain still, frame 0,
  colours the walker's; added by 3S), `Arriving` (`Toward`), `Using` (`Loop`) or `Leaving`
  (`Away`), and the entry of that list shown now, advancing one per tick. The visitor
  inside isn't a creature while it lasts, so there is no visitor handle; the facility keeps
  its colour set. "Free" is `None`. **Fires** use `Using` with their `Loop` entry (colours
  0), set by the hazards subsystem; a fire with `None` shows its loop's first entry.
- **Individuals** (health and age): plants, animals, Garbage (188) and the Garbage Dump
  (189; their health is food, `visitors.md` §8, `hazards.md` §3). A dead plant keeps its
  individual at health 0. Visitors and other structures have none.

## Wave 3 contract

What 3S (wave 3 step 0) put in the core so 3A–3G can run in parallel without editing the
same files. The decisions behind it are in `parallel-work.md`, "Step 0: the wave 3
contract"; this section is what was built. After 3S the core files are coordinator-owned:
a task that needs more from them says so in its hand-off and uses a local helper meanwhile.

### Tick order

Each running tick (`tick.rs`; `animals.md` §1, `visitors.md` §2, `events.md` §1):

1. the session clock advances 125 ms and the census goes out of date;
2. the **creature tick**: every type in table order that has a live individual **at its
   turn** gets `tick_species` (so a fire started earlier in the tick, of a later type, is
   reached the same tick, `hazards.md` §2); then `tick_visitors` once. Within a type,
   individuals are the subsystem's to walk, in handle order (`ParkView::live_of_type`);
   plants do nothing;
3. on the week's last tick (every 40th running tick): the rest of the week's work
   (`weekly::run_week`), then the **disaster roll** (`disaster_roll`), called only while No
   Disasters is off and no disaster is in progress (any of 189–192, 194–196 in the park).
   The original's free-running 5 s cycle becomes "every 40 running ticks, after the week's
   work"; rolls are lost during pauses there too, so only the phase within the week
   differs;
4. the **evaluation test** (`evaluation::test`), then, every pass, Rizzo's try is forced
   idle while a fire burns or Rizzo is off, and the `Pass` stage runs.

Nothing runs while paused or with no park open. Commands run between ticks; after a
command, if a subsystem set `Evaluation::rerate_requested` (RIZME), the census (if stale),
`Rate` and `Rerated` run at once.

### Session state and park state

- **Park state** is saved and replaced by a new park, Park > Open and a load: the
  `ParkView`, individuals, the queue, the hint counter (now with the last refused species),
  identified species, graph slots, No Disasters, the mailbox, the histories, the tallies, and
  each subsystem's `save`/`load` section. `NewMap` and `NewPark` rebuild the subsystems from
  the registry (their park state starts fresh) and carry their session state over.
- **Session state** (`Session`, `session.rs`) lives for the program run: not saved, kept by
  `NewMap`, `NewPark` and `Sim::open`, fresh after `Sim::load` (a restart) and `Sim::new`.
  It holds the session clock `ms`, the identification count *I* (+1 per `Identify`, + the
  park's identified species on every load or open), the disaster note, Rizzo on/off, the
  screen, the view rectangle, the idle and park-age stamps (restarted by a new park, a load
  and an open, and the idle one by `Touch`), MERRYMERRY (cleared by a new park and loading),
  the `Evaluation`, and each subsystem's `save_session`/`load_session` section. The free
  units are session state too but stay in `ParkView::free_units`. `Sim::state_hash` hashes
  the save followed by all of it.
- Disaster pressures (3E): session state that `new_park` zeroes; a load starts fresh, an
  open keeps them (`hazards.md` §1, decided).

### The hooks

`Subsystem` (`subsystem.rs`), every hook with an empty default:

| Hook | When | Filled in by |
|---|---|---|
| `species(world, phase, type)` | passes A–D (live types at the draw), final pass (every type, after the core's sampling and decay) | 3A health, growth, seeding, aging, kudzu spread; 3B health, fights, foraging, breeding, aging; 3C Garbage's regain; 3E the Dump's regain |
| `park_wide(world, phase)` | park-wide 1 and 2 (2 after the core's arrival) | 3C visitor age and litter, 3A dead-plant revival and removal (1); 3B jumping fish, food census (2) |
| `place_arrival(world, type) -> bool` | the weekly arrival, before the core's generic placement | 3C visitors (3B if animals need more than the generic rule) |
| `tick_species(world, type)` | the creature tick | 3B animals, water forms, jumping fish; 3C facility use; 3E fires |
| `tick_visitors(world)` | after the creature tick | 3C |
| `disaster_roll(world)` | after the week, when allowed | 3E pressures and the roll |
| `evaluate(world, stage, eval)` | `Census` (if stale), `Rate`, `Schedule`, `Mail` (unless a try was under way), `Pass` (every tick), `Rerated` | 3D census, mail ratings, mail step; 3G Z and H, Rizzo ratings, scheduler, try state machine, RIZME's appearance |
| `command(world, &cmd) -> bool` | `Microphone`, `StartDisaster`, `RizzoPeekEnded`, `RizzoDone`, `Mail` | 3B/3C/3G the microphone; 3E disasters; 3G peeks and appearances; 3D mail (true suppresses the core's plain bookkeeping) |
| `cheat(world, word) -> bool` | an upper-case word the core doesn't know (WARBUCKS, MERRYMERRY, BEAUREGARD are core), park open, paused or not | 3E HIALIENS, CATSNDOGS, SDI, PAVEME; 3D EMAIL; 3G RIZME |
| `new_park(world)` | `NewPark`, after the reset, before the first climate update | 3E zeroes its pressures |
| `save`/`load` | park state | each task |
| `save_session`/`load_session` | session state (carried, hashed) | 3E pressures, 3D/3G anything session-wide |

The trivial defaults: no subsystem, nothing happens; `Mail` falls back to `Mailbox::apply`
(Leave, Back, No mark read, Yes answered and read, Delete removes); arrivals use the generic
placement.

### Shared modules and ownership

The core keeps the storage, the accessors and the bookkeeping without randomness; the
subsystems write the rules. All are park state unless said.

| Module | What | Written by | Read by |
|---|---|---|---|
| `history.rs` | five rings per type and the sample counter (`pda.md` §9), sampled in the final pass with the live count; `History::values(years)`, graph sums (a mature tree all its stages, a sapling or pole 0, a land form + water form), `Histories::lookup` (`animals.md` §11: cardless animals 0, land + water form) | core | 3B (overpopulation *P*), `on_added`, 3D (*Y*, *D*), 3G (*Z*), PDA |
| `tallies.rs` | per type: weekly sums `u32` per cause and decayed running values and total `f32`; `World::record_loss(type, cause, amount)` records on the report type (mature stage, land form) if it has a card; decay in the final pass | 3A (climate, water, disturbance), 3B (all, predation on plants too) | 3G (microphone θ, *H*), PDA census marks |
| `food.rs` | `World::food_marks(tile)`, derived (fixed object alive or dead, animals on the tile, bit 14 for 188, 189, 190–192) | derived | 3B |
| `spawn.rs` | `spawn_fixed`, `spawn_creature`, `kill` | every task | — |
| `mailbox.rs` | messages newest first, stable `MailId`s, trimmed to 19 on arrival (`deliver`), `apply`, `delete` | 3D | PDA, 3G, the shell's mail flag |
| `evaluation.rs` | the clock (*E*, `next_ms`), the `Census` struct, running totals *D*, *Z*, *H*, the `Sources` list (order, mail and Rizzo ratings; `sort_by_rizzo`), `RizzoScheduler` (*k*, *c*, try state, tries) — session | 3D (census, mail ratings), 3G (Rizzo ratings, scheduler) | 3D, 3G |
| `session.rs` | see above — session | commands, 3E (note), 3G (idle stamp) | 3D, 3G, 3B (view rect) |
| `State` | `identified`, `graph_slots`, `no_disasters`, `hint.species` | commands | PDA, 3D, 3E, 3G |

### Spawning and killing

- `World::spawn_fixed(type, anchor, OnAdded)`: a fixed object with its record's footprint at
  `anchor` (the west corner); must be free, nothing else is checked or removed. Individual
  if plant, animal, 188 or 189; path joins refreshed; `Event::Spawned`; with
  `OnAdded::Apply` the attraction rules.
- `World::spawn_creature(type, tile, OnAdded)`: an animal or a visitor at the tile's
  centre, with its creation draws (animal: one direction draw; visitor: direction, then
  colours); `Event::Spawned`.
- `World::kill(id, cause)`: a live plant with a dead or winter image becomes a dead plant
  (health 0, `Event::PlantDied`), anything else is removed with `cause`; a dead plant is
  left alone. Revival (3A) clears `dead` and sets the individual itself.
- `ParkView::set_object_type(id, type)` (tree growth, keeps the handle) and
  `update_creature` with a new type (water forms) keep the per-type index.
- Within a type, individuals are visited in handle order (the specs' join order isn't
  reproduced; growth and revival don't move an individual to the end).

### Evaluation

`evaluation::test`, every running tick after the week and the roll: if `session.ms ≥
next_ms`, or Rizzo is on and the hint count is at least 3 (a pending terrain hint), an
evaluation runs: `next_ms ← ms + 120 000`, `count + 1`, then `Census` (only if a tick ran
since the last census; a new or loaded park starts stale), `Rate`, `Schedule`, and `Mail`
if Rizzo's try was idle before `Schedule`. *E* starts at 0, so the first evaluation is on the
first running tick of the session's first park. The shell sends `Command::Elapsed` for wall
time without ticks, so a pause of three minutes makes an evaluation on resume (on the first
tick after it, which has run its work, so the census is recomputed there; in the original
the unpausing pass may reuse the census from before the pause).

### Commands and events

New commands: `Elapsed { ms }`, `Touch`, `SetScreen(Screen)`, `SetViewRect(ViewRect)`,
`StartDisaster(DisasterKind)`, `SetNoDisasters(bool)`, `SetRizzo(bool)` (off forces the try
idle), `RizzoPeekEnded { clicked }`, `RizzoDone`, `Mail { id, action }`, `Identify(type)`
(park open: marks it, *I* + 1), `SetClimate(climate)` (park open: the region only; ratings
follow, the temperature at the next climate update), `SetGraphSlots([Option<type>; 5])`.
New events: `Spawned`, `PlantDied`, `DisasterStarted(kind)`, `MailArrived(id)`,
`Promoted(class)`, `FacilitySound { sound, facility }`, `RizzoPeek { video, call }`,
`RizzoAppearance(Appearance)`, `MicReport(clips)`, `Remark(clip)`, `MicKudzu`. `Removal` is
`#[non_exhaustive]` with `Fire`, `Eaten`, `Died`, `Disaster` added (`Sim` stays for
leaving, vanishing and replacement).

### The API 3S added

- **Types**: `Session`, `Screen` (`ParkView`, `Map`, `Pda`, `Other`), `ViewRect { origin,
  width, height }`, `DisasterKind` (`Fire`, `Kudzu`, `GarbageDump`, `Aliens`; `types()`),
  `Evaluation`, `Census`, `RunningTotals`, `RizzoScheduler`, `RizzoTry` (`Idle`, `Peeking`,
  `Waiting { retry_at_ms }`, `Appearing`), `Stage`, `Source`, `Sources`, `EVALUATION_MS`,
  `History`, `Histories`, `GraphYears`, `GRAPH_POINTS`, `RING_LENS`, `Tally`, `Tallies`,
  `Cause`, `Mailbox`, `Message`, `MailId`, `MailAction`, `MAILBOX_LEN`, `GraphSlots`,
  `Appearance` (`#[non_exhaustive]`, `Appearance::new`), `AppearanceSide`, `OnAdded`,
  `GARBAGE_BIT`, `UsePhase::Reserved`, `ObjectType::{GARBAGE_DUMP, FIRE_GROUND,
  FIRE_SHRUB, FIRE_TREE, KUDZU_GROUND, KUDZU_SHRUB, ALIEN_TILE, FIRES}` and `is_fire`,
  `HintCounter::species`; exported for the subsystems: `World`, `State`, `HintCounter`,
  `Subsystem`, `Phase`, `Reader`, `Writer`.
- **`Sim` accessors**: `session`, `evaluation`, `mailbox`, `is_identified`, `identified`,
  `identification_count`, `graph_slots`, `histories`, `history(type)`,
  `graph_values(type, years)`, `graph_population`, `population_lookup`, `population` (live),
  `tally`, `tallies`, `food_marks`, `disaster_in_progress(kind)`, `any_fire`,
  `disaster_note`, `no_disasters`, `terrain_hint_species`. Accessors moved to `access.rs`
  without change.
- **`World`**: `spawn_fixed`, `spawn_creature`, `kill`, `has_individual`, `food_marks`,
  `population_lookup`, `record_loss`, `arrival`; `population` is live (dead plants
  excluded); `cheat` returns whether the word was the core's.
- **`ParkView`**: `of_type`, `live_of_type`, `live_count`, `has_live`, `set_object_type`.
- **`Tables`**: `types`, `mature_stage`, `stages`, `water_form`, `land_form`,
  `report_type`.
- **Codec**: `Writer::{u64, f32}`, `Reader::{u64, f32}`.
- **Breaking**: `Removal` is `#[non_exhaustive]`; `UsePhase` has `Reserved` (exhaustive
  matches need an arm); `Command` has the new variants; `SAVE_VERSION` is 4; the attraction
  rule reads the last sampled population; `park_render::RenderTime` is gone and
  `ParkRenderer::draw`/`draw_region` lost their time argument.

### Known transients

- ~~With no Rizzo subsystem yet, a pending terrain hint (three refusals in a row) forces an
  evaluation on every running tick for as long as Rizzo is on, since nothing clears the
  hint until an appearance starts.~~ 3G clears it when a try starts, so it forces one
  evaluation (or, during a try, one per pass until the try ends, as the original does);
  3D's mail guard is then a no-op.
- ~~With no visitors subsystem, visitor arrivals are lost.~~ 3C places them.

### Plants (3A)

`park-sim/src/plants.rs` and `plants/` (`plants.md` R5, `objects.md` R4): the `Plants`
subsystem, second in the registry. It keeps no state of its own (health and age are the
core's individuals, death is the object's `dead` flag), so its save section is empty.

| Hook | Rule | Module |
|---|---|---|
| `species(A)` | health: trees climate/disturbance/water-or-spacing, shrubs and flowers weak/cold/otherwise, each step clamped, death at 0 through `World::kill`; climate, water and disturbance losses to `record_loss`; kudzu spreads instead | `health.rs`, `kudzu.rs` |
| `species(B)` | tree growth | `growth.rs` |
| `species(C)` | seeding | `seeding.rs` |
| `species(D)` | aging, old-age death | `aging.rs` |
| `park_wide(ParkWide1)` | dead plants revive (2 / (6 *h*<sub>max</sub> + 1)) or rot (1/100, never saplings and poles) | `dead.rs` |

Decisions:
- **Visiting order.** Within a type, live individuals in handle order, and individuals that
  join the type during the visit (kudzu's conversions in pass A, a shrub's seeds in pass C)
  are reached by it (`plants::for_each_live`). Each is re-checked just before its turn, so one
  killed or turned into another type earlier in the visit is skipped.
- **Draw order where the spec leaves it open** (sequences aren't reproduced): the growth roll
  is made only when age and health qualify; kudzu's 1-in-3 roll only at age ≥ 3; the
  old-age roll only past the lifespan; the rot roll only after a failed revival roll and only
  for types that can rot. A seed draws *x* then *y* even if *x* is off the map; so does a
  kudzu attempt. The season roll is made for every non-skipped individual, as specified.
- **Removal causes:** death with nothing left behind (no dead or winter image, old age of
  kudzu) and rotting are `Removal::Died`; what a seed or kudzu replaces is `Removal::Sim`.
  Plants killed by others (eaten, burnt) use the caller's cause through `World::kill`.
- **Seeds and kudzu are arrivals** (`OnAdded::Apply`); growth and revival aren't. Kudzu's
  attracts field is 0 in the data, so for it the choice has no effect.
- **No events** for growth or revival: the renderer reads the view, and `Spawned`,
  `PlantDied` and `Removed` cover the rest.
- **Disturbance never hits a plant.** Developed land is derived from the tile's fixed object
  and a plant *is* its tile's fixed object, so a plant is never on developed land. The rule is
  implemented and tested on the pure update functions. R13 (`plants.md` question 2) confirmed
  that the original can't have a plant on developed land either: the mark lives only while a
  path or structure stands on the tile.
- **Moisture** is the core's (map generation, `change_level`); plants only read it.
- **Food marks** (`food.rs`) match `plants.md` §10 for plants: the fixed object's groups,
  alive or dead, so a dead plant keeps marking its tile. Its one documented lag (a grown
  tree keeping its sapling's groups) isn't reproduced and only matters for the Sycamore
  stages.
- **Kudzu's start** is 3E's (`hazards`); this subsystem only spreads existing kudzu.

Tests: `plants/tests/` on a synthetic table that sets every field the rules read (the core's
`tests/support.rs` fixes vigor, lifespan and breeding): every rule of §2–§8 and its edges,
statistical checks of the odds (growth 1/6, old age 1/6, breeding 7/8 and 1/88, revival and
rot, kudzu's half an attempt a week), and whole weeks through the registry (growth timing,
cold die-back, seeding, save and load mid-run). `sim-harness` runs `scripts/plants.sim`
(`tests/plants.rs`, hash `0x78d8_3c91_1dba_4a6f`): six years on the M4 map with isolated and
paired elms, an aspen, cottonwoods on dry and moist land, a palm and an ice plant in too cold
a climate, and flowers, a shrub and a cattail seeding. By May '06 the isolated trees are
mature, one elm of the pair has died of crowding, the dry-land cottonwood and the ice plant
have died (and revived and died again) and are gone, the moist one is a pole, and the
seeders have spread (about 400 bluebells, 260 blueberries, 45 daisies, 13 cattails on water,
65 young elms). The same test times American Elm growth on the real table:
pole at 98–107 weeks, mature at 242–265 over five seeds (growth ages 96 and 240).

Open questions: none (`plants.md` questions 2 and 3 answered by R13: developed land never
lies under a plant, and grazing is what holds back O4's elm saplings).
Kudzu spread over the player's data waits for 3E's kudzu start.

(3B re-recorded the plants scenario as `0x5f26_d7d7_3f9d_0516`: with animals registered the
elms draw squirrels and the flowers cottontails, both in the hundreds by year six, and their
grazing keeps poles from growing or kills them. `tests/plants.rs` now accepts a pole or a
mature tree, alive or dead, for the isolated trees, an Ice Plant gone or standing dead, and
counts elm saplings live or dead. 3C re-recorded it as `0xdd63_90a3_5676_4bf6`: the
scenario has no structures, so no visitor ever arrives and the play is unchanged; only the
new `visitors` save section is in the hash. 3D re-recorded it as `0x0935_0f6b_4394_fa2a`:
the events subsystem draws at its evaluations and mail arrives; the checks hold unchanged.
3E re-recorded it as `0x210b_2e70_0274_1c1a`: the disaster roll draws every week (no
disaster starts); the checks hold unchanged. The growth timing test turns No Disasters on,
since a random fire, dump or alien picture can take its lone tree in 400 weeks.)

### Animals (3B)

`park-sim/src/animals.rs` and `animals/` (`animals.md` R6, `objects.md` R4): the `Animals`
subsystem, third in the registry. Every animal type (Mammals, Birds, Reptiles and
Amphibians: water forms and jumping fish included) is handled; others are ignored.

| Hook | Rule | Module |
|---|---|---|
| `tick_species` | §3–§5: mid-step progress, the centre decision (turn 1/3, else step if passable, else turn), the side towards the target (90 %), turns of max(*m*, 1) ticks then one tick facing the new way; flyers' fixed turns, no blocking and wrap; the jumping fish (2/3 on, else vanish) | `movement.rs` |
| `species(A)` | §9: weak, overpopulation (*P* = `population_lookup`), cold, disturbance, then a fight or local foraging (non-flyers) or the prey table and park pools (flyers); the feeding formula | `health.rs`, `forage.rs` |
| `species(C)` | breeding: season roll, age > 23 and health > ¾ *h*<sub>max</sub>, rand(*b* + 1) young within the radius, the accepted form, health less rand(⌊*h*<sub>max</sub>/2⌋ + 1), the food-shortage halving | `breeding.rs` |
| `species(D)` | aging; past the lifespan 1/6 a week dies | `breeding.rs` |
| `park_wide(ParkWide2)` | §17 jumping fish in the view, then §10/§14 the census: census populations, supply and demand per group, insect and fish cell pools and park totals; stale targets pruned | `fish.rs`, `census.rs` |

**Park state** (the `animals` save section): each animal's target tile (count; handle u32,
x u8, y u8) and the last census (count; type u16, population u32; supply and demand 16 × u64
each; has-pools u8, then 1 024 insect cells and 1 024 fish cells u8; insect total u32, fish
total u32). Session state: none. Targets of animals that left (eaten, netted, burnt, built
over, a terrain change) are pruned weekly; handles are never reused, so a stale one is never
read.

**For the microphone (3G)**: `animal_report(tables, state, id) -> Option<AnimalReport>`
(also `Sim::animal_report`): `report_type` (the land form of a water form), `available` (it
has a card), `voice` *b* (the handle's low bit, as decided in step 0), `content` (health ≥
0.6 *h*<sub>max</sub> of its own type, exact in integers) and `food_types` *f*;
`food_types_present(tables, view, type)` (also `Sim::food_types_present`) is *f* alone: the
natural types with a live individual whose food groups meet the type's diet. The report
itself (θ, the tallies, the rating, the clips) is 3G's. `FoodCensus` is exported for tools.

Decisions:
- **Speed and turns** come from the definition read at load (`Speed`, default 1; `Turn` or
  `Loop` for *m*); a type with no definition moves at the original's unread speed 2. The
  mid-step formula is applied literally (NE/SE add *S* and cross at 48, SW/NW subtract and
  cross at 0), so a speed not dividing 24 would show the spec's overshoot; none ships.
- **Draw order** where the spec leaves it: a centre decision draws rand(3) first; a turn
  then draws rand(100) ≥ 10 only with a target, a coin only when level with it, else
  rand(100) < 50 ("< 50" is the +*x*/+*y* side, a level coin of 0 too). A flyer's decision
  is one draw. The fish draws its rand(3) before the conditions. Overpopulation draws only
  when *P* > *Q*. The near search draws its step, then its start; so does the wide search. A
  flyer draws the prey type, then the individual. Breeding: the season roll for every
  visited individual, then rand(*b* + 1), then (if short of food) the halving coin, drawn
  even when *n* = 0 (R13, `animals.md` question 1; before 3H the coin came first), and per young
  *x*, *y*, the form coin only when both forms are accepted and differ, the spawn's direction,
  then the health loss.
- **Exact arithmetic in integers**: the overpopulation chance as rand(100) · *Q* <
  100 (*P* − *Q*); the cold loss ⌊*g* · min(16, *c* − *T*) / 16⌋ (cold whenever *T* < *c*,
  even when that floors to 0, and then no feeding); feeding (2*e* − *a*) · *g* / *a*
  truncated toward zero. The prey draw is `rand(W)` on the 15-bit generator, so the spec's
  weight quirk above 32 767 happens by itself.
- **Fights**: the opponent is the first other non-visitor creature on the tile whose food
  groups meet the attacker's; the damage draw is made once an opponent is found, even if it
  is then capped to 0. Both losses are starvation.
- **Eating** lowers the individual's health, records predation on the eaten type, and kills
  any individual at 0 through `World::kill(id, Removal::Eaten)` (a dead plant then, which
  3A's revival handles; Garbage and the Garbage Dump are removed immediately, clearing their
  full footprint, per `hazards.md` §3 / R14). Other deaths are `Removal::Died`; a jumping
  fish vanishing is `Removal::Sim`.
- **Food marks** are the core's derived ones (`food.rs`): the eater's own groups are on its
  own tile, as in the original, so a cannibal-capable animal examines its own tile. Per
  `hazards.md` §3 / `animals.md` §9 (R14), a 5 × 5 Garbage Dump sets `GARBAGE_BIT` only on
  its anchor tile `(x₀, y₀ + 4)`, not on the other 24 footprint tiles.
- **The food-shortage halving** (`objects.md` quirks; `animals.md` question 1, answered by
  R13): the diet's balance is Σ (supply − demand) over the diet's groups 0–15 (14 and 15
  included, fish not) from the last census, kept as an unsigned 32-bit wrapping sum and
  divided, unsigned, by the type's live count when pass C reaches it; the quotient read as
  signed must be negative (`FoodCensus::short_of_food`), which only a lone individual with a
  negative balance gives. Heads halves the drawn *n*, rounding up.
- **Individuals that join a type during pass C** (born of the same type) are visited by the
  same pass, as for plants; newborns only use up a season roll.
- **No view rectangle** (no shell has sent `SetViewRect`, as in a script without `view`): no
  jumping-fish attempts and no draws. The fish types are found by special kind 11; the coin
  picks between them in table order.
- **The census before the first one**: empty, so in a park's first week flyers find no prey
  and foragers no cell pools.
- **The Net** needs nothing more than the core's removal (§16).

Tests: `animals/tests/` on a synthetic table with every field the rules read
(`tests/support.rs` builds it; `rng_where` finds a generator whose next draws are the ones a
test needs): walking per direction and speed, mid-step ticks drawing nothing, turns and their
timing with and without a `Turn` list, every passability rule (deep water, occupied land, the
map edge, paths on land, bridges), steering by target (both sides, level, the 10 %), flyers'
fixed turns and wrapping on all edges, the jumping fish's rules, a 4 000-tick walk over a lake
with a structure and a bridge; each health case and its tally (weak, overpopulation at 2*Q*,
1.5*Q* and *Q*, cold including a zero loss, disturbance), eating plants (and dead plants still
luring), garbage, prey creatures, fleeing a fire, fights (both ways, and against health 1),
flyers' prey, fish and insect pools, foragers' cell pools; breeding radius, forms on a lake,
the halving, old age; the census's populations, supply, demand, cells and totals, the cell
draw order with its row wrap; pixel to tile, fish spawning, the microphone facts, the save
section, and a whole park through the registry that is deterministic and survives Park >
Open. `sim-harness` runs `scripts/animals.sim` (`tests/animals.rs`, hash
`0x24fe_b125_efc9_4dce`): five years on the M4 map with a meadow of 42 flowers and shrubs,
two elms, water plants, two deer, three cottontails, a wolf, a robin, a hawk, a duck on the
sea, a bench with a path, and the view over the sea. The test re-runs it tick by tick and
checks that no non-flyer ever stands on a level outside its mask or on occupied land, that
flyers never change between up and down the screen, and that jumping fish appear (about 280,
at most 4 at once) only on water; by May '05 the cottontails have grown to about 90 while
the deer died out, and a dozen attracted species have come and mostly gone.

Open questions: none (`animals.md` questions 1 and 2 answered by R13: the halving as above;
the saved tallies in "Save format").

(3C re-recorded the animals scenario as `0x5b5c_4d45_6bb6_ae65`: the bench's visitor now
arrives and walks the meadow, drawing from the generator every tick, and on the new
trajectory the cottontails breed but don't boom (at most 4; the deer still die out).
Across other map seeds and bench rows the boom happens in about one run in eight with or
without visitors, so it was a lucky trajectory: `tests/animals.rs` now asks only that the
cottontails breed (more than the 3 placed). A plausibility check that doesn't depend on one
trajectory would be better; see the 3C hand-off. 3D re-recorded it as
`0x7212_ecd3_a953_3f69`: with the events subsystem's draws the cottontails die out before
breeding, so the test now asks that some species bred; see "Events and mail (3D)". 3E
re-recorded it as `0xd7b6_493c_2b34_6a22`: the disaster roll's weekly draws, no disaster
starts; the checks hold unchanged.)

### Visitors (3C)

`park-sim/src/visitors.rs` and `visitors/` (`visitors.md` R7; `objects.md` R4 for
footprints, entrances and the queue): the `Visitors` subsystem, **first** in the registry
(so park-wide 1 runs the litter before the plants' dead-plant pass). `pub mod visitors` in
`lib.rs`, since 3D and 3G call into it.

| Hook | Rule | Module |
|---|---|---|
| `place_arrival(VISITOR)` | §1a: a random structure type with a visitor draw and individuals (R1's pass order, a discarded draw first, the next position drawn right after each pick), a random individual of it, anchor + rand(7) − 3 per axis clamped to the map; (0, 0) or no such structure: 1 + rand(126) per axis; placed only on land that isn't occupied land, else lost. Other types: not taken | `arrive.rs` |
| `tick_species` (structure types of ordinary or award kind) | §5: arriving → in use (or leaving without a `Loop`) → passes of the loop, leaving with chance 1/`LLinger` at the end of each pass if there is an `Away` list → leaving → free, a visitor out on the exit tile. One entry per tick; `Reserved` waits | `facility.rs` |
| `tick_visitors` | §3–§4, every visitor in handle order: mid-step progress, turns of one tick then a still tick, the centre decision (on a joined path 94/100 follow it, else wander: 1/3 turn, else step), stepping rules and reservation, going in on a tile change | `walk.rs` |
| `park_wide(ParkWide1)` | §8: every visitor a week older, then 20/1000 a litter attempt on its tile (trash-can protection, one rand(1000)) | `litter.rs` |
| `species(A, GARBAGE)` | §8: Garbage regains its vigor (2) up to *h*<sub>max</sub> (15) | `litter.rs` |

**Park state** (the `visitors` save section): each visitor's age in weeks (count; handle
u32, age u32, ascending handles), the only per-visitor state the spec keeps that the core
doesn't (health 85 never changes). Rebuilt each week from the visitors present, so visitors
that went into a facility, were built over or drowned drop out; one with no entry is 0 weeks
old. Session state: none. A facility's state is the core's `InUse` on the object.

**For other subsystems** (`park_sim::visitors`):
- `rent_gazebo(world, individual, count) -> Rental` (3D's gazebo rentals, §1b): one draw
  for a random Gazebo (178) among its individuals, then per individual (*g<sub>x</sub>* + 5 −
  rand(10), *g<sub>y</sub>* + 5 − rand(10)) clamped to 1 … 126 until free land, at most 501
  draws (`RENTAL_TRIES`: the first tile and 500 redraws); the creation draws; then the
  Gazebo goes to arriving with colour set 0 (restarting if it was animating).
  `Rental::Placed` (pay the fee), `NoGazebo` (no draw, nothing happened) or
  `Failed { placed }`: an individual found no tile, so the rental stopped placing (those
  placed stay) and finished as usual, the Gazebo arriving; the fee is paid all the same
  (R13, `visitors.md` §1b; before 3H the Gazebo was left unchanged and nothing paid). The
  caller emits the rental's `FacilitySound` before calling and pays the fee; `individual` is `ObjectType::VISITOR`
  or the Deer (111) for the Deer Hunter's club. Rented animals get the attraction rules.
- `remark(world, id) -> Option<u32>` (3G's microphone, §9): 1000 + 100 *g* +
  rand(*c<sub>g</sub>*), *g* = colour set mod 4, *c* = (36, 16, 13, 9); `None` and no draw for
  anything but a walking visitor. 3G emits `Event::Remark`.
- `count(view) -> u32`: *V*, the visitors walking the park (§10), for the census and the
  disaster pressures. Visitors inside a facility aren't creatures and aren't counted; the
  year-end in `weekly.rs` counts the same way.
- Also `is_facility`, `protection` (trash cans), and the constants `GAZEBO`,
  `MERRY_GO_ROUND`, `MERRY_GO_ROUND_SOUND`, `TRASH_CAN`, `RENTAL_TRIES`.

Decisions:
- **Speed** comes from definition 30000 (`Speed 3`), 3 without one; the original's speed 2
  before a visitor is first drawn isn't reproduced (§6 allows it). Turns last
  max(⌊`Turn`/4⌋, 1) ticks, so one tick for the shipped visitor. The mid-step rule is the
  animals' literal one (+*x*/−*y* add, −*y* crosses at 48; +*y*/−*x* subtract, −*x* crosses at
  0).
- **Draw order** where the spec leaves it: on a joined path rand(100) < 94 first; wander
  draws rand(3) (0 turns); a turn's side is a coin (0: the −*x*/−*y* side); at a junction
  the coin for straight on is drawn only when there are side joins, the coin between two
  sides only when there are two. A leaving roll rand(`LLinger`) only when the type has an
  `Away` list.
- **A facility** is a structure (People Stuff, not a path or ground covering) with an
  entrance (`EntryTile`, else the record's). Stepping into its footprint is allowed only
  from the entrance tile and only while it is free; the step sets it `Reserved` in the
  walker's colours. On a **tile change** onto any structure's footprint the visitor leaves
  the park (`Removed`, cause `Sim`): a reserved one starts arriving in its colours (the
  Merry-Go-Round, 181, also emits `FacilitySound { 20085, 181 }`); anything else keeps its
  state and the visitor is lost (§5: only possible if a structure is built in its way while
  it walks). A reserved facility bulldozed or burnt meanwhile leaves free land and the
  visitor walks on; a reservation whose walker vanished stays for good (the quirk).
- **Which structures animate**: those of ordinary or award kind (so the facilities and the
  rented Gazebo); fires, the dump, kudzu and the aliens keep their `InUse` for 3E.
- **The exit**: `ExitTile`, else the entrance; the first matching row of §5 gives direction
  and progress; none matching or off the map: nobody comes out (the Gazebo). The new
  visitor is a new creature (`Spawned`) with both creation draws, then the facility's
  colours; it moves in the same tick (visitors move after structures).
- **Arrivals are placed with the attraction rules** (`OnAdded::Apply`; the visitor type has
  no record, so nothing happens). Loading a park doesn't re-queue a visitor for its
  structures (§1 "probably"): our saves keep the queue.
- **Litter**: refused on a tree stage whose offspring field is non-zero (dead or alive),
  Garbage, a path or any other structure; a plant otherwise (dead or alive) or Packed Earth
  is removed with `Removal::Sim` (no death, nothing tallied) before the Garbage is placed.
  Trash cans are summed in handle order. The Garbage spawn applies the attraction rules (it
  has none).
- **Garbage's regain** runs in pass A (the health pass), only for Garbage; the Dump's is 3E's.

**Reference comparison** (`ref-driver`, own root, 16 fps burst; screenshots deleted): a
Swingset with a three-tile path from its entrance, inside a moat of shallow water so the
visitor stays. Walking: 985–1 043 ms per tile (8 ticks); at the path's dead end a U-turn
took 5 frames from arriving at the centre to setting off (turn, still, turn, still), with
the fallback turn frames and mirroring of `animals.md` §6; along the path it went straight
in at the entrance. The swing: arriving 4 frames, then loop passes of 1 220–1 310 ms (10
frames; 3 and 6 passes in two visits), leaving 9 frames (the `Away` list shares its first
seven entries with the loop), and the visitor back on the entrance tile walking +*y* away,
in its colours, reaching the centre 6 frames later. The visitor arrived on the path within
three tiles of the swing in the week after it was built. All as the spec says and as the
port does (pinned by the unit tests).

Tests: `visitors/tests/` on the core's synthetic table plus the visitor's and the
facilities' definitions: eight ticks per tile in every direction with no draws between
centres, one-tick turns and the still tick, every stepping rule (water, bridges, coverings,
occupied land, the map edge, entrances, busy facilities, structures without an entrance),
quarter turns only when boxed in, a bridge walked end to end without falling off, the share
of time on a land path, the 1/3 wander turn, junctions; the visit's phases one entry per tick
and the visitor out with its colours and the exit row, the mean `LLinger`, no `Loop`, no
`Away`, reserved waiting, going in from −*y* (after the walk) and +*y* (at once), the
Merry-Go-Round's sound, a bulldozed reservation, a reservation kept for good, stepping onto
an unreserved structure, a rented Gazebo, visitors using a swing at the end of a path
through full ticks; arrivals within three tiles, uniform over types then individuals, the
fallback, lost arrivals, the corner tile; rentals (bounds, Deer, 501 draws and the draw
count, the Gazebo arriving after a failure); litter's ground rules, replacing a flower without a death, the draw rules, trash-can
arithmetic, the 2 % rate, a can keeping the area clean, litter on water, Garbage's regain;
remarks, ages and their save section, *V*. `sim-harness` runs `scripts/visitors.sim`
(`tests/visitors.rs`, hash `0xecb8_63a9_951a_bddc`; 3D re-recorded it as
`0xd103_1701_d18a_2e0f` for the events subsystem's draws and mail, 3E as
`0xf713_979a_e0cc_d55c` for the disaster roll's weekly draws): an all-land park with a cross of
paths, every shipped facility with its entrance on a path (MERRYMERRY for the
Merry-Go-Round), a bridge over a dug pond, a trash can, a gazebo and a bench a week for half
a year, to step 150. About 100 visits (11 of them to the Merry-Go-Round), 24–25 visitors
walking at the year-ends paying exactly 10 each ($240, $250, $250), 38 litter objects, none
within 8 tiles of the can, and every visitor on free land or a covering.

Open questions: none opened in `visitors.md`. The pending-sound slot is the shell's
(`park-game`, `reactions::FacilitySound`: played when a facility of the type is in use with
its anchor near the view, while the park view is up).

### Events and mail (3D)

`park-sim/src/events.rs` and `events/` (`events.md` R8; email money and gifts in
`clock-and-money.md` R1, rentals in `visitors.md` §1b): the `Events` subsystem, after hazards'
slot in the registry, and the public module `park_sim::events`.

| Hook | Rule | Module |
|---|---|---|
| `evaluate(Census)` | the census into `Evaluation::census`: counted species (natural, live, available or a tree stage) per category and climate rating, *Y* on each type's own 50-year values, visitors (`visitors::count`), Gazebos, hydrants, trash cans, Dirt Paths, *X* = 0; adds the collapsed species to *D* | `census.rs` |
| `evaluate(Rate)` | mail ratings in the sources' current order: promotion (`promotion_due`), boss reminders (coin), general mail (always during a disaster, else a coin), gazebo requests (`rand(12)` ≤ min(⌊*g*/4⌋ + 1, 10)), the two dead reminders 0 | `rate.rs` |
| `evaluate(Mail)` | the mail step: each source rated above 0, in the list's current order, picks and delivers at the top; the promotion raises the class at once (`Event::Promoted`); the general mail takes and clears the disaster note | `pick.rs` |
| `command(Mail)` | read-pay on the first close, Back/Leave/No read, Delete removes, Yes accepts (rental, gift, camping, nothing) and marks answered and read | `read.rs`, `entries.rs` |
| `cheat("EMAIL")` | accepts every Yes/No message, unmarked | `read.rs` |

Public API (`park_sim::events`): `asks(entry)`, `accept_of(entry)` (`Accept::{Rental,
Gift, Camping, Nothing}`), `rental_terms(entry)` (`RentalTerms`), `read_pay(entry)`,
`mail_date(calendar)` (`May. '00`), `deliver(world, entry)` (dated today, emits
`MailArrived`), `promotion_due(census, class, I)` (for Rizzo's promotion rating, `None` at
*N* = 0 or Elk), `is_counted(world, type)` (the census's counted species, for Rizzo's *Z*),
`MAIL_ON` (800,000, general mail's value in `rizzo.md` §5.7) and `PROMOTION_ON`
(1,000,000), and `Sim::deliver_mail(entry)` for tests and tools. Rizzo (3G) rates the same
sources' Rizzo side in its own `Rate` stage, after this one, so it can read the mail ratings
(general mail's Rizzo rating is drawn from its mail rating, `rizzo.md` §5.7).

Decisions:
- **Integer shares.** *G*/*N* ≥ 0.75, *I*/*N* < 0.33, *p* < 0.2 *V* and the like are
  compared exactly in integers (100 *G* ≥ 75 *N*, 5 *p* < *V*), which equals the original's
  floating-point test for every count that can occur.
- **Stale ratings** (`events.md` question 1, confirmed by R13): with *N* = 0 the promotion's
  mail rating is set to 0, and so is the gazebo requests' with no Gazebo, rather than kept
  from the last evaluation.
- **Yes only where it asks.** Yes on a message without Yes/No, or already answered (the
  buttons are hidden in the original), just marks it read.
- **Rentals** go through `visitors::rent_gazebo` (3C): the rental sound
  (`Event::FacilitySound` for the Gazebo) is emitted first, even with no Gazebo; the fee is
  paid on `Rental::Placed` and `Rental::Failed`; with no Gazebo the message still counts as
  answered. A rental whose individual finds no tile stops placing and finishes as usual: the
  fee is paid, the Gazebo arrives, and the Yes completes, answered and read (R13,
  `events.md` §4.5 and question 2; before 3H it paid nothing and left the message unread and
  unanswered).
- **EMAIL** goes on after a failed rental: nothing is aborted (`events.md` question 2).
- **Money**: read-pay and rental fees go to Eco Awards and the money with no cap
  (`World::set_money`, `MoneyChanged`), the camping fee to Park Revenue.
- **The terrain-hint transient** (Known transients): while a terrain hint is still pending
  at the mail step, the mail step runs the first time (the hint's extra chance of mail,
  `events.md` §1) and then at most once per 120 s of session time. Once Rizzo clears the
  hint when an appearance starts (in `Schedule`, before `Mail`), it is never pending at the
  mail step and the guard does nothing. Its state (the time of that mail step) is session
  state. `events/tests/flow.rs` shows both: an evaluation every tick, mail steps 960 ticks
  apart.
- **Draw order** where the spec leaves it open (sequences aren't reproduced): the general
  mail coin isn't drawn during a disaster, `rand(12)` not without a Gazebo; a promotion pair
  draws one coin, Duck → Owl none; the identification nag draws its second coin only when
  its condition holds.
- **Not here:** the voice clip of a boss message and the Yes/No buttons are the PDA's (it
  asks `events::asks`); the certificate code is drawn by the shell's generator
  (`parallel-work.md`, wave 3) and printing is wave 4, so nothing of §6 is in the sim.

Shell (`park-game`): the PDA's adapter uses `events::asks` and `events::mail_date` in place
of its local helpers; the new-mail flag (`park/extras.rs`) checks every 5 s only while it
isn't flashing (a check that fell due during a flash runs as soon as it ends), and the size
it last saw lives in `Common::mail_seen` for the program run, so a loaded park with more mail
than the last mailbox flashes too (`events.md` §5).

Tests: `events/tests/` on the core's synthetic table plus a species of each category (some
with the retail numbers the mail conditions name), a fair and a poor flower, the Gazebo,
trash can and hydrant: the census's counts and exclusions (cardless types, water forms, dead
plants, structures), *Y* and *D* on written histories, the promotion criteria at every
class and edge, the ratings' odds (boss ½, gazebo (*k* + 1)/12, general ½ or always), every
pick and condition of groups A and B, the disaster notes, the mail step's order (the
gazebo request on top, Rizzo's sort reversing it) and trimming, read-pay once by every
route, every message type's Yes, rentals with visitors and deer, a rental without a Gazebo
and one that finds no tile, EMAIL twice, `deliver_mail`, mail only at evaluations and about
a third of them in an empty park, a promotion through the registry (with its unlock, its
payment and the class saved), the hint transient, the session state, and a mid-run open.
`park-game`'s `tests/pda.rs` delivers "Overnight camping" and answers Yes through the Email
page. `sim-harness` runs `scripts/mail.sim` (`tests/mail.rs`, hash `0xf7c8_fb4a_6152_dd90`;
3E re-recorded it as `0xfc1a_7f1b_506a_f751`, see "Hazards (3E)"): four years on the
M4 map with three good species per category and a Gazebo, then two to four more per
category and ten identifications. The first evaluation promotes the park to Duck (26 or
27, read for $2,500) and brings a camping permit and a rental request (both answered Yes:
$80, 32 visitors around the Gazebo and its fee); the evaluation after the paused three
minutes promotes it to Owl (29); ten evaluations bring thirteen messages (gifts, a rental
request, general mail), never the dead reminders.

Open questions: none (`events.md` questions 1 and 2 answered by R13: stale ratings as the
port had them; the failed rental changed in 3H).

Scenario checks moved by the events subsystem's draws (its ratings and picks draw at every
evaluation, and mail answered Yes changes the park): M4, plants, animals and visitors hashes
re-recorded (below and in their sections). Two plausibility checks held only on their old
trajectory and were loosened, not re-tuned (`parallel-work.md`, Scenario checks): the
animals scenario's cottontails die out before breeding on the new trajectory (before 3C,
shifting 3B's trajectory by 0–5 draws at the first evaluation failed 3B's checks in four of
six runs: the cottontail boom in three, the deer dying out in one), so `tests/animals.rs`
asks that some species bred (a weekly count rising by two or more, which arrivals can't do); and the
visitors unit test of a swingset in the full tick asks for at least three visits in 4000
ticks instead of more than five.

### Hazards (3E)

`park-sim/src/hazards.rs` and `hazards/` (`hazards.md` R9; kudzu's spread is 3A's,
`plants.md` §8; fleeing fires is 3B's): the `Hazards` subsystem, between animals and events
in the registry. Its only state is the four disaster pressures, session state (`f64`, saved
as bits by `save_session`): zeroed by `new_park`, fresh after `Sim::load`, kept by
`Sim::open` and `NewMap`, hashed. No Disasters is the core's (`SetNoDisasters`, park state).

| Hook | Rule | Module |
|---|---|---|
| `disaster_roll` | §1: pressures grow (constant, then each product, one rounding each; *V* = `visitors::count`, live Campfires, Garbage and Pelicans), clamp (fire, kudzu's jump, aliens, dump), `rand(4)`, the case's test; case 2 also makes the alien test; a pressure resets when its test passes | `roll.rs` |
| `command(StartDisaster)` | §1: any disaster at once, paused, with No Disasters, on top of others; the aliens refuse while an Alien Tile exists (after the picture draw) | `hazards.rs` |
| `tick_species(190–192)` | §2: each fire in handle order, noting the next before it acts; `rand(10)`, `rand(18)` burn-out to Charred Ground, else a neighbour; the loop frame in `InUse { Using, frame }`, `rand(LLinger)` at each wrap | `fire.rs` |
| `species(A, 189)` | §3: the Dump regains its vigor in health up to its max | `dump.rs` |
| `cheat` | §6: HIALIENS, CATSNDOGS, SDI, PAVEME (each emits `Event::Cheat`) | `cheats.rs` |

Starts (each emits `Event::DisasterStarted` and sets the session's disaster note, which 3D's
general mail takes, only when the disaster actually happens):
- **Fire** (`fire.rs`): up to 300 tries of the species scan (one discarded draw, positions
  drawn without repetition, the next drawn before the taken type is examined) over tree,
  shrub, grass/flower and people-stuff types with a live individual (not Dirt Path, awards,
  fires, Charred Ground, Trash Can, Fire Hydrant; Packed Earth may be chosen and fails), a
  random live individual, its anchor tile lit. Lighting: land, a fixed object, the hydrant
  draw `rand(1000)` ≥ *P* (made for every such tile, firebreaks included), then a type that
  burns. A structure burns whole, its footprint taken column by column (smallest *y* first in
  each), creatures removed (`Removal::Fire`), one fire per tile, 191 for shrubs, 192 for
  trees, 190 otherwise.
- **Kudzu** (`kudzu.rs`): the same scan over shrubs and grasses/flowers (not Kudzu, Charred
  Ground); a random live individual converted if on land (`Removal::Sim`, then the kudzu with
  the attraction rules, as 3A's spread does). Started even if it stood on water; nothing with
  no qualifying species (`hazards.md` question 1).
- **Garbage Dump** (`dump.rs`): 100 tries of a corner `rand(128 − (f − 1))` per axis, *f* the
  record's footprint (5); every tile land and not occupied; the square's objects and
  creatures removed (`Removal::Disaster`), the dump placed, 20 + `rand(20)` Rats at
  (*x*₀ + 6 − `rand(12)`, *y*₀ + 10 − `rand(12)`) clamped, redrawn until land and not
  occupied, each a new individual (direction draw, attraction). After 501 refused positions
  the remaining rats are dropped quietly (`hazards.md` question 2).
- **Aliens** (`aliens.rs`): picture `rand(10)` (HIALIENS: 10 + `rand(16)`), from
  `Tables::alien_pictures` (core, below); each opaque pixel's tile in row order loses its
  fixed object (whole structures, fires, the dump) and gets an Alien Tile; creatures are
  removed on land only. A missing or empty picture starts nothing.

Decisions:
- **Removal causes**: what fire takes is `Fire`; a fire burning out, kudzu's victim, SDI and
  PAVEME are `Sim`; the dump's square and alien tiles' victims are `Disaster`.
- **Attraction** (`OnAdded`): rats, CATSNDOGS's species and kudzu apply it (new
  individuals); fires, Charred Ground, the dump, Alien Tiles and PAVEME's Packed Earth don't
  (their records attract nothing and draw no visitor, so it changes nothing).
- **Fire animation**: definitions are read at load, so the spec's open case (a draw every
  tick before the definition is read) doesn't arise. A fire starts at loop entry 0 and
  advances after its spread step, also on the tick it was created if it is visited then.
- **The Water tool** needs nothing here: fire and the dump are land-only in the data, so the
  core's level change removes them (no Charred Ground); Alien Tiles accept every level and
  stay. The bulldozer's refusal of fire and the dump is the core's.
- **Fire ambience and Rizzo**: the shell's (below) and the core's (Rizzo's try is forced idle
  while a fire burns).

Core changes (flagged, own commit): `Tables::alien_pictures` (`AlienPicture`, the tiles of
sprites 14000–14025 read by `from_game_data`; empty in hand-built tables), `mod hazards` and
the registry line; `tests/cards.rs`'s "not yet a cheat" check uses a non-word now that PAVEME
is one.

Shell (`park-game`, flagged edits): the Disasters menu (`park/menu.rs`): the four items send
`StartDisaster`, checked while their disaster is in progress, and No Disasters toggles
`SetNoDisasters`, checked while set; `park/reactions.rs` maps `DisasterStarted` to 4000–4003
for commands and (new `tick_sounds`) for ticks, which `park.rs` plays; `sound.rs` loops 2005
while any fire burns and background sounds are on (`Sounds::set_fire`, called every frame
by the park view; it follows Sound Off, Background Sounds Off and the park view leaving).

Tests: `hazards/tests/` on a synthetic table with every type the rules name (retail
numbers) and 26 tiny alien pictures: pressure arithmetic bit for bit, the clamps and kudzu's
jump, the counts, each case, a failed and a passed test with nothing to burn, the
dump-then-alien case (and both starting in one roll), the core's gates (No Disasters, pause,
a disaster in progress), the pressures' lifetime (open, new map, new park, load, hash); what
burns and what doesn't (with the hydrant draw counted), dead plants, a structure's footprint
order and its creatures, hydrant protection values, the start (empty park, water plants and
Packed Earth only, a tree), the mean lifetime of an isolated fire (≈ 180 ticks), spreading,
the visiting order (a new fire of the type visited unless its creator was last; a tree fire
lit by a ground fire visited the same tick through the core's creature tick), the loop's
wrap and its linger draw, the Water tool and the bulldozer, menu fires while paused and with
No Disasters; the dump's square, rats and note, no room, rats with no room, the regain and
the Water tool on the dump; kudzu on a flower, a shrub, water, with nothing to take, and its
spread through 3A's rules; alien pictures over structures, fires and water, the refusal, the
menu's and HIALIENS's picture ranges, SDI; CATSNDOGS, PAVEME; and a fire's note reaching 3D's
mail. `park-game`'s `tests/disasters.rs` drives the menu headless: each item with its sound
while paused, the fire loop, No Disasters. `sim-harness` runs `scripts/hazards.sim`
(`tests/hazards.rs`, hash `0x2611_7d3e_92ae_e5e1`) on the M4 map: a grove of 40 elms with a
strip of daisies and a swingset, a path firebreak, shrubs round a Fire Hydrant; a menu fire
burns 37 elms, 14 daisies and the swingset over about 20 weeks and leaves 55 Charred Ground,
the path and the hydrant's shrubs untouched; then a dump with its rats, kudzu started in a
meadow planted after the fire and spreading through it, and an alien picture of about 700
tiles. The test re-runs
each disaster from the state before it and checks what holds for any run: fires only on
land, never on the path or within the hydrant's full reach, burnt out within the phase,
Charred Ground left; a 5 × 5 dump with 20–39 rats in their square and none on the heap;
kudzu's note; the aliens' tiles exactly one of pictures 0–9, and a second invasion refused.

Scenario checks moved by the disaster roll's weekly draws (no random disaster starts in any
of them): M4, plants, animals, visitors and mail hashes re-recorded. The mail scenario's
promotion to Owl held only on its old trajectory (on the new one a young plant dies before
the evaluation after the identifications, and the park stays Duck), so `tests/mail.rs` now
asks for Duck or better, with entry 29 exactly when the class is Owl; loosened, not
re-tuned (`parallel-work.md`, Scenario checks).

Reference comparison (`ref-driver`, own install root, one run): a new Easy park, WARBUCKS,
paused, 40 American Elm saplings planted as a solid block, Disasters › Fire, unpaused, a
screenshot a second. The reference lit one sapling; by 20 s about half the grove burned, the
whole block (all 40 tiles) became Charred Ground, and the last fire went out 115 s after
the start; an isolated sapling one tile off the block was untouched. The port on a 10 × 4
block of saplings (20 seeds): the whole block burns in 15 of 20 runs (35–40 fires, the rest
being map seeds that put tiles on water), the fire dies at once in 3 (one or two fires,
which burn out before spreading: 1/18 per acting tick), and a full burn lasts 68–142 s
(median about 100 s) with fires living 16–27 s on average (spec: 22.5 s). The reference's
115 s sits inside that range; one reference run can't test the early burn-out odds.

Open questions: none (`hazards.md` questions 1 and 2 answered by R13: no note without a
qualifying species, and "stop quietly" is what the original does after 500 refusals; it
makes one more unchecked position draw first, which the port doesn't).

### Rizzo (3G)

`park-sim/src/rizzo.rs` and `rizzo/` (`rizzo.md` R10; the census of `events.md` §2, the
tallies of `plants.md` §11 and `animals.md` §13, the report rules of `animals.md` §15,
remarks of `visitors.md` §9): the `Rizzo` subsystem, **last** in the registry (after
events, whose mail ratings general mail's Rizzo rating is drawn from). The shell side is in
[`game-shell.md`](game-shell.md), "Rizzo (3G)".

| Hook | Rule | Module |
|---|---|---|
| `evaluate(Census)` | after the events census: *Z* += counted species whose newest 50-year point is 0 after nine ≥ 2; *H* += natural types with a live individual and a starvation tally above 0 | `rate.rs` |
| `evaluate(Rate)` | the Rizzo rating of all eleven sources in the list's order (§5): jokes `rand(20)`, advice (terrain mode while a hint is pending), promotion (0 at *N* = 0), nature facts, boss, getting started, trampling, general mail (kept during a disaster and 2 times in 3, else the mail rating 2 in 3, else 0), gazebo requests (kept with no Gazebo), the dead reminders 0 | `rate.rs` |
| `evaluate(Schedule)` | §1: *c* + 1; a try starts when *c* is a multiple of *k* or a hint is pending, Rizzo is on and the try idle: *c* ← 0, peeking, tries 0, the idle timer restarts, the hint is cleared | `schedule.rs` |
| `evaluate(Pass)` | §1–§2: waiting until the session clock is past the retry time (then peeking, or after six tries *k* ← min(*k* + 1, 5) and idle); peeking: off the park view a failure, else `rand(3)`, `rand(5)` and `Event::RizzoPeek`; both count the try and wait 6 s from this pass; appearing: *k* ← 2, the appearance is built and emitted, the idle timer restarts, the hint is cleared, idle | `schedule.rs`, `appearance.rs` |
| `evaluate(Rerated)` | RIZME (§11): a bottom appearance from the fresh ratings, the try left alone | `rizzo.rs` |
| `command` | `Microphone` (§10): a visitor's remark (`visitors::remark`), Kudzu (`MicKudzu`), a plant's or animal's report (`MicReport`); `RizzoPeekEnded { clicked }`; `RizzoDone` | `mic.rs`, `rizzo.rs` |
| `cheat("RIZME")` | asks for a re-rating; `Event::Cheat` | `rizzo.rs` |

**Park state** (the `rizzo` save section): the line usage records (§4), by clip: count;
clip u32, uses, period, period counter, maximum uses (u8 each). New and Open start from the
park's own (a new park none). **Session state** (`save_session`): whether the last rating
was in terrain mode, whether a peek was shown at the last pass, the last peek's side, which
appearance the shell is playing (the scheduler's or RIZME's), a pending RIZME. *k*, *c*,
the try, *Z*, *H* and the ratings are the core's (`Evaluation`).

**Appearance** (§3, §6): the line limit (`rand(5)`), the stable sort, the walk asking each
source rated above 0 for a line (pick lists in `lines.rs`, the nature facts in `facts.rs`,
records in `usage.rs`; conditions and their draws are evaluated before the record is
consulted), with the first line three discarded draws and `rand(32768)` for greeting,
farewell and exit; then the snack roll (bottom only, `rand(30)`, a coin for the scene) and
per later line `rand(3)` for a filler and `rand(14)` for which. `Appearance` carries the
snack and the fillers (a core change, flagged: `SnackScene`, `Appearance::{snack, fillers,
with_snack, with_fillers}`).

Decisions:
- **The sim doesn't wait for the shell.** A peek counts as ignored when it is emitted (the
  try is already waiting, its retry 6 s from the pass); `RizzoPeekEnded { clicked: true }`
  before the next pass turns it into an appearance, a later answer is ignored. An appearance
  ends, for the scheduler, when it is built (the try is idle, the hint cleared); the shell
  plays it while no ticks run, and `RizzoDone` restarts the idle timer (after a scheduled
  one only) and clears the hint again. So a sim nobody answers (`sim-harness`, a script that
  never says `peek-ended`) sees every peek ignored, as an unattended original does; the shell
  sends `Elapsed` for the stall before its answer, so the idle time and the retries see the
  time Rizzo was on screen.
- **One state change per pass, but a retry falls through:** a waiting try whose time has
  come peeks on the same pass, so peeks come 49 ticks (6.125 s) apart without a shell,
  about 6.1 s apart with one (the stall's `Elapsed` moves the clock).
- **The terrain hint** is "pending" for the ratings at three refusals (`HINT_AFTER`)
  whether or not Rizzo is on (only RIZME can then read it); the core forces evaluations only
  with Rizzo on. With the hint cleared at the start of a try, 3D's mail guard ("Events and
  mail (3D)") never finds it pending at a mail step and does nothing; it stays as written.
  Its test now runs with a registry without Rizzo.
- **Promotion at *N* = 0**: its Rizzo rating is 0, as its mail rating (R13, `rizzo.md`
  question 1; before 3H it was kept, starting at 1, so an empty park could hear 5004).
- **The terrain hint** is cleared when a scheduled try starts, when its appearance is built
  and when it ends (`RizzoDone`), and by the Advice pick whenever it runs in terrain mode
  (which also zeroes the refusal counter), in any appearance whose build reaches Advice,
  RIZME's included. RIZME's end clears nothing (R13, `rizzo.md` question 2; before 3H it
  did).
- **The microphone**: a plant's voice *b* is its handle's low bit, as for animals; a tree
  stage reports as its mature tree (name, availability, tallies) with its own health; θ is
  0.2 × *U* computed in double and rounded to single precision; the content extra line's
  "good" is the card rating for the park's climate. A natural type with no card, a
  structure, or a facility in use says nothing (the shell's 20010 still plays).
- **Draw order** where the spec leaves it: ratings in list order after the mail ratings;
  general mail draws `rand(3)` (kept unless 0) then `rand(3)` (< 2 the mail rating); getting
  started's coin picks 2000 on heads, 2001 and 2004 likewise; a snack's coin picks `PICTEE`
  on heads; trampling's `rand(3)` before its walk; the 2606/2607 coins only with four
  messages or more.

Tests: `rizzo/tests/` on the core's synthetic table plus the species the facts and the
report name: the scheduler (the first try at the third evaluation with peeks 49 ticks
apart, *k* 3 → 4 → 5 → 5 over 18 evaluations, a clicked peek and *k* = 2, a late answer,
other screens, fire eating a due appearance and abandoning a try, Rizzo Off, the terrain
hint's try and its 2100 line, the storm during a try without mail, the idle timer, RIZME off
and in a fire and during a waiting try, records across New and Open); every source's rating;
the records (periods, uses, first limits, the save section); every pick list; building
(order, limit odds, the greeting draw after three discards, all twelve greeting–exit pairs,
snack and filler odds, no line); every microphone branch. `sim-harness` runs
`scripts/rizzo.sim` (`tests/rizzo.rs`, hash `0xb782_4665_ee76_3abb`): five species on the
M4 map, an ignored first try (six peeks), a clicked peek at the seventh evaluation (7005
among the lines), a terrain hint (three Water Lilies) with its peek at once and 2100 first,
the microphone on a new deer and on the elm, RIZME, a try failing on the PDA, a year with
Rizzo Off, and a last ignored try; the test checks each phase's events.

Scenario checks moved by Rizzo's draws (ratings at every evaluation, tries skipping mail
steps and clearing hints): M4, plants, animals, visitors, mail and hazards hashes
re-recorded. Loosened, not re-tuned: plants' elm pair (both died on the new draws; one
reaching maturity and one dying is checked); animals' "nothing at 200" (the cottontails
boom to about 390, 3C's one-in-eight boom) became a runaway bound of 1,000; M4's year-end
money (the bench's visitor sits on the bench at the year-end on the new draws: 19,370 or
19,380); the core's climate-events test ignores mail and peeks; 3D's mail-odds test runs
with Rizzo Off (one tick per evaluation would keep tries waiting across evaluations); the
harness's statement test expects no message.

Open questions: none (`rizzo.md` questions 1–4 answered by R13; 3 and 4 are the shell's,
`game-shell.md` "Rizzo (3G)").

### Wave 3 sync with R13 (3H)

R13 answered wave 3's questions from implementation (commit `c0947f9`, "Answer (R13,
2026-11-30)" and the corrections "cross-check with R13" in `plants.md`, `animals.md`,
`events.md`, `hazards.md`, `objects.md`, `visitors.md`, `pda.md` and `rizzo.md`). What changed
in the port (task 3H):

| Answer | Change | Where |
|---|---|---|
| `events.md` §4.5, Q2; `visitors.md` §1b | a rental whose individual finds no tile (the first tile and 500 redraws) stops placing, then pays, sets the Gazebo arriving, and the Yes completes | `visitors/arrive.rs`, `events/read.rs` |
| `animals.md` §13, Q2; `plants.md` §11 | the running total *U* isn't saved: 0 after a load or an open until the next final pass (θ = 0, no census marks); save version 5 | `save/park.rs`, `save.rs` |
| `animals.md` Q1 | the halving coin after rand(*b* + 1), even when *n* = 0; the exact unsigned quotient | `animals/breeding.rs`, `animals/census.rs` |
| `rizzo.md` §5.5, Q1 | the promotion's Rizzo rating is 0 at *N* = 0 | `rizzo/rate.rs` |
| `rizzo.md` §1, §5.2, §11, Q2 | RIZME's end doesn't clear the terrain hint; the Advice pick in terrain mode does (and zeroes the counter) | `rizzo.rs`, `rizzo/lines.rs` |
| `pda.md` Park Census, Q4; §10, Q8; §1, Q9 | the census sort; Play Again resets; the arrow repeat and the track click | `pda.md` (design) |
| `rizzo.md` Q3, Q4 | the snack scene's leftover and its dismissal | `game-shell.md` "Rizzo (3G)" |
| `animals.md` Q2 | `NSPC`'s cause tallies | `docs/formats/prk.md`, `park_formats::prk::Species` |

Answers that confirmed the port: `events.md` Q1 (stale mail ratings), `hazards.md` Q1 (no
kudzu note without a species) and Q2 (rats stop quietly; the original's one extra unchecked
draw isn't made), `plants.md` Q2 (no plant on developed land) and Q3 (grazing holds back
elm saplings), `pda.md` Q1–3 and Q5–7 (lists, alignments, the email header).

Scenario hashes re-recorded: every one for save version 5. M4 (`0x4376_86b4_d76f_ec6f`, play
unchanged, see "sim-harness"). Visitors (`0x8b07_df95_6a6f_bce3`): the park has no natural
species, so the promotion's Rizzo rating is 0 instead of 1, which re-sorts Rizzo's sources
from the first evaluation. Plants (`0x6e74_9565_3d18_2d02`), animals
(`0x13c7_c3e2_4bb8_a125`), mail (`0xd942_d261_de40_825d`), hazards (`0xb44a_51bd_2d63_af38`)
and Rizzo (`0x5c6f_1f56_65db_49d6`): the halving coin's new place shifts the draws as soon
as a lone attracted arrival breeds short of food (checked by reverting the change: these
five then match the old play). Loosened, not re-tuned: the mail scenario's mailbox at the
end (at least 3, was 6: 5 on the new draws, 3 to 5 across map seeds where the park is
promoted) and the plants scenario's seeders (at least 5 live of each, was 50, 50, 10 and 5:
the grazed blueberries are down to 10 on the new draws, and bluebells end anywhere from 12
to 300 across map seeds).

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
  the count. 3S added the species the hint names (`HintCounter::species`,
  `Sim::terrain_hint_species`): the card last refused on land, kept when Rizzo clears the
  count, reset with the count by a natural success, and saved.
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

## Save format (version 5)

Little-endian throughout; counts are u32; strings are a u32 length and UTF-8 bytes. Enums are
stored as their index in declaration order (`Difficulty`, `Climate` in setup-screen order,
`Vegetation`, `RangerClass`, terrain level land 0 / shallow 1 / deep 2).

| Part | Contents |
|---|---|
| header | `SPRK`, version u32 = 5 |
| sim | seed u32, generator state u32, tick in week u32, park open u8 |
| hint | has-last u8, last tile state (level u8, edges u8, moist, developed, occupied u8 each), count u32, last refused species u16 (0 none) |
| arrivals | count, type u16 each, newest (next to arrive) first |
| park | name, difficulty u8, climate u8, step u32, temperature i32, vegetation u8, cold level u8, money i32, the 7 budget lines i32 (panel order), ranger class u8, layers u8, BEAUREGARD u8, paused u8, No Disasters u8, start origin 2 × i32 |
| terrain | 16 384 bytes, row-major: bits 0–1 level, bit 2 clear, bit 3 moist, bits 4–7 edge mask |
| objects | next handle u32; count; per object in handle order: handle u32, type u16, anchor x u8 y u8, footprint u8, dead u8, joins u8, in-use u8, colour set u8, phase u8 (0 arriving, 1 in use, 2 leaving, 3 reserved), frame u8 (the last three 0 when free) |
| creatures | count; per creature grouped by tile (row-major) in arrival order: handle u32, type u16, tile x u8 y u8, progress u8 (0–48), motion u8 (0 walking, 1 turning), direction u8 (walking: 0 NE, 1 SE, 2 SW, 3 NW) or turning state u8 (1–8), turn tick u8 (0 when walking), has colours u8, colour set u8 (0–107) |
| individuals | count; handle u32, health u8, age u32 |
| identified | count; type u16 each, ascending |
| graph slots | 5 × type u16 (0 empty) |
| mailbox | next id u32; count (at most 19); per message newest first: id u32, entry u16, step u32, read u8, answered u8 |
| histories | sample counter u32; count; per type with any non-zero entry, ascending: type u16, then rings *A* (50), *B* (40), *C* (25), *D* (40), *E* (25) of u32, each newest first |
| tallies | count; per type with any non-zero value, ascending: type u16, weekly sums 5 × u32, running values 5 × f32 bits (causes in order climate, water, disturbance, predation, starvation); the running total *U* isn't saved (version 5) |
| subsystems | count; per subsystem: name, length u32, its park state |

Loading checks the magic and version, every enum and flag, tiles on the map, footprints free
and handles unique and below the next handle, and refuses trailing bytes or a subsystem
section no registered subsystem claims. A later version bumps `SAVE_VERSION` and either
converts or refuses older saves. Version 2 (2F) refuses version 1 saves, version 3
(2I) refuses version 2, version 4 (3S) refuses version 3, and version 5 (3H) refuses
version 4: there is no converter, since they only existed during development. Version 4 also
checks message ids (unique, below the next id), at most 19 messages, types in ascending order
without 0 in the new sections, and finite floats.

Version 5 drops the tallies' running total *U*. The original doesn't save it (R13,
`animals.md` §13 and question 2, `plants.md` §11): a saved park keeps each type's running
cause values and the current week's sums, and loading clears every tally and restores those,
so after a load or an open *U* is 0 until the next final pass folds a week into it. Until
then θ = 0.2 · *U* = 0 for the microphone (every non-zero cause qualifies) and the census
shows no marks. (3S had decided to save *U*.)

Version 3 dropped the MERRYMERRY flag and the free units, which are session state (see
Placement and Money, cards and cheats). `Sim::state_hash` hashes the save followed by the
session (3S): the free units (count, type u16 + units u16 each, in type order), the core
`Session` (`Session::write`: clock, *I*, note, Rizzo, screen, view rectangle, stamps,
MERRYMERRY, the evaluation state; not a format anyone reads back), the subsystems'
session sections (count; name, length u32, bytes), then (version 5) the tallies' running
totals (count; type u16, *U* f32 bits, in type order), which the save leaves out but the
state still holds.

### `.PRK` import (M8)

`park-sim/src/prk_import.rs` (`docs/formats/prk.md`, wave 4 task 4A): imports original SimPark
`.PRK` saves through `Sim::import_prk(&Park)`, `Sim::open_prk(&[u8])`, and
`Sim::open_any(&[u8])` (which checks for the `FFIM` magic of `.PRK` and otherwise delegates to
`Sim::open` for `.spk`). All three follow `Sim::open`'s session rules (on error the sim is
unchanged; session clock, free units, screen, view rectangle, Rizzo on/off and subsystem
session state carry over; park age and idle time restart, the census goes stale, MERRYMERRY
and any pending disaster note are cleared, and *I* increases by the imported park's identified
species).

Chunk mapping:
- **`MAP `**: checks 128 × 128; restores climate, vegetation state (1 green, 2 autumn, 3
  winter), ranger name, and terrain bytes (kind, moist — always set on water — and water edge
  masks preserved as stored; land high bits cleared on `Terrain` since occupied and developed
  states are derived from placed structures and paths).
- **`STAT`**: restores the 7 budget lines, money, RNG state (`seed` and `rng`), calendar step,
  temperature, ranger class (card unlocks re-applied automatically via `cards::available`),
  and difficulty. Recomputes `cold_level(temperature)`, resets `tick_in_week` to 0 and
  `no_disasters` to false, unpauses the clock (`interface.md`), and picks `start_origin` via
  `mapgen::start_origin`.
- **`CRET`**: restores plants (including dead plants by flag `0x80` at health 0), animals
  (reset to `PROGRESS_CENTRE` with `World::start_motion`), paths (join mask from `state >> 4`),
  structures with footprints recomputed from `Tables` + anchor, structures in use (`state == 2`
  → `UsePhase::Using` with the saved visitor colour set 0–107), and hazards/specials (fires
  looping in `UsePhase::Using`, Garbage and Garbage Dump with `Individual`, Kudzu, Alien
  Tiles).
- **`PERS`**: restores visitors (type 0) with colour set 0–107 at `PROGRESS_CENTRE`, and syncs
  non-zero visitor ages into the `visitors` subsystem.
- **`NSPC`**: unwraps all five population history rings from each ring's `position` into
  newest-first order (`histories.samples` = max `weeks`); maps the 5 cause tallies (running
  finite `f32` and weekly `u16`) from `.PRK` order (climate, disturbance, water, starvation,
  predation) to `Cause` order (climate, water, disturbance, predation, starvation) with running
  total *U* = 0 (R13); marks bit 0 of `flags` as identified and adds to session *I*.
- **`EML `**: drops messages with `fields[1] != 0` (deleted), reverses oldest-first into
  newest-first `Mailbox` (trimmed to 19), preserving `entry`, `read`, `answered`, and the
  parsed `"Mon. 'YY"` arrival date.
- **`GRAF`**: restores the 5 population-graph slots.

Tests: `crates/park-sim/tests/prk_import.rs` covers every chunk, ranger-class unlocks,
all climates, mailbox trimming, visitor age syncing, error atomicity, multi-year ticking with
`ParkView` invariant checks and `.spk` round-trips, and an optional `SIMPARK_PRK_DIR` sweep
over real saves.

## sim-harness

`crates/sim-harness`, a binary with a library (so tests drive it in-process):

```
sim-harness [--game-dir DIR] run SCRIPT [OPTIONS]    # run a script
sim-harness [--game-dir DIR] replay LOG [OPTIONS]    # run a recorded log (checks its hash)
sim-harness [--game-dir DIR] open FILE [--weeks N] [OPTIONS]  # open a .PRK or .spk save
sim-harness [--game-dir DIR] m4 [OPTIONS]            # the built-in M4 scenario
sim-harness show-m4                                  # print the M4 script
OPTIONS: --seed N  --dump none|events|week|tick|species  --full  --terrain  --out FILE  --record LOG
```

**Script syntax.** One statement per line; `#` starts a comment; words are separated by
spaces, and double quotes group a word with spaces. Types are an object-table number or the
record's exact name in quotes; handles are a number or `last` (the last `Placed` handle).

| Statement | Effect |
|---|---|
| `seed N` | the seed for `Sim::new` (decimal or `0x` hex); only before the first sim statement; default 1; `--seed` overrides it |
| `open PATH` | open a `.PRK` or `.spk` saved park into the current session (`Sim::open_any`) |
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
| `expect money\|step\|objects\|creatures\|evaluations\|mail\|identified N` | fail unless the value is N (`identified` is *I*) |
| `elapse MS` | `Command::Elapsed` |
| `touch` | `Command::Touch` |
| `screen park\|map\|pda\|other` | `Command::SetScreen` |
| `view X Y W H` | `Command::SetViewRect`: origin tile, size in pixels |
| `disaster fire\|kudzu\|dump\|aliens` | `Command::StartDisaster` |
| `no-disasters on\|off` | `Command::SetNoDisasters` |
| `rizzo on\|off` | `Command::SetRizzo` |
| `peek-ended clicked\|ignored` | `Command::RizzoPeekEnded` |
| `rizzo-done` | `Command::RizzoDone` |
| `mail ID leave\|back\|delete\|yes\|no` | `Command::Mail` |
| `identify TYPE` | `Command::Identify` |
| `climate NAME` | `Command::SetClimate` |
| `graph-slots TYPE…` | `Command::SetGraphSlots`: up to five, `-` for an empty slot |

**Output.** `--dump week` (the default) writes one summary line per date change; `tick`
one per tick; `events` only the commands and events; `none` only `dump` statements;
`species` (added by O3b) one population line per date change and nothing else:
`step 61 Apr '01 | Am Elm (sap) 6 | CtnWd (sap) 1+2d | … | visitors 0 | in-use 0` (every
type present in type order, live count, `+Nd` dead plants, walking visitors, structures in
use), which lines up with the population histories of the original's saves (`park-tool prk
--histories`). Commands
are echoed as `> place 3 52 54` and events follow, indented. A summary line reads
`tick 40 step 18 May '00 w2 money 14370 temp 103 veg Green cold 0 objects 9 creatures 0
queue 5 evals 1 hash a2d5…`. `--full` writes the full state instead: park, date, climate,
money and budget, free units, flags, generator, arrival queue, the session (clock, *I*,
Rizzo, screen, view, idle time, park age, disaster note), the evaluation (count, next,
census staleness, try state, *k*, *c*, *D*, *Z*, *H*), the sources with their ratings, the
census, No Disasters and the hint's species, identified species, graph slots, the mailbox,
the history counter with each sampled type's newest values, the tallies (the running values
print in Rust's shortest round-trip form), every object and creature (with health and age),
terrain counts, `--terrain` adds the map (`.` land, `~` shallow, `#` deep), and the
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
scenario's play is unchanged (same money, objects and dates). 3S re-recorded it
(`0x3475_9abb_3b2e_a4b4`): save version 4 and the session in the hash, passes A–D drawing
every type (more draws), and the weekly arrival, which now places the attracted species
(by step 50 a Nuthatch, an Eagle, a Beaver, a Tree Squirrel and a Weasel have arrived;
money, objects and dates are unchanged). 3A re-recorded it (`0x4a2c_f1bf_0801_efab`): the
plants subsystem is registered (an empty `plants` save section), plants now age, take their
health updates and roll for seeding, and those draws move the arrivals' random tiles, so by
step 50 only the Nuthatch and the Eagle have found an accepting tile. The elm, the oak and
the two daisies stay at full health (age 33); money, objects and dates are unchanged. 3B
re-recorded it (`0xcc51_711e_8f2c_7e55`): the animals subsystem is registered (an `animals`
save section with targets and the census), and the arrived animals walk, forage, breed and
age, drawing from the generator; by step 50 an Eagle and a Tree Squirrel are in the park
(the Nuthatch is gone), the daisies have seeded, and money, the placed objects and
dates are unchanged. 3C re-recorded it (`0x33a5_b274_4ecc_ae8a`): the visitors subsystem is
registered (a `visitors` save section with the ages), and the bench's queued visitor now
arrives (it was lost) and walks, drawing every tick; so the first year-end pays $10 park
revenue (`expect money 19380`, was 19370, as the reference game paid in O3a's M4
comparison), and by step 50 the visitor, an Eagle and a Vulture are in the park. The placed
objects and dates are unchanged. 3D re-recorded it (`0x31f9_4769_9215_f6a4`): the events
subsystem rates its sources and makes the mail step at the three evaluations of the run
(the first tick, 120 s and 240 s), drawing from the generator, and mail arrives in the
mailbox; money (`expect money 19380`), the placed objects and dates are unchanged. 3E
re-recorded it (`0x50ae_1a0a_0d96_142c`): the hazards subsystem rolls for a disaster after
every week (`rand(4)` and the case's test; no disaster starts in the run), drawing from the
generator; money, the placed objects and dates are unchanged. 3G re-recorded it
(`0x9b55_22b7_de02_3f0d`): Rizzo rates his sources at each evaluation (and a peek cycle
runs at the third, ignored), drawing from the generator; on the new draws the bench's
visitor is sitting on the bench at the year-end, so it pays nothing (19,370): the script no
longer expects 19,380 and `tests/m4.rs` accepts either. The placed objects and dates are
unchanged. 3H re-recorded it (`0x4376_86b4_d76f_ec6f`) for save version 5 (the tallies
section without *U*, which moved to the hashed session part); the play is unchanged (the
run's weekly lines are identical but for the hash).

**The combined scenario** (`scripts/wave3.sim`, 3H; the wave's done condition in
`parallel-work.md`): five years on the M4 map. Three species of each category (as in the
mail scenario) promote the park to Duck at the first evaluation, read at once ($2,500); a
grove of twelve elms and a meadow of daisies and bluebells with three cottontails and two
deer; a path of 31 tiles with a swingset, an outhouse, a slide, a bench, a picnic table and a
hot dog stand on it, a trash can and a gazebo, and a bench a week for ten weeks to queue
visitors; Rizzo on and his peeks unanswered; a fire from the Disasters menu at step 110;
random disasters on. Hash `0x8bcf_7c6c_e1f4_b676` (updated for R14: Garbage/Garbage Dump
removal at health 0 and anchor-only dump food mark). On it the visitors make 39 visits and
pay $90 at each year-end, the flowers grow to about 235 bluebells and 145 daisies, most elm
saplings die and many revive (14 saplings and 4 poles at the end), about twenty species arrive and several breed, seven
messages arrive, Rizzo makes two tries of six peeks, and the fire takes the swingset.
`tests/wave3.rs` runs it twice (identical events and hash), replays its log, and checks what
any run satisfies on it and on seven variants whose draws are shifted by 1–7 microphone
reports on an elm (a coin each) at `# -- variants --`: step 250, the promotion on the first
tick and its read-pay, peeks at least 49 ticks apart and never an appearance, the menu fire
starting and taking something, no path burning, five year-ends paying 10 a visitor, no
visitor, fire or Charred Ground on water at the end. Over the eight runs (all different
hashes): every one has at least 5 facility visits (29–63 seen), park revenue, seeding and two
messages, at least three quarters show breeding (a weekly count up by two), and the mean is at
least 20 visits.

## Testing

- Unit tests on synthetic tables (`src/tests/`): every placement, removal and terrain rule,
  path joins, free units and the hint counter, cards and ratings, cheats, the week's order
  and the subsystem phases (with a probe subsystem), the year-end, map generation and the
  start origin and moist land, the arrival stack, ground coverings, new animals' directions,
  turning states and their groups, save round trips of every motion and use phase, and
  corrupt saves. From 3S (`tests/contract.rs`, `tests/shared.rs`, module tests): the tick
  order with a probe (creature tick per type with presence at the turn, visitors, week, the
  roll and its gating, the evaluation and its stages), `Elapsed` making an evaluation on
  resume, the lazy census and RIZME's re-rating, the mail step skipped during a try, the
  terrain hint forcing evaluations, command and cheat routing and the mail bookkeeping, the
  weekly arrival, session state across a new park, Park > Open and a restart (and in the
  hash), history ring sampling and graph values for every scale, graph sums and lookups,
  tally decay down to underflow and the stage/water mapping, food marks, spawning and
  killing (dead plants), live presence at the draw in pass A, the per-type index, the
  sources' stable sort, the mailbox, and the save v4 round trip and corrupt sections.
- `tests/game_data.rs` over the player's files (skipped without them): card counts per
  category and class, every card placeable on suitable terrain, real placements (elm
  sapling, Mallard's water form, Swingset entrance joining a path), Tropical ratings.
- `sim-harness`: script parsing (the wave 3 statements round-trip through the log form),
  record and replay on an empty table with every wave 3 statement, and the M4 scenario.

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

11. ~~**Reserved facilities.**~~ 3S added `UsePhase::Reserved` (phase byte 3), drawn as
    the still.
12. **Speed before a definition is read** (`animals.md` §7, `visitors.md` §6): the port
    reads every definition at load, so species move at their real `Speed` from the start,
    as both specs allow. Worth remembering when comparing walks with the reference game.

Questions from 3S (the wave 3 contract):

13. **Visitor individuals.** Visitors have no `Individual`, though `visitors.md` §1 gives
    new visitors health 85 and age 0 and §8 ages them weekly. 3C keeps its own per-visitor
    state (keyed by handle) unless the coordinator wants them in `State::individuals`.
    *3C:* the ages are the `visitors` save section; health 85 is constant and not stored.
14. **Join order.** Individuals of a type are visited in handle order, not in the order
    they joined the type (growth and revival rejoin at the end in the original). Draw
    sequences aren't reproduced, so this only matters for which individual acts first.
15. **The census on unpausing** (`events.md` §2): the original's evaluation made on
    unpausing reuses the census from before the pause; the port's runs after that tick's
    work, so it recomputes it (and adds to *D*, *Z*, *H* once more).

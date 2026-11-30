# Simulation (`park-sim`)

How the port runs a park: a headless, deterministic simulation driven by commands and fixed
ticks. Behaviour comes from the reviewed specs in `docs/research/behaviour/`
(`clock-and-money.md` R1, `park-rendering.md` §13 R2, `objects.md` R4); this note records the
decisions the port makes on top of them.

Status: wave 2 step 0 put the contract in place (public types, `ParkView` storage, stubs).
Task 2A fills in the rules and extends this note.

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

- Our own small seeded generator inside `park-sim`, no dependency. It may be the LCG R2 §13
  describes, which keeps the map generator's statistics exact, but the original's
  sequences are not reproduced (R1 Q4): different draw orders elsewhere are fine.
- The seed is a `u32` given to `Sim::new`. The generator state is saved with the park.
- Map generation (R2 §13) and the new park's start origin (R2 §11) are sim functions,
  because they consume the generator. The setup screen's "New map" is `Command::NewMap`, and
  `Command::NewPark` starts a park on the current terrain.

### Determinism

- Ordered collections only (`BTreeMap`, `Vec`); `clippy::iter_over_hash_type` is on.
- No floats in sim state. R2's floating-point formulas (map-window clicks) are the shell's
  and the renderer's.
- Instance handles (`ObjectId`) come from one counter, increase and are never reused.
- The same seed and commands give the same `Sim::state_hash` on every platform. The hash is
  FNV-1a over the save bytes, so the save must cover the whole state.

### Who owns what

- The sim owns creature tile, progress, facing, motion and "in use" states.
- The renderer owns idle and looping animation frames, driven by its `RenderTime`, so the
  sim has no frame counters for decoration.
- The layer mask is sim state (`Command::SetLayers`) because it's saved with the park. The
  map window's own layer choice is the shell's until the window closes.
- Picking is the renderer's: commands that act on "the topmost visible thing under the
  pointer" (`Bulldoze`, `Net`, `Microphone`) carry the picked `ObjectId`.
- The sim emits semantic `Event`s; the shell maps them to sounds and messages
  (`objects.md`, Sounds).

## The contract

- `Sim::new(Tables, seed)`, `apply(Command) -> Vec<Event>`, `tick() -> Vec<Event>`,
  `view() -> &ParkView`, `cards(Category) -> Vec<Card>`, `state_hash()`, `save()`,
  `load(Tables, &[u8])`.
- `Tables` holds the object table, per-type art flags (card, autumn, winter, dead images) and
  animation definitions; `Tables::from_game_data` builds it from `park_assets::GameData`, and
  tests build it by hand.
- `ParkView` is the state the renderer and the shell read. Scalar state is in public fields;
  terrain, fixed objects and creatures sit behind methods that keep the per-tile indexes
  (footprint occupancy, creatures per tile in arrival order) consistent. Tools and tests can
  build one directly.
- `Event` is `#[non_exhaustive]`: wave 3 adds variants.
- Saves use our own format (roadmap D5); `.PRK` import is M8.

## Testing

- Unit tests on synthetic tables.
- `sim-harness` (2A): scripted commands from a text file, N ticks headless, a per-tick state
  dump as text, record and replay, and state-hash checks.

## Open questions

(2A adds these.)

# Park renderer (`park-render`)

How the port draws a park: a `park_sim::ParkView` painted into the 8-bit framebuffer the way
the original does. Behaviour comes from the reviewed specs: [`park-rendering.md`] (R2) for
geometry, terrain, looks, painter order, strips, colours, picking and the overview;
[`objects.md`] (R4) for image selection and the animation keywords; [`interface.md`] (R3) for
where the view sits. This note records the structure and the decisions taken where the specs
are silent.

[`park-rendering.md`]: ../research/behaviour/park-rendering.md
[`objects.md`]: ../research/behaviour/objects.md
[`interface.md`]: ../research/behaviour/interface.md

## Requirements

- Draw terrain (land, snow by cold level, shallow and deep water by the stored edge mask, the
  map edge), fixed objects (seasonal and dead looks with fallbacks, hidden-layer markers,
  paths and bridges, footprints and the facility offset, in-use overlays, idle animation)
  and creatures (sub-tile positions, mirroring, strip depth sorting, visitor colours) in the
  original's painter order (R2 §2–§9).
- The footprint outline, pixel-exact picking with layer filtering, and the overview image
  for the map window and the setup preview (R2 §10, §12).
- Animation frames are the renderer's, driven by a wall-clock `RenderTime` (the sim has no
  decoration counters; `docs/design/sim.md`).
- A full 640 × 480 repaint must fit comfortably in one 125 ms frame in a release build.
- Testable without the player's files.

## Public API

| Item | Use |
|---|---|
| `ParkRenderer::new(Arc<GameData>)` | resolves per-type art once (looks, categories, animation definitions) |
| `draw(fb, view, camera, time)` | repaints the camera's viewport |
| `draw_region(fb, view, camera, time, rect)` | repaints part of it, with R2's tile margins (for dirty rectangles) |
| `draw_outline(fb, camera, Outline)` | the facility footprint outline, after `draw` |
| `pick(view, camera, x, y, layers)` | tile, frontmost fixed object and frontmost creature under a pixel |
| `overview(view, layers, background)` / `overview_colour` | the 256 × 256 overview, or one tile's colour |
| `reset_colours()` | forgets the BEAUREGARD leftovers, as a game restart does |
| `blit`, `Camera`, `Rect` | sprite drawing and the tile grid, shared with the interface |
| `ids` | the sprite IDs the renderer asks for by number, and the terrain, edge, path and marker rules |
| `set_colours`, `overview_colour::*`, `OUTLINE_COLOUR`, `TICK_MS` | constants and tables for the shell and tests |
| `synthetic::game_data()` | procedurally drawn game data covering every ID the renderer uses |
| `demo::showcase(&GameData)` | a hand-built park, the one that exercises creatures until the sim has them (ponds, paths, bridge, plants, structures in use, fires, animals, visitors), plus `compute_edges` and `compute_joins` for hand-built views |

`blit` and `Camera` are unchanged from the contract (only reformatted, and the blit loop
reworked to row slices with identical output).

## Structure

```
lib.rs        ParkRenderer: owns the art table, the colour table, the span cache, the op list
art.rs        TypeArt per object type: category byte, special kind, the still per look
              (fallbacks resolved at load), the expanded animation definition
anim.rs       frame lists as sprite IDs; frame choice from RenderTime
scene.rs      the painter: tiles in R2 order → a list of Ops (sprite, position, mirroring,
              clip, colour remap, owner)
spans.rs      the fast blit: cached opaque runs per sprite, copied as slices
colours.rs    visitor colour sets, the cheat table, the persistent substitution table
ids.rs        sprite IDs; terrain, map-edge, bridge and marker rules
outline.rs    the footprint outline
overview.rs   the overview image
synthetic*    synthetic game data (sprite encoder, shapes, object table, definitions)
demo.rs       the showcase park
```

**One painter for drawing and picking.** `Scene::build` walks the tiles of a region in R2
§5 order (screen rows top to bottom, columns left to right, with the margins of §5) and
emits one `Op` per sprite: terrain or map edge, then the fixed object (or its layer marker),
then the creature pieces painted with that tile. `draw` runs the list forwards through the
span blit. `pick` builds the list for a 1 × 1 region around the pixel (the margins bring in
everything that can reach it) and runs it backwards, so drawing and picking always agree on
what is in front.

**Per-type art.** At construction every object type gets its still for each look, with R2
§4's fallbacks resolved through `GameData::has_sprite` (autumn → green; winter → autumn →
green; dead → 4000 → 7000 → 5000), and its animation definition with frame lists expanded to
sprite IDs (`BaseID` + frame).

**Strips.** A creature on tile *T* whose definition lacks `Simple 1` yields up to three
pieces: with the tile painted before it, with *T*, and with the tile painted after it, each
clipped to its band of R2 §8 (relative to *T*'s anchor x) and drawn at the creature's real
position. Visitors and `Simple` creatures yield one unclipped piece with *T*.

**Colour substitution.** The table is global and persistent, as in the original: every
visitor or in-use frame writes its nine entries (or the cheat's nine) before drawing, so the
leftovers of R2 §9 (index 119 in cheat mode, index 116 after it) are reproduced. The table
lives in the renderer; `reset_colours` clears it.

## Decisions where the specs are silent

Each is also a question for research (below).

**Animation timing.**
- One animation tick is 125 ms of `RenderTime` (the sim's tick).
- A frame list plays at one entry per `Speed` ticks (`objects.md`'s reading of `Speed`); a
  definition without `Speed` (the structures) plays one entry per tick. The doubled entries
  in the merry-go-round's `Loop` suggest that.
- Each object or creature is offset by 7 × its handle in ticks, so equal types don't move in
  lockstep. Deterministic for a given `RenderTime`.

**Creature frames.**
- Walking toward the viewer plays `Toward`, away plays `Away`; a missing list falls back to
  the other.
- Standing shows the first frame of `Toward` (else `Away`).
- Turning shows `Turn[(facing − 1) mod len]` (8- and 12-entry lists alike); without a `Turn`
  list, the standing frame.
- The jumping fish (special kind 11) animate while standing.
- A creature type without a definition shows its 5000 + *N* still.

**Structures in use.**
- The overlay plays `Loop`. The two structures without one (slide, hot-dog stand) play
  `Toward` then `Away` as a loop. The sim has no use phase (arriving, using, leaving) in its
  `InUse` yet, so a visitor's whole visit can't be shown in order.
- `Loop 0` (the tent) names a sprite that doesn't exist, so nothing is drawn over the still.
- With `AltBase`, the still under the overlay is the definition's frame 0 (`BaseID` + 0)
  instead of 5000 + *N*. In the data, frame 0 of the merry-go-round and the swingset is the
  structure with its moving parts (horses, one swing) removed, and the loop frames hold
  them. Not in use, the structure shows its usual 5000 + *N* still.
- In cheat mode the overlay takes the cheat's colours like any visitor.

**Animated fixed objects.** A fixed object whose definition is an `Animal` (the three
fires) draws its still, then loops `Loop` (else `Toward`, else `Away`) on top, without colour
substitution (R2 §7's fire exception). Dead plants never animate.

**Painter details.**
- Creatures next to the map also get their strip pieces from off-map tiles: the map edge
  is painted like any tile.
- A creature without a colour set is drawn with set 0; set numbers wrap modulo 66.
- The facility offset applies to every non-plant fixed object with a footprint above 1 (in
  the data, category 8 only).
- Types missing from the object table, or without a category bit, are always shown.

**Picking.**
- Only what is drawn can be picked: an object hidden behind its layer marker isn't hit,
  even when the tool's layers include it.
- Layers the tool doesn't ask for are transparent to the pick (they don't occlude).
- Animated sprites are tested in the frame of the last `draw`.

**Overview.** "The first creature in the tile's list decides" is read as the first creature
shown on the overview's layers.

**Outline.** The four edges are 1-pixel Bresenham lines between the vertices of R2 §10,
halves rounded toward zero.

## Performance

Release build, 640 × 480, measured with `render_park` on a 20-thread machine under a load
average of about 10 from other builds:

| Scene | Per frame |
|---|---|
| Showcase (real art) | 0.2 ms |
| Dense worst case: a tree and an animal on every visible tile (real art) | about 6 ms |

The first profile put about 90 % of a frame in the per-pixel blit. The span cache (opaque
runs per sprite, built on first use, copied with `copy_from_slice`) made it about three
times faster. The plain `blit` stays as the reference and for the interface. Building the op
list costs a few percent of a frame.

## Testing

- Unit tests over the synthetic data (`src/tests/`): terrain by level, mask and cold level;
  the map edge and its mirroring; gap-free tiling; painter order and margins; region
  redraws; no land under objects; look fallbacks; seasons and dead plants; markers on every
  footprint tile and Charred Ground; facility offsets; paths and bridges; in-use overlays
  (AltBase, no Loop, `Loop 0`); fire loops; strip bands for both sides; whole visitors and
  `Simple` creatures; the progress track; mirroring pixel for pixel; frame choice; hidden
  creatures; visitor colours and the cheat; picking (front-most, transparency, layers,
  hidden objects, strips, off-map); the overview's priority rules. Module tests cover the
  IDs, colour sets and leftovers, the outline, the progress offset and bands, the span blit
  against the plain blit, and the showcase's edge masks and joins.
- Golden tests (`tests/golden.rs`): FNV-1a hashes of five showcase frames (seasons, snow,
  time, hidden layers with the cheat) over the synthetic art, and over the real art when
  the player's files are present (only hashes are committed). `PARK_RENDER_BLESS=1` prints
  new hashes after an intended change.
- One frame through `park-platform`'s GPU presentation path is compared with the CPU
  reference at 1:1 and 2:1 (skipped without an adapter; `PARK_REQUIRE_GPU=1` makes that a
  failure).
- `cargo run --release -p park-render --example render_park [-- OUT_DIR] [--synthetic]`
  writes the showcase in each season, with hidden layers and the cheat, the overview, the
  dense scene, and a park from the sim's map generator (seed 1, a few things placed through
  `Command::Place`) with its setup preview, and prints the timings. Real-art output stays in `target/scratch/`.

## Open questions (sent to research as questions from implementation)

1. `Speed`: R2 §8 has a walking creature add `Speed` to its progress each step; `objects.md`
   has it as the frame divisor. Both? What drives the animation counter (every tick, or
   only while moving)?
2. `Turn` lists of 8 and 12 entries: which entry for which facing (and turning direction)?
3. What a standing animal shows: a fixed frame, or its list cycling?
4. `AltBase`: is the still under in-use frames `BaseID` + 0, as the art suggests?
5. The in-use sequence: does the overlay play `Toward`, then `Loop` until the visitor
   leaves (chance 1/`LLinger` per pass), then `Away`? The sim would need to expose the phase.
   What do the slide and hot-dog stand (no `Loop`) show?
6. `Loop 0` on the tent: nothing drawn, or the still?
7. Are creatures' strip pieces painted with off-map tiles?
8. Can the bulldozer pick an object hidden behind its layer marker?
9. Is a visitor using a structure also drawn as a creature, or hidden while the overlay
   shows them?
10. Does each individual keep its own animation counter (so equal animals are out of
    step), and when does it reset?
11. The overview's "first creature": the first in the list, or the first shown on the
    selected layers?
12. Does any structure animate without a visitor (fountain, campfire)?
13. Are the jumping fish creatures or fixed objects, and do they animate continuously?
14. In BEAUREGARD mode, do in-use overlays turn blue-violet too?

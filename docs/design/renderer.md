# Park renderer (`park-render`)

How the port draws a park: a `park_sim::ParkView` painted into the 8-bit framebuffer the way
the original does. Behaviour comes from the reviewed specs: [`park-rendering.md`] (R2) for
geometry, terrain, looks, painter order, strips, colours, picking and the overview;
[`objects.md`] (R4) for image selection and the animation keywords; [`animals.md`] (R6) §5–§7
for creature frames; [`visitors.md`] (R7) §5–§6 for facilities in use and visitors;
[`interface.md`] (R3) for where the view sits. This note records the structure and the
decisions taken where the specs are silent.

[`park-rendering.md`]: ../research/behaviour/park-rendering.md
[`objects.md`]: ../research/behaviour/objects.md
[`animals.md`]: ../research/behaviour/animals.md
[`visitors.md`]: ../research/behaviour/visitors.md
[`interface.md`]: ../research/behaviour/interface.md

## Requirements

- Draw terrain (land, snow by cold level, shallow and deep water by the stored edge mask, the
  map edge), fixed objects (seasonal and dead looks with fallbacks, hidden-layer markers,
  paths and bridges, footprints and the facility offset, in-use overlays, idle animation)
  and creatures (sub-tile positions, mirroring, strip depth sorting, visitor colours) in the
  original's painter order (R2 §2–§9).
- The footprint outline, pixel-exact picking with layer filtering, and the overview image
  for the map window and the setup preview (R2 §10, §12).
- Walking, turning, in-use and fire frames come from sim state (progress, motion, use phase
  and frame position), as in the original, so a paused park freezes them. The renderer has
  no clock (3S removed `RenderTime`: `hazards.md` §2 settled that a fire advances one loop
  entry per tick, which the sim keeps in its `InUse`).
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
anim.rs       frame lists as sprite IDs; creature, in-use and fire frames from sim state
              (tests in anim/tests.rs)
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
lives in the renderer; `reset_colours` clears it. There are 108 sets (*n* = 18 *a* + 3 *b* +
*c*, *a* and *b* 0–5, *c* 0–2; R2 §9 as corrected by R7). A **walking** visitor with set 0
(or none) is drawn as stored and doesn't touch the table, so it never becomes "the visitor
drawn last" for the 119 leftover (`Remap::for_walker`); a facility in use substitutes even
with set 0.

## Frames from sim state

Which frame a creature, an in-use facility or a fire shows is settled by the specs; it comes
from the sim's state alone. `anim::Anim` holds the definition's lists as sprite
IDs: `Toward` (*T*), `Away` (*A*) and the third list (*R*), which `Turn` and `Loop` fill alike
(`animals.md` §7); *S* is `Speed` (1 when absent).

**Walking** (`animals.md` §6, `visitors.md` §6): phase *p* = *v* going SE or NE and
48 − *v* going SW or NW; the frame is *T* (SE, SW) or *A* (NE, NW) entry ⌊*p* / *S*⌋ mod
length, mirrored going SW or NE (side 1). An empty list shows the still (5000 + *N* in the
season's look). The index rises by one per tick as the sim moves the creature, so a paused
park freezes mid-step.

**Turning** in state *s* (1–8) at tick *c*, with *n* entries in *R* and *m* = ⌊*n* / 4⌋:
*R*[*c* + *G*(*s*) · *m*], *G* = 0, 1, 2, 3, 3, 0, 1, 2 for states 1–8 (`TurnState::group`),
mirrored for 5–8. Without *R*, or if the entry names no frame (ID 0), the first entry of
*T* for states 1, 2, 6, 7 (ending SE or SW) or of *A* for 3, 4, 5, 8, mirrored by the state;
if that list is empty, the still. Visitors have no *R*, so they always take the fallback. A
tick past the turn's end (the sim never sends one) is clamped to the turn's last entry so it
can't reach the next group.

**The jumping fish** need no special case: they have only *A* and no still image, so going
up the screen they show a new frame per tick and going down (or turning to go down) nothing.

**Facilities in use** (`visitors.md` §5): the still, then entry `frame` of *T* while
arriving, of *R* (`Loop`) while in use, of *A* while leaving, in the visitor's colours (or
the cheat's). Past the end of a list, or on "no frame", only the still. The tent's `Loop 0`
names sprite 39300, which doesn't exist, so nothing is drawn over its still while in use
(`animals.md` §7). Structures without `Loop` (slide, hot-dog stand) go from arriving
straight to leaving in the sim, so they never ask for a `Loop` frame.

**A creature type without a definition** shows its still in the season's look.

## Decisions where the specs are silent

Each is also a question for research (below).

**Fires** (settled by R9, `hazards.md` §2; changed by 3S). A fire is a fixed object whose
definition is an `Animal`: its still, then its `Loop` entry `InUse::frame` (phase `Using`) on
top without colour substitution (R2 §7's fire exception). The hazards subsystem advances
the entry one per tick (`Speed` is not used). A fire the sim hasn't started animating
(`in_use: None`) shows the first entry of `Loop` (else `Toward`, else `Away`), where a fire
starts. Dead plants never animate.

**Reserved facilities** (`visitors.md` §5; 3S). `UsePhase::Reserved` (a visitor walking in
from the entrance) draws the plain still: no `AltBase` sprite, nothing on top.

**`AltBase`** (settled by R12, `park-rendering.md` §7). With `AltBase v`, the under-layer of
the in-use frames is sprite *v*, an absolute ID (not added to `BaseID`), instead of the
seasonal still, drawn without substitution. It is used only while the structure is in use;
idle, the structure shows its 5000 + *N* still. In the data *v* equals the `BaseID`
(Swingset 38850, Merry-Go-Round 39050): the structure with its moving parts (horses, one
swing) removed, which the use frames hold.

**The cheat and set 0** (settled by R12, §9). BEAUREGARD doesn't recolour a set-0 walker:
set-0 walkers skip substitution altogether, so the cheat can't reach them. In-use overlays,
set 0 included, always substitute, so they take the cheat's colours (fires excepted, by
special kind 3).

**Painter details.**
- **Off-map tiles paint no creature pieces** (settled by R12, §8): an off-map position
  gets its filler or edge sprite and nothing else, since creatures are gathered only when an
  on-map tile is painted. A creature on an edge tile is cut where it overhangs the map
  (side 0 at *x* = 0 loses *X* − 120 … *X* − 41, side 1 at *y* = 0 loses *X* + 40 …
  *X* + 119, and the forward pieces at *x* = 127 or *y* = 127). Before 2I they were painted
  with the off-map tiles.
- Set numbers past 107 wrap modulo 108 (the sim never stores one; its loader refuses them).
- The facility offset applies to every non-plant fixed object with a footprint above 1 (in
  the data, category 8 only).
- Types missing from the object table, or without a category bit, are always shown.

**Picking.**
- Only what is drawn can be picked: an object hidden behind its layer marker isn't hit,
  even when the tool's layers include it.
- Layers the tool doesn't ask for are transparent to the pick (they don't occlude).
- Every sprite, fires included, depends on the view alone, so a pick tests what is on
  screen.
- The bulldozer's pick sees only visible categories, as `objects.md` (Removing objects)
  says; the sim then falls back to the fixed object on the cursor tile **whatever its
  layer** (confirmed by R12, §10), so clicking a layer marker bulldozes the hidden object
  under it. `park-game` sends the pick's tile with `Command::Bulldoze`, and the sim's
  fallback ignores the layers. The Net has no fallback.

**Overview** (settled by R12, §12). The tile's creature list is walked in order, skipping
creatures on hidden layers (a visitor is shown with layer 8), and the first shown creature
decides. A facility is coloured by its record's special kind: 1 (Dirt Path) 0, 3 (Fire) 143,
any other 67.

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
  footprint tile and Charred Ground; facility offsets; paths and bridges; in-use frames for
  every phase (AltBase, no Loop, `Loop 0`, past the end, set 0, reserved); fire frames from
  the sim's entry; strip bands
  for both sides; whole visitors and `Simple` creatures; the progress track; mirroring pixel
  for pixel; walking frames for every direction and progress, turning frames for every
  state and tick (8- and 12-entry lists and the fallbacks), the jumping fish, none of them
  depending on the time; hidden creatures; visitor colours, the 108 sets, set-0 walkers and
  the cheat; picking (front-most, transparency, layers, hidden objects, strips, off-map);
  the overview's priority rules. Module tests cover the IDs, colour sets and leftovers,
  frame selection on hand-written definitions (`anim/tests.rs`, R6's worked examples), the
  outline, the progress offset and bands, the span blit against the plain blit, and the
  showcase's edge masks and joins.
- Golden tests (`tests/golden.rs`): FNV-1a hashes of five showcase frames (seasons, snow,
  fires moved on, hidden layers with the cheat) over the synthetic art, and over the real art when
  the player's files are present (only hashes are committed). `PARK_RENDER_BLESS=1` prints
  new hashes after an intended change. 2F re-blessed all ten frame hashes (the showcase's
  creatures walk and turn by the new motion, its facilities show phases, visitors use the
  108 sets and set 0 is unsubstituted, and the synthetic fish lost its still and type 110
  gained a 12-entry `Turn`); the overview hash is unchanged. "Time" now moves only the
  fires. 2I's off-map change left every hash as it was (no showcase creature stands on
  an edge tile). 3S re-blessed the first four frames of both sets: the showcase's fires now
  carry the sim's loop entry (0 and 2), and the second frame moves every fire to entry 3
  instead of advancing a clock; the hidden-layers frame and the overview are unchanged.
- One frame through `park-platform`'s GPU presentation path is compared with the CPU
  reference at 1:1 and 2:1 (skipped without an adapter; `PARK_REQUIRE_GPU=1` makes that a
  failure).
- `cargo run --release -p park-render --example render_park [-- OUT_DIR] [--synthetic]`
  writes the showcase in each season, with hidden layers and the cheat, the overview, the
  dense scene, and a park from the sim's map generator (seed 1, a few things placed through
  `Command::Place`) with its setup preview, and prints the timings. Real-art output stays in `target/scratch/`.

## Open questions (sent to research as questions from implementation)

Answered by R6 and R7 (struck through) and still open:

1. ~~`Speed`~~: both. It is the progress per tick and the frame divisor, so a walking
   frame advances once per tick, from the progress (`animals.md` §3, §6, §7).
2. ~~`Turn` lists of 8 and 12 entries~~: blocks of *m* = *n* / 4 entries per turn group,
   groups 0, 1, 2, 3, 3, 0, 1, 2 for states 1–8 (`animals.md` §5, §6).
3. ~~What a standing animal shows~~: animals never stand; they walk or turn
   (`animals.md` §2).
4. ~~`AltBase`~~: the under-layer is sprite `AltBase` itself, an absolute ID, only while in
   use (R12, §7). Equal to `BaseID` + 0 in the data.
5. ~~The in-use sequence~~: `Toward` once, `Loop` repeated (leaving with chance 1/`LLinger`
   at the end of each pass, if there is an `Away`), `Away` once; without `Loop`, `Toward`
   then `Away` (`visitors.md` §5). The sim exposes phase and frame.
6. ~~`Loop 0` on the tent~~: nothing is drawn over the still (`animals.md` §7).
7. ~~Are creatures' strip pieces painted with off-map tiles?~~ No: they are lost, so
   creatures are cut at the map edge (R12, §8). Changed in 2I.
8. ~~Can the bulldozer pick an object hidden behind its layer marker?~~ Not by its pixels,
   but through the tile fallback, which takes the tile's object whatever its layer (R12,
   §10).
9. ~~Is a visitor using a structure also drawn?~~ No: it is removed from the park while
   inside (`visitors.md` §5).
10. ~~Per-individual animation counters~~: walking frames come from each creature's own
    progress and turning frames from its own turn tick; there is no other counter
    (`animals.md` §6).
11. ~~The overview's "first creature"~~: the first shown on the selected layers (R12, §12),
    as built.
12. ~~Does any structure animate without a visitor?~~ No: a structure without an entrance
    stays free, except a rented Gazebo (`visitors.md` §5); the Fountain and the Campfire
    have no definition (R12, §7). Fires and the jumping fish animate as animal-style
    definitions; the fires' frames come from the sim (question 15).
13. ~~The jumping fish~~: creatures (Reptiles), walking frames from progress, no still
    (`animals.md` §4, §6).
14. ~~In BEAUREGARD mode, do in-use overlays turn blue-violet too?~~ Yes (R12, §7, §9), as
    built.

New from 2F:

15. ~~How do the fires' frames advance?~~ One `Loop` entry per tick, each fire from its own
    start (`hazards.md` §2); the sim keeps the entry (3S).
16. ~~Does BEAUREGARD recolour a walking visitor with set 0?~~ No (R12, §9), as built.

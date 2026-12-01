# Animals: behaviour spec

> Provenance: research task R6; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); data
> `SIMPARK.SPD` (object table, animation definitions, sprites) and `RIZZO.SPD` (voice clip IDs)
> from the player's copy; 2026-11-30.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: pending.

## Summary

Animals (object categories Mammals, Birds, Reptiles and Amphibians, with or without the
"flies" bit; `objects.md`) are individuals that walk tile by tile across the park, several
steps per second, and are updated once a week by the ecosystem simulation. Walking is a
biased random walk: at every tile centre an animal may turn, and a non-flying animal leans
towards a **target tile** that its weekly foraging sets (the last place it found food, or a
point away from a fire). Flying animals ignore terrain, never forage locally, wrap round the
map edges and keep heading up or down the screen. Each week every animal's health changes
by the rules of `objects.md`; this spec adds what R4 left out: how non-flyers find and eat
food, the insect and fish food pools, fights between large animals, what the overpopulation
population count is, how death works, the per-species "unhappiness" record behind the
microphone report, and exactly which animation frame is shown for every motion state.

Terms (in addition to those of `objects.md`):

- **tick**: one movement step of every creature, see [Ticks](#1-ticks).
- **v**: the progress value 0–48 of `park-rendering.md` §8 (24 = tile centre).
- **S**: the species' `Speed` value (animation definition), the change of *v* per tick.
- **walking states**: NE, SE, SW, NW (moving towards (*x*, *y*−1), (*x*+1, *y*), (*x*, *y*+1),
  (*x*−1, *y*); on screen up-right, down-right, down-left, up-left, as in R2).
- **turning states 1–8**: R2's "facing values 1–8"; see [Turning](#5-turning-states-1-8).
- **flyer**: an animal whose category has the "flies" bit (0x80): Bat and every bird except
  Grouse, Roadrunner and the three water birds.
- **target**: a tile the animal steers towards, or *none*.
- `rand(n)`: as in `objects.md`. A "coin" is rand(2).

## Data it reads

- **Object table** (`SIMPARK.SPD` type 3, layout in `objects.md`): category, terrain mask,
  vigor *v*<sub>g</sub> (written *g* below to avoid clashing with progress *v*), appetite *a*,
  max health *h*<sub>max</sub>, food groups, diet, cold limit, disturbance, offspring type.
- **Animation definition** (`SIMPARK.SPD` type 1, ID 30000 + 50·*N*; `text-resources.md`):
  `Toward`, `Away`, `Turn` (or `Loop`), `Speed`, `Simple`, `BaseID`. Interpreted in
  [Animation definitions](#7-animation-definition-keywords).
- **Sprites** `BaseID` + frame (`SIMPARK.SPD` type 0), and the still image 5000 + *N* (with
  its seasonal variants, `objects.md`) as a fallback frame.
- **Rizzo voice clips** (`RIZZO.SPD` type 10): species name 28000 + *N*; report lines in
  groups 2900 and 3000 (IDs below).
- The tile terrain level, moist and developed/occupied state, and each tile's fixed object
  and list of creatures (`objects.md`, `park-rendering.md`).

## Behaviour

### 1. Ticks

- Creatures move in **ticks**. One tick runs at the start of every 125 ms frame in which the
  simulation clock is running (`clock-and-money.md`, "Real-time pacing"), so about 8 ticks per
  second. A late frame still runs one tick only; the catch-up factor *k* of R1 applies to
  simulation work, not to movement. While paused (or with no park open) creatures do not move.
  Precisely (corrected 2026-11-30, cross-check with R7): a tick runs in a frame when the clock
  is running **and** simulation work is enabled (R1's rate *r* > 0). Pausing stops ticks from
  the very next frame, with no lag. After resuming, ticks restart together with simulation
  work, i.e. at once if no 5-second rate update fell inside the pause, otherwise at the next
  rate update, 0–5 s later (R1, "Starting and resuming the clock"). Ticks do **not** wait for
  the week's 5 s floor: creatures keep moving after a week's work is done. (confidence: high)
- In one tick every species with individuals is handled once, in object-table order
  (type number): an animal species moves all its individuals (in the species' list order,
  which is the order they were added), a structure type advances the in-use animations of
  its individuals (`visitors.md` section 5); plant species do nothing. Structure types
  173–196 therefore come after the animals 101–172 but before the water forms 197–200 and
  the jumping fish 206–207. After all species, every visitor moves once (R7, `visitors.md`).
  (corrected 2026-11-30, cross-check with R7: an earlier version put visitors before
  structures)
- An animal's movement depends only on its own state, the terrain and fixed objects, and the
  random generator; animals never block each other.

### 2. Motion state of an individual

Each animal individual holds:

| Item | Meaning |
|---|---|
| tile (*x*, *y*) | the tile it is on (R2 §8 says when it switches tiles) |
| *v* | progress 0–48, 24 = centre |
| motion state | one of the 4 walking states or one of the 8 turning states |
| turn counter | ticks spent in the current turn, from 0 |
| target | a tile, or none |
| voice variant | 0 or 1, fixed for the individual's life, effectively arbitrary (used only by the microphone) |

There is **no standing state** for animals: an animal is always walking or turning.

### 3. Walking between tile centres

The track geometry and drawing position are R2 §8. Per tick, for a walking state with *v* ≠ 24:

- NE or SE: *v* ← *v* + *S*. If the result is ≥ 48 the animal moves to (*x*, *y*−1) and
  *v* ← 24.
- SW or NW: *v* ← *v* − *S*. If the result is ≤ 0 the animal moves to (*x*−1, *y*) and
  *v* ← 24.

Starting a step from a centre (*v* = 24), when the next tile is passable:

| State | Effect on the starting tick |
|---|---|
| NE | *v* ← 24 + *S* (tile unchanged until *v* reaches 48) |
| SE | tile ← (*x*+1, *y*) at once, *v* ← *S* |
| SW | tile ← (*x*, *y*+1) at once, *v* ← 48 − *S* |
| NW | *v* ← 24 − *S* (tile unchanged until *v* reaches 0) |

So one tile takes 24 / *S* ticks: *S* = 3 is 8 ticks = 1 s per tile. All shipped `Speed`
values (1, 2, 3, 4, 6, 8) divide 24, so *v* always lands exactly on 24 at the centre (see the
quirk on other speeds). (confidence: high)

### 4. Decision at a tile centre

When an animal is at the centre (*v* = 24) in a walking state, on that tick:

**Non-flying animals** (except the jumping fish, below):

1. With chance 1/3 it **turns** (enters a turning state, section 5) and does not move this
   tick.
2. Otherwise it tries to step to the next tile in its direction. If that tile is
   [passable](#passability) it starts the step (table above). If not, it **turns** instead and
   does not move.

**Which way it turns** (both cases): every turn is a quarter turn to the left or right, so
the new direction is perpendicular to the old one. The animal chooses the side towards +*x*
or −*x* (if walking NE/SW) or towards +*y* or −*y* (if walking SE/NW):

- if it has a target and a 90 % chance succeeds (rand(100) ≥ 10): the side on which the
  target lies (target *x* > *x* → +*x*; equal → coin; less → −*x*; likewise for *y*);
- otherwise (no target, or the 10 %): even odds (drawn as rand(100) < 50).

With no target (none) the 90 % draw is not taken at all.

Note that steering only chooses the side of a turn; whether to turn at all is the fixed 1/3,
and blocked steps. An animal already heading straight for its target still turns away with
chance 1/3 at each centre. The net effect is a random walk drifting towards the target.
(confidence: high)

**Flyers**: with chance 1/3 they turn, else they step (a flyer is never blocked). A flyer's
turn never uses a target: from SE it turns to SW, from SW to SE, from NE to NW, from NW to NE.
A flyer that starts out moving down the screen (SE/SW) therefore zig-zags down the screen for
ever, and one moving up (NE/NW) keeps going up. A flyer leaving the map re-enters on the
opposite edge: a coordinate of −1 becomes 127 and 128 becomes 0. (confidence: high)

**Jumping fish** (Fish A and B, special kind 11; their category is Reptiles and Amphibians):
at each centre, with chance 2/3, if its tile is deep water with no fixed object and it is
heading NE or NW, it takes a normal step limited to water (shallow or deep) tiles; otherwise
(chance 1/3, or any condition failing) it is removed from the park. Fish never turn
voluntarily; a blocked step turns them, and if the turn ends heading SE or SW they vanish at
the next centre. (confidence: high)

#### Passability

The next tile is passable for a non-flyer when all of these hold:

- it is inside the map;
- its terrain level is in the species' terrain mask (`objects.md`);
- it is not occupied land (land inside a structure footprint; a path, Packed Earth or
  Garbage on land is fine, corrected 2026-11-30, cross-check with R7);
- it is not a water tile (shallow or deep) carrying a path, i.e. a bridge: water animals
  cannot pass under bridges.

Other creatures, plants and dead plants never block. Flyers ignore all of this.
(confidence: high)

### 5. Turning states 1–8

A turning state records the old and new direction. On screen (R2 directions):

| State | From → to | Turn | Passes through facing | Turn frame group | Drawn |
|---|---|---|---|---|---|
| 1 | NE (up-right) → SE (down-right) | right | east (right) | 0 | as is |
| 2 | SE (down-right) → SW (down-left) | right | south (towards viewer) | 1 | as is |
| 3 | SW (down-left) → NW (up-left) | right | west (left) | 2 | as is |
| 4 | NW (up-left) → NE (up-right) | right | north (away) | 3 | as is |
| 5 | NE (up-right) → NW (up-left) | left | north | 3 | mirrored |
| 6 | NW (up-left) → SW (down-left) | left | west | 0 | mirrored |
| 7 | SW (down-left) → SE (down-right) | left | south | 1 | mirrored |
| 8 | SE (down-right) → NE (up-right) | left | east | 2 | mirrored |

States 5–8 are the mirror images of 4, 1, 2, 3 and are drawn with the same frames mirrored
(R2 §8: side 1 for 5–8). The turn choices of section 4, by current direction and chosen side:

| Walking | towards −*x* or −*y* side | towards +*x* or +*y* side |
|---|---|---|
| NE | 5 (→ NW, −*x*) | 1 (→ SE, +*x*) |
| SE | 8 (→ NE, −*y*) | 2 (→ SW, +*y*) |
| SW | 3 (→ NW, −*x*) | 7 (→ SE, +*x*) |
| NW | 4 (→ NE, −*y*) | 6 (→ SW, +*y*) |

**Timing.** Let *n* be the number of entries in the species' `Turn` list and *m* = ⌊*n*/4⌋
(the frames per turn: 2 for the 8-entry lists, 3 for the 12-entry lists, 0 without a list).
A turn shows turning frames for max(*m*, 1) ticks, with the counter 0, 1, …, *m* − 1. On the
next tick the animal takes the new walking direction, still at the centre with *v* = 24, and
shows that direction's frame. The tick after that is an ordinary centre decision, so it may
turn again at once. (confidence: high)

### 6. Which frame is shown

Notation: *T*, *A*, *R* are the `Toward`, `Away` and `Turn` lists of the definition (frame
numbers, sprite ID = `BaseID` + frame), with lengths |*T*|, |*A*|, *n*; lists are indexed from 0.

**Walking.**

| State | List | Phase *p* | Mirrored |
|---|---|---|---|
| SE (down-right) | *T* | *v* | no |
| SW (down-left) | *T* | 48 − *v* | yes |
| NW (up-left) | *A* | 48 − *v* | no |
| NE (up-right) | *A* | *v* | yes |

Frame shown = list[⌊*p* / *S*⌋ mod length], with the first entry as index 0. Per tile:

- SE/SW: *p* = *S*, 2*S*, …, 24, the last value at the centre; ⌊*p*/*S*⌋ = 1 … 24/*S*.
- NE/NW: *p* = 24 + *S*, …, 48 − *S*, then 24 at the new tile's centre; ⌊*p*/*S*⌋ = 24/*S* + 1 …
  48/*S* − 1, then 24/*S*.

*p* = 48 is never shown. The index goes up by one every tick within a tile. *p* follows the
same sequence on every tile, so the same frames repeat on every tile. When the list length
does not divide 24/*S*, some entries are simply never shown while walking. Examples:
Hummingbird (6 frames, *S* = 8) shows only *T*[1], *T*[2], *T*[3]. Bighorn Sheep (8 frames,
*S* = 4) shows *T*[1]…*T*[6] going SE/SW, and *A*[7], *A*[0], *A*[1], *A*[2], *A*[3], then
*A*[6] at the centre, going NE/NW. **`Toward` art faces down-right and `Away` art faces up-left**
(checked on the wolf and black bear art); mirroring produces the other two directions.

If the needed list is empty, the still image (5000 + *N*, seasonal variant as in
`objects.md`) is shown instead.

**Turning** (state *s*, counter *c*, group *G*(*s*) from the table in section 5):

- If *n* > 0, the frame is *R*[*c* + *G*(*s*) · *m*]. The turn groups are consecutive blocks
  of *m* entries: block 0 = the east-facing views, block 1 = the south sweep (from facing
  down-right to facing down-left), block 2 = west, block 3 = the north sweep (from up-left to
  up-right). Entries repeat in the data (e.g. `17,17,19,20,21,21,23,24`) to hold one picture
  for two ticks.
- If *n* = 0 (or the indexed entry names no frame at all), the turn shows the first frame of
  the list for the direction the turn ends in: *T*[0] for states 1, 2, 6, 7 (ending SE or
  SW) and *A*[0] for states 3, 4, 5, 8; if that list is empty, the still image.
- Mirroring follows the state number (R2: states 5–8 mirrored), also for these fallback
  frames. So states 1, 3, 6 and 8 show the end direction correctly. States 2, 4, 5 and 7 show
  the end list facing the horizontally opposite way: state 2 (ending down-left) shows `Toward`
  unmirrored, facing down-right. Only species without a `Turn` list are affected, for one tick
  per turn.
- Jumping fish have no `Toward` list and no still image (5000 + *N* does not exist for 206 and
  207). A turn ending SE or SW, and the following tick at the centre, draw nothing. The fish
  is then removed at the next centre decision (section 4).

A frame number whose sprite does not exist yields an empty frame (nothing drawn that tick);
no shipped `Turn` list contains such a number. (confidence: high for the rules, medium-high
for the on-screen descriptions of the art, from two species)

**Simple drawing.** `Simple` with any nonzero value makes the creature drawn whole (R2 §8
strip drawing does not apply); 0 or absent means strip drawing. (confidence: high)

### 7. Animation definition keywords

How the game reads a definition (complements `text-resources.md` and `objects.md`):

- The first non-blank line must begin with `Animal` or `Building` (case-insensitive);
  otherwise the type is treated as having no animation. The two words behave identically:
  animal or structure behaviour comes from the object's category, not from this word (the
  fires and the fish say `Animal`).
- Each further line is tested against the keywords in the order `BaseID`, `Toward`, `Away`,
  `Turn`, `Loop`, `Speed`, `Simple`, `AltBase`, `EntryTil`, `ExitTile`, `LLinger`; a line
  matches when it begins with the keyword (case-insensitive). First match wins; unmatched
  lines are ignored.
- **`Turn` and `Loop` are the same list.** Either keyword fills the third frame list. Animals
  use it as turning frames (section 6), structures as the in-use loop. No shipped definition
  has both.
- **A repeated keyword: the last occurrence wins** (for lists, the later list replaces the
  earlier one entirely).
- `Speed`: the per-tick change of *v*; it sets both walking speed (24/*S* ticks per tile) and
  frame rate (one frame per tick while walking, since the frame index is ⌊*p*/*S*⌋). Default
  when the key is absent: 1.
- `Simple`: nonzero = drawn whole; the shipped value is always 1.
- `BaseID`: sprite ID = `BaseID` + frame. A frame whose ID would be 0 (frame 0 with
  `BaseID 0`) is "no frame".
- **`Loop 0`** (Tent, type 186): frame 0 with `BaseID 39300` names sprite 39300, which does not
  exist, so the in-use loop is one empty frame. Over the idle Tent image (R2 §7) nothing is
  drawn while a visitor is inside. Structure timing, for reference (R7 owns visitor use):
  structure frames advance one per tick and `Speed` is not used. The `Toward` list plays once
  as a visitor arrives. Then `Loop` repeats (the visitor leaves at the end of a pass with
  chance 1/`LLinger`, only if an `Away` list exists). Then `Away` plays once; with no `Loop`
  list the structure goes straight from `Toward` to `Away`. With `Loop 0` every tick ends a
  pass, so the Tent's visitor stays on average `LLinger` = 10 ticks. (confidence: high for
  the empty frame, medium for the structure summary)
- **When it is read.** The definition is read the first time any individual of the species
  is drawn or redrawn near the view, and for birds when one is created. Until then the
  species moves with a built-in speed of 2 and turns without turn frames (one-tick turns). In
  practice a species far off-screen since loading moves at speed 2 until first seen (see
  quirks). (confidence: high)

### 8. New individuals

An animal placed, born or arriving (`objects.md`) starts at the centre of its tile (*v* = 24),
with no target, turn counter 0, full health (offspring then lose a random amount, R4), age 0,
and a random initial direction:

| Species | Initial direction |
|---|---|
| birds (category Birds, flying or not) with no `Away` list | SE or SW, even odds |
| birds with an `Away` list, and the jumping fish | NE or NW, even odds |
| all other animals | NE, SE, SW or NW, uniformly |

Together with the flyer turning rule this keeps every flying bird on the frames it has: birds
with only `Toward` art always fly down the screen, those with only `Away` art (Nuthatch,
Sparrow, Swallow) always up. Bat (a flying mammal with both lists) may go either way.
(confidence: high)

Entering a tile (by placement or by walking) appends the creature to the end of that tile's
creature list; this is the "order of arrival" of R2 §5.

### 9. Weekly update of an animal (pass A)

Pass A (`clock-and-money.md`) visits every species present; for an animal species it goes
through the individuals in list order. Before the individuals, the species computes:

- *P* = its **recorded population**, see [Overpopulation](#11-overpopulation);
- for a flyer, its prey table (below).

Then for each individual the first applicable case of `objects.md` "Health (weekly) →
Animals" applies (weak, overpopulation, cold, otherwise). In the "otherwise" case, after the
disturbance rule, a **flyer feeds** as in `objects.md` "Feeding", with the pool details of
section 10, and a **non-flyer** first checks for a fight and, if it did not fight, forages
(below). A health change that brings an individual to 0 kills it at once (section 12),
including prey eaten during another animal's turn.

#### Fights

A non-flyer whose own *food groups* include bit 2, 5 or 7 (browsing deer, large mammals,
medium mammals: Deer, Elk, Moose, both bears, Bison, Bighorn Sheep, Beaver, Bobcat, Cougar,
Coyote, Fox, Otter, Wolf) looks at the other creatures on its own tile, in list order. The
first one that is a natural species and whose food groups share a bit with the animal's own
food groups (its own species included) is fought:

- damage *d* = *g* + rand(*g* + 1), where *g* is the attacker's vigor;
- if *d* ≥ the opponent's health, *d* = opponent's health − 1;
- both lose *d* (recorded as starvation in the unhappiness record, section 13);
- if *d* > 0 the attacker does not forage this week (no gain and no starvation loss). If
  *d* = 0 (only possible against an opponent with health 1) nobody loses anything and the
  attacker forages as usual.

Only the first such creature is considered. The opponent always survives a fight; the
attacker can die of it. (confidence: high)

#### The target in weeks without foraging

The target is written only by foraging (below). In a week where the animal takes the weak,
overpopulation or cold case, or fights with *d* > 0, its target is **kept** from before.
Flyers never have a target. (confidence: high)

#### Local foraging (non-flyers)

Each tile carries a **food mark**: the union of the low 16 bits of the food groups of its
live or dead fixed plant and of every natural creature on it, plus bit 14 (garbage) when its
fixed object is Garbage, the Garbage Dump or a Fire. The mark is updated when a creature or
object enters, leaves or is removed — **with a multi-tile quirk for the Garbage Dump**:
placing a 5 × 5 Garbage Dump updates the food mark **only on its single anchor tile
(*x*₀, *y*₀ + 4)**, not on the other 24 footprint tiles; another footprint tile acquires bit
14 only if its food mark is later recomputed while the dump stands (e.g. when a flying animal
leaves that tile), and removing the dump recomputes only the anchor tile (`hazards.md` §3;
corrected 2026-11-30, cross-check with R14). The mark is not cleared when a plant dies, so a
dead plant still marks its tile. Let *D* be the low 16 bits of the animal's diet, *a* its
appetite and *e* the food eaten so far (start 0). An animal at (*x*, *y*):

1. **Near search.** Window *W*₁ = 8 × 8 tiles with corner *x*₀ = clamp(*x* − 4, 0, 120),
   *y*₀ = clamp(*y* − 4, 0, 120). Pick a step *s* from {7, 11, 17, 27, 37, 47, 53, 57} and a
   start *q* = rand(64) (step first; each uniform). Examine cells *q* + *k*·*s* (mod 64) for
   *k* = 2, 3, …, 63, where cell *c* is tile (*x*₀ + (*c* mod 8), *y*₀ + ⌊*c*/8⌋). Cells *q* and
   *q* + *s* are never examined (see quirks). A tile is examined only if its
   food mark shares a bit with *D* or has bit 14. For such a tile, [eat at the tile](#eating-at-a-tile)
   with the remaining appetite *a* − *e*:
   - result "flee" (a fire): target ← (clamp(4*x* − 3*t*<sub>x</sub>, 0, 127),
     clamp(4*y* − 3*t*<sub>y</sub>, 0, 127)), the animal's position plus three times its offset
     from the fire tile (*t*<sub>x</sub>, *t*<sub>y</sub>), i.e. directly away from the fire.
     Foraging stops, and **the animal's health does not change this week**;
   - otherwise target ← that tile (even if nothing was eaten there), *e* ← *e* + amount; stop
     when *e* ≥ *a*.
2. **Wide search**, if *e* < *a*. Window *W*₂ = 16 × 16 with corner clamp(*x* − 8, 0, 112),
   clamp(*y* − 8, 0, 112). Step from {61, 87, 91, 117, 181, 189, 211, 219, 7, 11, 17, 27,
   37, 47, 53, 57} (uniform), start rand(256); cells *q* + *k*·*s* (mod 256), *k* = 2 … 255, cell *c* =
   (*x*₀ + (*c* mod 16), *y*₀ + ⌊*c*/16⌋). Only cells whose column *c* mod 16 leaves remainder 1
   or 2 when divided by 4 are examined, and only if the tile's mark shares a bit with *D*
   (garbage bit not added). Eat at the tile; if something was eaten (amount > 0), target ← that
   tile and *e* ← *e* + amount; stop when *e* ≥ *a*. A tile whose result is "flee" is treated
   as giving nothing here: there is no fleeing, the tile does not become the target, and food
   already taken from creatures on it is lost to the eater. Those prey keep their losses, as
   in the near search.
3. **Fish**, if *e* < *a* and the diet has bit 16: take from the fish cell pools around the
   animal (section 10); if anything was taken, target ← the animal's own tile.
4. **Insects**, if still *e* < *a* and the diet has bit 15: the same with the insect cell pools.
5. If neither search nor pool gave a target, target ← none. (In a week where foraging runs,
   the old target is always replaced, possibly by none.)
6. Health changes by trunc((2*e*/*a* − 1) · *g*), the same formula as flyers (`objects.md`),
   unless the animal fled; with *a* = 0 there is no change.

The target written in steps 1–5 is what the animal steers towards during the following week's
ticks (section 4). (confidence: high; the exact visiting orders only matter for which tile
becomes the target)

#### Eating at a tile

With remaining appetite *r*:

1. Each creature on the tile, in list order, that is a natural species, is not of the eater's
   own type, and whose food groups share a bit with *D*: it loses min(*r* − eaten, its health)
   (recorded as predation), the eater gains that amount; stop when *r* is met. A prey brought
   to 0 dies at once.
2. If still hungry and the tile's fixed object is alive:
   - if it is a natural species whose food groups share a bit with *D*, or the diet has bit 14
     and the object is Garbage or the Garbage Dump: it loses min(remaining, its health)
     (predation) and the eater gains that;
   - else, if it is a Fire: the result is **flee**. Anything already taken from creatures on
     this tile is lost to the eater (the prey keep their losses).
3. Dead plants are neither food nor fire.

Garbage and the Garbage Dump regain their vigor in health every week in pass A (visited in
random species order alongside animal species), and **are removed immediately** (clearing
their full footprint tiles) if eating brings their health to 0 (`hazards.md` §3; corrected
2026-11-30, cross-check with R14). While they survive they are a renewable food for garbage
eaters that forage locally (Black and Grizzly Bear, Raccoon, Rat). The Vulture also has bit 14
in its diet but is a flyer: it never eats at a tile, so it never feeds on Garbage or the
Garbage Dump (corrected 2026-11-30, cross-check with R7). Its only garbage food is UberGarbage
(205), a natural type that can appear in its prey table. (confidence: high)

#### Flyers' prey table

Built once per pass A for the species, from the **census populations** of the previous week
(section 14, the first stored value): every type other than its own with census population
> 0 whose food groups (low 16 bits) share a bit with the diet's low 16 bits, weighted by that
population. Prey types include plants (seeds, berries, nectar). The water forms 197–200 are
types of their own here, so Eagle, Hawk, Falcon, Owl and Vulture (diet includes birds) can
prey on them. A land-form duck's weight is its own census count only, with no water form added.
Per individual: draw *u* = rand(*W*), where *W* is the sum of the weights, and take the first
type in type-number order whose running sum of weights exceeds *u*. Then take a uniformly
random live individual of that type. The flyer eats *e* = min(*a*, prey health) from it
(predation).
If the table is empty, or the type has no live individual now, it uses the park-wide pools
(section 10). A flyer that ate prey never tops up from the pools. (confidence: high)

### 10. Insect and fish food pools

Two kinds of pool, both rebuilt once a week in the second park-wide update (the census, step
4 of R1's weekly order), after which pass A of the *next* week consumes them.

**Cell pools (used by non-flyers).** The map is divided into 32 × 32 cells of 4 × 4 tiles;
cell (*i*, *j*) covers tiles 4*i* … 4*i* + 3, 4*j* … 4*j* + 3. When rebuilt:

- insect cell = ⌊*n*<sub>I</sub> / 2⌋ + 2, where *n*<sub>I</sub> is the number of tiles in the
  cell whose food mark includes any of the groups 0, 2, 3, 4, 6, 8, 10, 13 (berries, browsing
  deer, fruit, foliage, tree, nuts, seeds and cones, leaves and bark), so 2–10;
- fish cell = ⌊*n*<sub>W</sub> / 4⌋, where *n*<sub>W</sub> is the number of shallow or deep
  water tiles in the cell, so 0–4.

Cells are numbered *c* = 32·⌊*y*/4⌋ + ⌊*x*/4⌋ (0–1,023). An animal at (*x*, *y*) draws
from cells *c*, *c* − 32 (up: one cell row lower in *y*), *c* + 32 (down), *c* − 1 (left) and
*c* + 1 (right), in that order. It takes from each min(cell, still needed) and reduces the
cell. Numbers outside 0–1,023 are skipped, so the top cell row has no "up" and the bottom row
no "down". The *x* direction wraps by numbering: "left" of a cell with ⌊*x*/4⌋ = 0 is the cell
with ⌊*x*/4⌋ = 31 one row up (none for cell 0), and "right" of ⌊*x*/4⌋ = 31 is ⌊*x*/4⌋ = 0 one
row down (none for cell 1,023). (confidence: high)

**Park-wide totals (used by flyers).**

- fish total *F* = number of shallow or deep water tiles in the park;
- insect total *I* = ⌊(number of tiles whose mark includes any of the groups above) / 8⌋.

A flyer that found no prey: if its diet has fish (bit 16) and *F* > 0, it eats min(*a*, *F*)
and *F* drops by that. Only if *F* = 0 (or no fish bit) does it try insects (bit 15) the same
way with *I*. So a nearly empty fish pool is not topped up from insects. The totals are shared
by all flyers and run down in pass order during the week. (confidence: high)

Insects and fish are never individuals: nothing counts as "insect" or "fish" in the census
supply (section 14).

### 11. Overpopulation

`objects.md` gives the rule (chance (*P* − *Q*)/*Q* of losing ⌊*g*/2⌋) and the caps *Q*. Precisely:

**Two stored population values.** Every natural type has:

1. a **census population**: its live count, stored by the census in the second park-wide
   update (section 14). The flyers' prey tables read it as it is;
2. a **graph population**: its live count, stored in the final per-species pass of the same
   week as the newest entry of its population-graph history.

Both are taken at the end of the week, a few frames apart. They differ only when something
happens between the two (jumping fish vanishing, the player placing, netting or bulldozing).

**Population lookup** for overpopulation and arrivals reads the graph population, with two
rules applied at lookup time to animal types (they are not part of the stored value):

- a type not available to the player (no card, e.g. the water forms 197–200 and the jumping
  fish) looks up as 0;
- for the land forms Mallard Duck, Loon, Swan and Snapping Turtle the lookup adds the water
  form's graph population to the land form's.

So **P** for overpopulation is this lookup, as of the end of the previous week, not the live
count. Water forms are never overpopulated. Plant types look up their own graph population
with neither rule.

- The chance is applied as rand(100) < 100 · (*P* − *Q*)/*Q*, the right-hand side a real
  number (not floored), so it is certain once *P* ≥ 2*Q*.
- Caps (`objects.md`): 100 for birds and large/browsing mammals, 400 medium mammals, 600
  reptiles and everything else.

The loss is not recorded in the unhappiness record. Nothing else happens at the cap: no
emigration, no breeding stop (breeding needs health above ¾ of max, which overpopulation
losses erode). (confidence: high)

### 12. Death, removal and leaving

- **Health 0** (starvation, cold, fights, being eaten, overpopulation, weakness, disturbance):
  the animal dies immediately, during the same update, and is removed from the park. No
  carcass stays; only plants leave dead objects (`objects.md`).
- **Weakness spiral.** An animal below ⌊*h*<sub>max</sub>/4⌋ health takes the "weak" case
  every week: it loses ⌊*g*/2⌋ and does not feed, so it can never recover and dies within
  ⌈(health)/⌊*g*/2⌋⌉ weeks. (Every shipped animal has *g* ≥ 2; the jumping fish have 0.)
- **Starvation**: an animal that finds nothing loses *g* a week (trunc(−*g*)), reaches the
  weak threshold, then follows the spiral. Example: a Deer (*h*<sub>max</sub> 80, *g* 9)
  finding no food goes 80 → 17 in 7 weeks, then −4 a week: dead after about 12 weeks.
- **Old age** (pass D, `objects.md`): once age > lifespan, 1 in 6 each week; death as above.
- **Terrain changes and structures**: animals on a tile whose new level is outside their
  terrain mask, or under a newly placed structure footprint, are removed (`objects.md`).
- **The Net** removes the animal without a death (nothing recorded).
- **Leaving the park:** animals never leave by themselves. Non-flyers cannot step off the
  map; flyers wrap round. There is no emigration when unhappy or crowded. (confidence: high)

### 13. Unhappiness record

Every health loss is tagged with a cause. For natural species available to the player, the
losses are summed per species (water forms count for their land form) into these causes:

| Cause | Comes from |
|---|---|
| climate | cold stress losses |
| water | rainfall losses (plants only) |
| disturbance | disturbance-4 losses on developed land |
| predation | being eaten (by flyers or foragers, including plants eaten) |
| starvation | the feeding formula's losses and fight damage |
| old age | never used: old-age deaths are not recorded |

Untagged losses (weakness, overpopulation, old-age death) are not recorded anywhere. The amount
recorded is the loss asked for, before clamping at 0. Once a week, in the final per-species
pass, each cause's running value becomes *u*<sub>c</sub> ← *L*<sub>c</sub> + ½ *u*<sub>c</sub>,
where *L*<sub>c</sub> is the sum recorded since the previous final pass, and *L*<sub>c</sub>
is cleared. The running total *U* is updated the same way from the sum of all recorded causes.
The running values are real numbers (single-precision floating point), never rounded: a
value that has been nonzero halves each week without losses. It only becomes exactly 0 again
when it underflows, after about 150 loss-free weeks (roughly three game years; more for
large values). In practice "*u*<sub>climate</sub> = 0" means "this species has had no
climate loss for about three years, or never". *L*<sub>c</sub> are whole numbers.
(confidence: high)

A saved park keeps each type's running cause values and the current week's sums, but not the
running total *U*. Loading a park clears all tallies and restores the saved ones, so *U* is 0
until the next final pass folds a week into it, while the cause values carry on. (corrected
2026-11-30, cross-check with R13; question 2)

### 14. Census and arrivals (animal points)

Confirms and sharpens `objects.md`:

- The census runs in the second park-wide update. It sets each natural type's census
  population (section 11, the value flyers' prey tables read) to its live count, and sums
  supply and demand for
  food groups 0–15 only. Supply per group is *g* · population over every natural type in it,
  animals included as prey. Demand is *a* · population over animals whose diet includes it.
  Group 15 (insects) can have demand but never supply; group 16 (fish) is not summed.
- The brood-halving balance of `objects.md` divides as an unsigned number, as R4 says; it is
  negative only for a type with exactly one individual. (confidence: high)
- An attracted type is queued when its population **lookup** (section 11: graph population,
  plus the water form for the four land forms, 0 for animal types without a card) is 0. The
  live count is not used. Arriving animals start as in section 8. (confidence: high)

### 15. Microphone on animals

Extends `interface.md` "Microphone on plants and animals". Picking an animal plays 20010.
The **report type** is the land form for a water form, otherwise the animal's own type. If the
report type is not available to the player (no card; e.g. jumping fish), nothing more is
played. Otherwise a queue of Rizzo voice clips (`RIZZO.SPD` type 10) plays in order. Let
*b* be the individual's voice variant (0 or 1):

1. The species name: 28000 + *N* of the report type.
2. If the individual's health / *h*<sub>max</sub> ≥ 0.6 (**content**), with *f* = the number
   of natural types with at least one live individual whose food groups share a bit with the
   report type's diet (counting types, plants included, and its own type if it eats its kind):
   - *f* ≥ 6: 2900 + *b*; then, if the report type's water unhappiness *u*<sub>water</sub> is
     exactly 0 (always so for animals) and its suitability rating is good (`objects.md`), one
     of 2902 + *b*, 2904 + *b* (coin) (corrected 2026-11-30, cross-check with R10: the tally
     tested is water, not climate);
   - *f* = 5: 2911 + *b*; *f* = 4: 2909 + *b*; *f* ≤ 3: no further line.
3. Otherwise (**unhappy**), with threshold θ = 0.2 · *U*, these lines in this order. θ is
   computed as a real number and rounded to single precision. A cause qualifies when its
   running value is strictly greater than θ. After a park is loaded *U* is 0 (§13), so θ = 0
   and every cause with a non-zero running value qualifies until the next final pass
   (corrected 2026-11-30, cross-check with R13):
   - 3000 + *b*;
   - water, if *u*<sub>water</sub> > θ: when the report type's rainfall classes, read as a
     number (1, 2, 3, …, 7), are less than the park's rainfall class number (1 dry, 2 moderate,
     4 wet), one of 3034 + *b*, 3036 + *b* (coin); otherwise 3032 + *b*;
   - disturbance, if *u*<sub>disturbance</sub> > θ: 3021 + *b*;
   - climate, if *u*<sub>climate</sub> ≠ 0 (any amount, not θ): one of 3002 + *b*, 3006 + *b*,
     3013 + *b* (1/3 each);
   - predation, if *u*<sub>predation</sub> > θ: one of 3016 + *b*, 3018, 3019 + *b* (1/3 each);
   - starvation, if *u*<sub>starvation</sub> > θ: one of 3004 + *b*, 3009 + *b*, 3011 + *b*,
     3015 (1/4 each).

Animals can never get the water line (they take no rainfall losses). The plant variants of
the report (content lines 2913/2915, the dead-plant lines 3023, 3024–3031) are left to R10
(Rizzo). Clips 3015 and 3018 (and the plant line 3023) have a single voice: the variant *b*
is not added to them. What each clip says was not listened to; the cause names above come from the
conditions that select them. (confidence: high for the selection, low for clip contents)

### 16. The Net on animals

As `objects.md`/`interface.md`: on click and on every mouse move with the button held, the
topmost creature under the pointer is picked whose category is Mammals, Birds or Reptiles and
Amphibians and whose layer is visible. It is removed with sound 20026, at no cost and with no
other effect (no death, no record, no hint). Jumping fish count as reptiles, so the Net can
catch them. (confidence: high)

### 17. Jumping fish spawning

In the second park-wide update, before the census, the game makes rand(3) + 1 attempts. Each
picks a random pixel of the **current park view** and converts it to a tile with R2's
pixel-to-tile rule. If the tile is in the map and deep water,
Fish A or Fish B is added there, regardless of fixed objects; the coin choosing between them
is drawn only for a valid tile. Draw order per attempt:
first draw → *px* = draw mod view width, second → *py* = draw mod view height. Fish therefore
only ever appear where the player is looking. (confidence: high; that the view rectangle is
the park view's is medium)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Movement tick | one per 125 ms frame while the clock runs and simulation work is enabled (R1's *r* > 0; §1) | hard-coded | high |
| Progress range / centre | 0–48 / 24 | hard-coded | high |
| Walking speed and frame step *S* | `Speed` key; 1 if absent; 2 before the definition is read | data (animation definition) / hard-coded defaults | high |
| Turn chance at a centre | 1/3 | hard-coded | high |
| Target steering | 90 % (rand(100) ≥ 10); else coin | hard-coded | high |
| Frames per turn | ⌊(`Turn` entries)/4⌋ | data + hard-coded divisor | high |
| Turn group per state 1–8 | 0, 1, 2, 3, 3, 0, 1, 2 | hard-coded | high |
| Fallback list per turning state 1–8 | `Toward`, `Toward`, `Away`, `Away`, `Away`, `Toward`, `Toward`, `Away` | hard-coded | high |
| Near search window | 8 × 8, corner clamp(pos − 4, 0, 120), steps {7, 11, 17, 27, 37, 47, 53, 57} | hard-coded | high |
| Wide search window | 16 × 16, corner clamp(pos − 8, 0, 112), steps {61, 87, 91, 117, 181, 189, 211, 219, 7, 11, 17, 27, 37, 47, 53, 57}, columns ≡ 1, 2 (mod 4) | hard-coded | high |
| Flee target | pos + 3 · (pos − fire), clamped to 0…127 | hard-coded | high |
| Garbage/fire mark | food-mark bit 14 | hard-coded | high |
| Fight trigger food groups | bits 2, 5, 7 | hard-coded | high |
| Fight damage | *g* + rand(*g* + 1), capped at opponent health − 1 | hard-coded | high |
| Food pool cells | 32 × 32 cells of 4 × 4 tiles | hard-coded | high |
| Insect habitat groups | 0, 2, 3, 4, 6, 8, 10, 13 | hard-coded | high |
| Insect cell / fish cell | ⌊*n*/2⌋ + 2 / ⌊*n*/4⌋ | hard-coded | high |
| Insect total / fish total | ⌊*N*/8⌋ / *N* water tiles | hard-coded | high |
| Pool neighbour order | own, up, down, left, right | hard-coded | high |
| Unhappiness decay | ½ per week | hard-coded | high |
| Microphone content threshold | health ≥ 0.6 · *h*<sub>max</sub> | hard-coded | high |
| Problem share threshold | 0.2 · total | hard-coded | high |
| Food-variety lines | ≥ 6: 2900; 5: 2911; 4: 2909 (+ variant) | hard-coded IDs, data clips | high |
| Jumping fish | 1–3 spawn attempts a week in the view; vanish 1/3 per centre; `Speed` 2 | hard-coded / data | high |

## Edge cases and quirks

- **Speed not dividing 24.** With a `Speed` of 5 or 7 an SE or SW walker would overshoot the
  centre and run on to the far end of the track, moving diagonally. No shipped definition has
  such a value; a port may assume *S* divides 24.
- **Speed 2 until first seen.** A species is moved at speed 2 with one-tick turns until one of
  its individuals is drawn near the view (or, for birds, created). A port may read all
  definitions at load instead; the only difference is how far unseen animals wander in the
  meantime. When the definition is finally read, an SE or SW walker in mid-tile (at an even
  *v* reached with step 2) may no longer hit 24 exactly with its real `Speed` (e.g. 3). It then
  overshoots the centre as in the previous quirk, ending a tile further along −*y* (SE) or −*x*
  (SW).
- **Two search cells skipped.** The near and wide searches start at *k* = 2, so cells *q* and
  *q* + *s* are never examined; either can be the animal's own tile. This looks like an
  off-by-two rather than a design choice. A port may reproduce it or not: the only effect is
  that 2 randomly placed cells of the 64 (or of the 256) are left out that week.
- **Prey weights above 32,767.** The random draw has only 15 bits (0–32,767), so when the total
  prey weight exceeds 32,768 the types whose running sum starts above 32,767 are never chosen,
  and the others are favoured. Large flower populations can reach this.
- **Turning at once again.** After a turn ends, the next centre decision can turn again, so
  U-turns take two consecutive turns.
- **The target persists for a week** even after the food is gone; an animal that found its
  food in its own cell's pool steers back towards that tile.
- **Animals are drawn towards garbage** within the near window even if they cannot eat it
  (the near search marks any tile with bit 14 as a target).
- **Fleeing a fire** freezes the animal's health for the week, even if it had already eaten
  from creatures on the fire tile (that food is lost to it).
- **A fight never kills the opponent**, but the attacker can die from it; two wolves (or a
  bear and a deer) sharing a tile fight every week.
- **Weak animals never recover** (section 12).
- **Water forms are never overpopulated**, while their land forms count both forms.
- **Climate line on any amount.** The microphone names climate for any nonzero climate
  unhappiness, while the other problems need more than 20 % of the total.
- **Cell row wrap.** An animal in the first or last column of cells also draws from the far
  end of the neighbouring cell row.
- **Old-age unhappiness is always 0.** No loss is ever recorded under old age, and the report
  has no old-age line.
- After loading a saved park the running total *U* appears to start from 0 until the next
  weekly decay, so every recorded problem is spoken in that first week. (confidence: low)

## How to verify

Observations in the patched original (`docs/research/observations/README.md`):

1. Time a Deer (Speed 3) along single straight segments, or count frames per tile (straight
   runs are short, since it turns with chance 1/3 at every centre). Expect 8 ticks per tile
   (1 s at 8 ticks/s), plus 1–3 extra ticks at each turn. A Beaver or Box Turtle (`Speed 1`)
   should take three times as long per tile.
2. Pause the game: all animals (and visitors and facility animations) freeze mid-step from
   the next frame. Resume: they start again at once if no 5-second rate update fell inside the
   pause, else 0–5 s later (always the latter for pauses over 5 s) (corrected 2026-11-30,
   cross-check with R7).
3. Watch a wolf turn: two ticks of side-on or sweep frames between directions; a Chipmunk (no
   `Turn` list) snaps between directions with one frame.
4. Watch any flying bird: it zig-zags down (or up) the screen and reappears on the opposite
   map edge.
5. Fill a 10 × 10 pond next to land with a Moose nearby and plant Water Lilies (water plants,
   in the Moose's diet): the Moose should drift to the shore and stay around.
6. Start a fire near deer: they walk away from it.
7. Place several Bison on one tile: their health drops weekly from fights even with plenty of
   food.
8. Use the microphone on a well-fed predator in a park with fewer than four of its food types:
   only its name is spoken.
9. Jumping fish appear only in deep water in the visible part of the park; scroll away and
   none appear there.
10. Catch a jumping fish with the Net (sound 20026).

## Confidence and open questions

Overall: **high** for movement, turning, frame selection, foraging, pools, fights, death and
the microphone line selection, all traced directly; **high** for the tick rate and its
work-rate condition (§1, settled with R7); **medium** for the on-screen description of turn-frame art (two
species examined); **low** for what the voice clips say.

Open questions:

- The spoken content of voice clips 2900–2921 and 3000–3037 (R10 can listen and confirm the
  cause names, e.g. which water line is "too dry" and which "too wet").
  *Answered (2026-11-30, R10):* the cause names hold. 3032/3033 "He/She is very thirsty" is
  too dry; 3034–3037 "…too (darn) much water" is too wet; *b* = 0 lines say "he", *b* = 1
  "she". Clip contents are listed in `rizzo.md` §10.
- Whether the movement tick can run more than once in a late frame (a catch-up path was seen
  for simulation work only).
- The running total after loading a saved park (save format task).
- Structure use of `Toward`/`Loop`/`Away` is summarized only; R7 owns it.

## Questions from implementation

1. **Food-shortage brood halving** (3B, 2026-11-30; `objects.md` "Edge cases and quirks",
   confirmed by R6 but not specified here). What exactly is "its diet's census balance per
   individual"? The port takes Σ (supply − demand) over the diet's groups 0–15 from the last
   census, divided by the type's live count at the breeding pass, so it is negative only for
   a lone individual with a negative balance; the halving coin is drawn per individual
   (after its season roll and the age and health checks, before rand(*b* + 1)). Open:
   whether the balance is summed over the diet's groups (or taken per group, or for one
   group); whether groups 15 (insects, demand only) and 14 count; which population divides
   (live count, census population, graph population); and where the coin falls in the draw
   order.

   **Answer (R13, 2026-11-30):** The port's reading is right on every point but the coin's place
   in the draw order.
   - **Balance.** One sum over every group 0–15 in the type's diet: Σ (supply − demand) from
     the last census (the previous week's second park-wide update; pass C runs before this
     week's census). Groups 14 and 15 count like the others, so an insect eater's demand in
     group 15, which never has supply, pulls the balance down. Group 16 (fish) is not in it.
     The sum is kept as an unsigned 32-bit number (wrapping), then divided, unsigned, by the
     type's **live count** at the moment pass C reaches the type (not the census or graph
     population). The quotient is read as signed, so it is negative only for a lone individual
     with a negative balance, as `objects.md` says. It is computed once per type, before its
     individuals are visited, and only for animal types; plants never halve.
   - **Draw order per individual:** the season roll; then, if age ≥ 24 and the health tests
     pass, the brood draw *n* = rand(*b* + 1); then, only if the balance is negative, the
     coin. On heads *n* becomes ⌈*n*/2⌉. The coin comes **after** rand(*b* + 1), not before it,
     and is drawn even when *n* = 0. The halving applies to the drawn *n*.
   - Health test for animals (for reference): at least ⌊*h*<sub>max</sub>/4⌋ and more than
     *h*<sub>max</sub> − ⌊*h*<sub>max</sub>/4⌋.

   Confidence: high. Port: only the draw order differs (sequences aren't reproduced, so this
   doesn't change behaviour).

2. **(O3b, `docs/formats/prk.md`) `NSPC` +0x10 and +0x14.** O3b observed two single-precision
   values in each saved species record that halve week by week and look like the starvation
   and predation running values of §13. Are they?

   **Answer (R13, 2026-11-30):** Yes. In a saved species record (offsets from the start of the
   record, after its type number at +0x00), the running cause values of §13 are stored as
   single-precision numbers in this order:
   - +0x04 climate;
   - +0x08 disturbance;
   - +0x0C water;
   - **+0x10 starvation** (the feeding formula's losses and fight damage);
   - **+0x14 predation** (being eaten);
   - +0x18 old age, which nothing feeds, so it is always 0.

   They are followed by the same causes' sums for the current, not yet folded week, as
   unsigned 16-bit numbers:
   - +0x1C climate;
   - +0x1E disturbance;
   - +0x20 water;
   - +0x22 starvation;
   - +0x24 predation;
   - +0x26 their total.

   That explains O3b's "+0x22 on some animals, +0x26 equal to it": a save made part-way through
   a week, after pass A recorded starvation but before the final pass folded it. +0x28 is a copy
   of the type's flag byte. On load only its lowest bit is read back: the "identified" mark of
   `pda.md`. The running **total** *U* is **not** in the record. Loading a park first clears
   every tally of every type, then restores the values above, so after a load *U* is 0 until the
   next final pass folds a week into it (§13 corrected). Values are kept on the type the loss is
   recorded on (the land form, a tree's mature stage), so the other stages' and forms' records
   hold zeros. Confidence: high. Port: whatever reads or writes `.PRK` records should map these
   fields. The post-load *U* = 0 matters in the first week after a load in two places. The
   census shows no marks (`pda.md` Park Census). In the microphone report θ = 0.2 · *U* = 0, so
   every non-zero cause qualifies (§15, `rizzo.md` §10). Plants use the same record, so a
   plant type's total (`plants.md` §11) is likewise unsaved and 0 after a load (corrected
   there).

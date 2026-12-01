# Visitors and structures: behaviour spec

> Provenance: research task R7; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); data
> `SIMPARK.SPD` (object table, animation definitions) and `RIZZO.SPD` from the player's copy;
> 2026-11-30.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: pending.

## Summary

Visitors are the people walking the park. They are not stored in the object table: the game
builds one extra, built-in creature type for them. A visitor arrives when the player builds a
facility (through the arrival queue of [`objects.md`](objects.md#attraction-and-arrivals)) or
when a gazebo is rented; it then wanders the land, following paths where it finds them, and
uses a facility when it happens to step into it from the facility's entrance tile. While a
facility is in use the visitor is not in the park as a walker: the facility plays its arriving,
in-use and leaving animations in the visitor's colours, then puts a visitor back on its exit
tile. Visitors drop litter (Garbage), which trash cans prevent; litter feeds the Garbage Dump
disaster, and the number of visitors feeds the fire and kudzu disasters and the year-end Park
Revenue. Visitors have no happiness, needs, age limit or way of leaving the park on their own.

Terms used below:

- **frame**: one 125 ms display frame of the park view ([`clock-and-money.md`](clock-and-money.md#real-time-pacing)).
- **facility**: an individual structure (category People Stuff) whose type has an entrance,
  i.e. a non-zero `EntryTile` (or record entrance) offset. In the shipped data: Swingset,
  Slide, Hot Dog Stand, Merry-Go-Round, Outhouse, Drinking Fountain, Tent, Bench and Picnic
  Table. Gazebo, Fountain, Fire Hydrant, Campfire, the two awards and Trash Can have no
  entrance and are never entered by a visitor.
- **anchor**, **footprint** *s*, **entrance**: as in [`objects.md`](objects.md#people-stuff-and-other-structures).
  Offsets (*dx*, *dy*) are relative to the anchor; the footprint covers *dx* = 0 … *s* − 1,
  *dy* = −(*s* − 1) … 0.
- **directions**: the four walking directions −*y*, +*x*, +*y*, −*x* (screen up-right,
  down-right, down-left, up-left; [`park-rendering.md`](park-rendering.md#8-animals-and-visitors)).
  A **90° turn** changes −*y*/+*y* into −*x* or +*x*, and −*x*/+*x* into −*y* or +*y*.
- **progress *v***: a walker's position along its tile, 0–48, centre 24, as in
  [`park-rendering.md`](park-rendering.md#8-animals-and-visitors) §8.
- `rand(n)`: the game's random generator, uniform 0 … *n* − 1 ([`objects.md`](objects.md#constants)).

## Data it reads

| Data | Use |
|---|---|
| `SIMPARK.SPD` type 1, ID 30000 (visitor animation definition) | `Speed` (3): progress per frame; `Toward` 1..8 and `Away` 9..16: walking frames (BaseID 30000); `Simple 1`. No `Turn`/`Loop` list. |
| `SIMPARK.SPD` type 1, 30000 + 50 · *N* (structure definitions) | `EntryTile`, `ExitTile`, `Toward`, `Loop`, `Away`, `LLinger` (meanings in [`objects.md`](objects.md#animation-definitions-type-1)). |
| Object table (type 3) structure extension | footprint, visitor draw, entrance offset ([`objects.md`](objects.md#record-layout)). |
| `RIZZO.SPD` type 5, groups 1000, 1100, 1200, 1300 | visitor remarks for the microphone (36, 16, 13 and 9 lines). |

The visitor type itself is built in (hard-coded): type number 0, no category bits, terrain
mask land only, price 0, *h*<sub>max</sub> 85, vigor 1, appetite 1, lifespan 2,400 weeks.
Only the terrain mask matters: visitors never gain or lose health, never feed, never breed
and never die of age (see [Removal](#7-how-a-visitor-is-removed)). (confidence: high)

A note on the animation keywords: `Turn` and `Loop` fill the same list. A definition that
has both keeps whichever comes last. No shipped definition has both. (confidence: high)

## Behaviour

### 1. Where visitors come from

There are exactly three sources. Nothing else creates visitors: there is no steady stream
of arrivals and no park entrance.

**a. The arrival queue.** Placing a structure whose type has a non-zero *visitor draw* queues
the visitor type ([`objects.md`](objects.md#attraction-and-arrivals)). Loading a saved park
re-adds every structure and so probably does the same (confidence: medium). The queue holds each type at most once, so
at most one visitor arrival is ever pending, however many facilities are built in a row.
Once a week (the second park-wide update, `clock-and-money.md`) one entry is taken from the
queue. The queue is a stack: the **most recently queued** type is taken first, and when a
twenty-first type is added, the **oldest** entry is dropped (this corrects `objects.md`). When
the entry taken is the visitor type:

1. The game draws structure types in a random order (each type at most once) until it finds
   one that has individuals in the park and a non-zero visitor draw. It takes a random
   individual of that type, *uniformly among that type's individuals* (so the choice is not
   uniform over all facilities: one Bench among ten Swingsets is as likely to be chosen as
   all the Swingsets together).
2. The arrival tile is that structure's anchor plus (rand(7) − 3, rand(7) − 3), each
   coordinate then clamped to 0 … 127.
3. If no such structure exists, or the clamped tile is (0, 0), the tile is instead
   (1 + rand(126), 1 + rand(126)).
4. The visitor arrives only if that tile is land and not occupied land (paths, Packed Earth
   and Garbage tiles are fine; see [section 8](#8-litter-and-garbage)). Otherwise this
   week's arrival is lost.

(confidence: high)

**b. Gazebo rentals** (emails, [`clock-and-money.md`](clock-and-money.md#email-money)).
Accepting a rental picks a random Gazebo and places the stated number of individuals around
it, each on a tile (*g<sub>x</sub>* + 5 − rand(10), *g<sub>y</sub>* + 5 − rand(10)) (so −4 … +5
from the Gazebo's anchor), clamped to 1 … 126 in each coordinate, redrawn until the tile is
land and not occupied land. If one individual's first tile and 500 redraws are all refused,
the rental stops placing (that individual and the rest are not placed, those already placed
stay) and then finishes as usual: the money is paid and the gazebo goes to the arriving state
below. The error is caught by the rental itself and nothing is shown. (corrected 2026-11-30,
cross-check with R13: this said the rental was abandoned and no money was paid; confidence:
high) The
individuals are visitors, except for the Deer Hunter's club, which places 40 **Deer** (type
111) instead (this corrects `clock-and-money.md`). Then the money is paid, and the chosen
Gazebo goes straight to the **arriving** state ([section 5](#5-using-a-facility)) without
anyone inside. Placing these individuals plays no sound and costs nothing; the Deer start like
any new animal ([`animals.md`](animals.md#8-new-individuals) section 8). (confidence: high)

**c. A facility being left** ([section 5](#5-using-a-facility)): a visitor reappears on the
facility's exit tile.

**A new visitor** (sources a and b) gets, drawing in this order:

- a random walking direction, each of the four with probability 1/4 (one draw; the same
  rule as "all other animals" in [`animals.md`](animals.md#8-new-individuals) section 8);
- a **colour set** *n* = rand(108), uniform over 0 … 107 (section 9);
- progress *v* = 24 (the centre of its tile), no turn in progress, age 0, health 85.

A visitor coming out of a facility (source c) is created the same way, so it also uses up
both draws, and then has its colour set replaced by the one the facility kept from the
visitor who went in, and its direction and progress by those given in section 5.
(confidence: high)

**Random draws, in order** (all from the single generator of R1):

- Arrival (source a): when the visitor type is taken from the queue, the structure type is
  found with R1's pass-order procedure ([`clock-and-money.md`](clock-and-money.md) Q4 "Pass
  order") over all object-table types, with two differences: one draw is made and discarded
  before the first pick, and the draw for the next position is made right after each pick,
  before the picked type is tested (so the draw following the successful pick is made too,
  unless no types remain). Then one draw for the individual (made even when the type has a
  single individual), then *x*, then *y* of the scatter; if the fallback tile is needed, *x*
  then *y* again; then the two creation draws above if the visitor is placed.
- Gazebo rental (source b): one draw for the Gazebo; then for each individual *x* then *y*
  (repeated per failed try), then its creation draws (Deer: one direction draw, as in
  `animals.md`).
(confidence: high)

### 2. When visitors move

Visitors move in the frame loop, not in the weekly simulation. A **working frame** is a
125 ms frame in which the clock is running and simulation work is enabled (R1's rate
*r* > 0). In each working frame there is exactly one **tick** (a late frame still has one):

1. every species with individuals, in object-table order (type number), is handled once: an
   animal species moves its individuals ([`animals.md`](animals.md#1-ticks) section 1), a
   structure type advances the in-use animations of its individuals (section 5), plants do
   nothing. So structure types 173–196 come after the animals 101–172 and before the water
   forms 197–200 and the jumping fish 206–207;
2. then every visitor takes one movement step, in the order the visitors were added to the
   park.

So 8 steps per second. Pausing stops ticks from the very next frame (no lag). After resuming,
ticks restart together with simulation work: at once if no 5-second rate update fell inside
the pause, otherwise at the next rate update, 0–5 s later
([`clock-and-money.md`](clock-and-money.md#starting-and-resuming-the-clock)). Ticks do not
wait for a week's 5 s floor: visitors and facility animations keep moving after a week's work
is done. (confidence: high)

### 3. One movement step

A visitor is either **walking** in one of the four directions or **turning**. Visitors use
exactly the turning states 1–8 of [`animals.md`](animals.md#5-turning-states-18) section 5:
every 90° turn below enters the state that table gives for the current direction and the
chosen side.

**Between centres (v ≠ 24).** The visitor advances *v* by its speed *p* as in R2 §8 and
`animals.md` section 3: moving −*y* it adds *p* and, on reaching 48, becomes the tile
(*x*, *y* − 1) at *v* = 24; moving −*x* it subtracts *p* and, on reaching 0, becomes
(*x* − 1, *y*) at *v* = 24; moving +*x* or +*y* it has already changed tile when it set off
and walks in to the new tile's centre. Going from one tile centre to the next is 24 units in
every direction, so at speed 3 it takes 8 frames: **1 s per tile**. Nothing else happens
between centres.

**Turning.** The visitor has no `Turn` list (*m* = 0 in `animals.md` section 5), so a turn
lasts one frame: in the frame of the decision it enters its turning state and is drawn with
that state's frame (section 6). In the next frame it takes the new direction at the centre,
still at *v* = 24 and without moving, and in the frame after that it makes its next decision.
A turn therefore costs two frames.

**At a tile centre (v = 24, walking)** the visitor makes a **decision**:

1. If its own tile holds a path (a Dirt Path, on land or a bridge) that is joined to at least
   one neighbour, then with probability 94/100 it **follows the path** (section 4); the
   remaining 6/100 fall through to wandering.
2. Otherwise it **wanders**: with probability 1/3 it makes a 90° turn, left or right with even
   odds; with probability 2/3 it **tries to step** straight on.

**Trying to step** in direction *d* from tile *A* to the neighbouring tile *B*:

- *B* must be inside the map, and either
  - *B* is land and not occupied land (a structure footprint; path, Packed Earth and Garbage
    tiles do not count as occupied), or
  - *B* holds a Dirt Path, Packed Earth or Garbage object, whatever its terrain (so visitors
    cross bridges), or
  - *B* is part of a facility that is **free** (section 5) and *A* is exactly that facility's
    entrance tile. The facility becomes **reserved**.
- If the step is allowed, the visitor sets off: moving +*x* it becomes tile *B* at once at
  *v* = *p*; moving +*y* it becomes *B* at once at *v* = 48 − *p*; moving −*y* it stays on *A*
  with *v* = 24 + *p*; moving −*x* it stays on *A* with *v* = 24 − *p*.
- If the step is not allowed, the visitor makes a 90° turn, left or right with even odds
  (this frame is its turn; it does not move).

Water without a bridge, occupied land and the map edge therefore all turn visitors back. A
visitor never reverses in one decision; it can only come back after two turns.

**Changing tile.** Whenever a visitor's tile changes and the new tile is part of a facility,
the visitor goes in: see section 5. Paths, Packed Earth and Garbage are not facilities in
this sense. (confidence: high for all of section 3)

### 4. Following a path

The path tile's joins (R4, [Paths and bridges](objects.md#paths-and-bridges)) say which of
its four neighbours continue the path: another path, or a facility whose entrance is this
tile. Relative to the visitor's current direction *d*, call the join in direction *d*
**straight on** and the two joins at 90° the **side joins** (the join behind the visitor is
ignored).

- If there is a straight-on join, and either there are no side joins or a coin toss says so
  (even odds), the visitor **tries to step** straight on (section 3).
- Otherwise, if there is at least one side join, the visitor turns toward a side join: the
  only one, or either of the two with even odds.
- Otherwise (no join ahead or to the sides, i.e. a dead end facing outward or a path the
  visitor is leaving backwards), it **wanders** as in section 3.

After a turn the next frame's decision is made afresh with the new direction, so at a
junction a visitor may turn more than once before it moves on. Because a facility whose
entrance is the path tile counts as a join, visitors on a path that leads to an entrance
tend to walk into the facility. Visitors do not look for facilities or paths beyond their own
tile; there is no target-seeking. (confidence: high)

### 5. Using a facility

Every individual structure other than a Dirt Path, Packed Earth or Garbage is in one of five
states. A structure without an entrance stays **free** for good, except a rented Gazebo
(below). A facility goes through them as follows:

| State | Shown | Changes to |
|---|---|---|
| **free** | still image | **reserved**, when a visitor standing at the centre of the entrance tile is allowed to step into the footprint (section 3) |
| **reserved** | still image | **arriving**, when that visitor's tile changes to a footprint tile (at once when it set off moving +*x* or +*y*; when moving −*x* or −*y*, after the walk to the footprint tile's centre, 8 frames = 1 s at speed 3) |
| **arriving** | `Toward` frames | **in use** at the end of the list, or **leaving** if the type has no `Loop` list |
| **in use** | `Loop` frames, repeated | **leaving**: at the end of each pass through the list, with probability 1/*k*, *k* = `LLinger` (default 3), provided the type has an `Away` list; otherwise another pass |
| **leaving** | `Away` frames | **free** at the end of the list; a visitor is put back (below) |

**Entering.** A visitor's tile can only change to a footprint tile in the step that
reserved the facility, from its entrance tile (section 3). At that moment the facility
records the visitor's colour set and switches to **arriving** at the first `Toward` frame,
and the visitor is **removed from the park**. The reservation made when the visitor set off is
what keeps others out during that walk. (Were a visitor ever to reach a footprint tile from
anywhere but the entrance, it would vanish and the facility would stay as it was; the rules
of section 3 make this impossible.)

**Animation timing.** The arriving, in-use and leaving lists advance one entry per working
frame (125 ms), in the frame loop of section 2; the type's `Speed` is not used. Each list
entry is shown for exactly one frame, so an animation of *n* entries lasts *n*/8 s. The
in-use loop is repeated a geometric number of times with mean *k*. Expected times in the
shipped data (*T*, *L*, *A* = list lengths):

| Facility | *T* | *L* | *A* | *k* | expected visit |
|---|---|---|---|---|---|
| Swingset | 4 | 10 | 9 | 3 | 5.4 s |
| Slide | 12 | none | 12 | n/a | 3.0 s |
| Hot Dog Stand | 22 | none | 18 | n/a | 5.0 s |
| Merry-Go-Round | 1 | 24 | 1 | 5 | 15.3 s |
| Outhouse | 15 | 1 | 13 | 30 | 7.3 s |
| Drinking Fountain | 10 | 4 | 10 | 5 | 5.0 s |
| Tent | 7 | 1 | 7 | 10 | 3.0 s |
| Bench | 4 | 1 | 5 | 40 | 6.1 s |
| Picnic Table | 5 | 1 | 5 | 3 | 1.6 s |
| Gazebo (rentals only) | 4 | 4 | 4 | 60 | 31 s |

(Expected visit = (*T* + *k* · *L* + *A*) / 8 s; derived from the data and the rules above.)

**Coming out.** When the leaving list ends, the facility becomes **free** and a new visitor
is created on the **exit tile**, anchor + exit offset (`ExitTile`, defaulting to the
entrance). It takes the facility's recorded colour set, and its direction is away from the
footprint, chosen by the first of these that matches the exit offset (*dx*, *dy*):

| Exit offset | Walks | Starts at |
|---|---|---|
| *dx* = −1 | −*x* | *v* = 24 |
| *dx* = *s* | +*x* | *v* = *p* (walking in from the footprint side) |
| *dy* = 1 | +*y* | *v* = 48 − *p* |
| *dy* = −*s* | −*y* | *v* = 24 |

If none matches (an exit not beside the footprint), or the exit tile is outside the map, no
visitor is created and that visitor is lost. The exit tile's terrain and contents are not
checked. All shipped facilities have an exit beside the footprint. The visitor that comes out
is a new individual (age 0) apart from its colour set; it reaches the centre of the exit tile
and decides normally (section 3). Since a path joined to the entrance usually leads back in,
a visitor may use the same facility again at once. (confidence: high)

**What "in use" blocks.** Only other visitors: a facility that is not free counts as blocked
in section 3, so they turn away from its entrance. Nothing else checks the state (the
bulldozer removes a facility in any state, and the visitor inside is then lost).

**Sound.** A visitor entering a Merry-Go-Round (181) queues sound 20085, which plays the next
time an in-use Merry-Go-Round is drawn. No other facility makes a sound for visitors.
(confidence: high for the trigger, medium that this is the only one) (corrected 2026-11-30,
cross-check with R8: a gazebo rental also queues a sound, per rented entry, which plays the next
time any in-use Gazebo is drawn; see `events.md` §4.5. There is a single pending-sound slot
holding one sound and one facility type, so a rental and a Merry-Go-Round entry replace each
other's pending sound.)

**Gazebo.** The Gazebo has no entrance, so visitors never use it. A rental sets one Gazebo
straight to **arriving** with no visitor inside; it runs through its lists like any facility
(drawn with colour set 0, the facility's initial value) and when it ends, no visitor comes out,
because an exit offset of (0, 0) matches no row of the table. If the chosen Gazebo is still
animating from an earlier rental, it restarts at the first `Toward` frame. (confidence: high)

### 6. Drawing visitors

R2 §7–§9 describe the drawing. Three points belong here:

- **Walking frames.** Moving +*x* or +*y* (toward the viewer) a visitor shows `Toward` frame
  ⌊*u* / *p*⌋ mod 8, moving −*x* or −*y* `Away` frame ⌊*u* / *p*⌋ mod 8, where *u* = *v* when
  moving +*x* or −*y* and *u* = 48 − *v* when moving +*y* or −*x* (the same table as
  `animals.md` section 6, including its mirroring). In its one turning frame it is drawn as an
  animal without a `Turn` list (`animals.md` section 6, "Turning", *n* = 0): the first
  `Toward` frame for turning states 1, 2, 6, 7 (ending +*x* or +*y*), the first `Away` frame
  for states 3, 4, 5, 8, mirrored for states 5–8 (R2 §8: side 1). (confidence: high)
- **Speed before the definition is read.** The visitor's speed *p* comes from definition 30000,
  which is read the first time a visitor is drawn. Until then *p* = 2 (hard-coded default), so
  visitors that arrive while none is on screen walk at two thirds of their normal speed until
  one is drawn. A port may simply use 3. (confidence: high)
- **Visibility.** Visitors are shown and picked when the People Stuff layer is visible.
  (confidence: medium)

### 7. How a visitor is removed

There is no deliberate "leaving the park": visitors never age out (age is counted, weekly,
but never checked), never starve and never walk off the map. A visitor disappears only when:

- it enters a facility (it reappears at the exit, section 5; while inside it does not exist);
- a structure footprint is placed over its tile ([`objects.md`](objects.md#people-stuff-and-other-structures);
  Dirt Path, Packed Earth and Garbage do not do this);
- its tile becomes water ([`objects.md`](objects.md#terrain-changes); visitors are removed
  like animals whose terrain mask misses the new level);
- a disaster clears its tile (fire, Garbage Dump, and Alien Tiles laid on land; see
  [`hazards.md`](hazards.md)) (corrected 2026-11-30, cross-check with R9).

The Net and the bulldozer do not pick visitors. (confidence: high, including the disasters,
confirmed by R9)

### 8. Litter and garbage

**Who, when, where.** Once a week, in the first park-wide update (before the arrival), every
visitor walking the park, in order, has its age increased by 1 and then, with probability
20/1000, tries to drop litter on **its own tile** (the tile it currently counts as standing
on, section 3).

**Conditions.** Only what lies on the tile matters, not its terrain: a visitor standing on
water (section 5, "Exit onto anything") can litter there too. The drop is refused if the tile
holds any of: a tree stage whose *offspring type* is non-zero (mature
trees, poles, and the Cherry, Palm, Ponderosa and Sycamore saplings; dead or alive), Garbage,
a Dirt Path, or a structure other than Packed Earth. Any other plant (live or dead shrub,
grass or flower, other saplings) or Packed Earth on the tile is **replaced** by the litter.

**Trash cans.** Let the protection *P* start at 0. For each Trash Can (176) in the park, with
(Δ*x*, Δ*y*) the tile offset from the visitor and *d*² = Δ*x*² + Δ*y*²:

- if *d*² < 64 (closer than 8 tiles), *P* = 1000;
- else if *d*² < 1024 (closer than 32 tiles), *P* ← *P* + ⌊64,000 / *d*²⌋.

The sum stops as soon as *P* reaches 1000 and is capped at 1000. The litter is dropped if
rand(1000) ≥ *P*. So one can within 8 tiles prevents litter entirely; one at 10 tiles
(*d*² = 100) leaves a 36 % chance; cans beyond 32 tiles do nothing. (confidence: high)

**Draw order.** For each visitor in turn: one draw for the 20/1000 chance; if it succeeds and
the tile's contents allow a drop, one draw for rand(1000), made even when *P* = 1000. A
refused tile makes no further draw. Placing the Garbage makes no draw. (confidence: high)

**Side effects.** A drop plays no sound and touches neither the money nor any spending line.
A plant or Packed Earth it replaces is simply taken out of the park first: it does not die,
leaves no dead plant, and no cause of death or predation is recorded; its type's population
is one less from then on. (confidence: high)

**The garbage object.** Litter is one individual of type **Garbage** (188, special kind 8),
placed like a 1 × 1 structure. Garbage, Dirt Path (173) and Packed Earth (174) are **ground coverings**
([`objects.md`](objects.md#people-stuff-and-other-structures) step 4):

- their tiles become developed land but **not occupied land**;
- placing one does not remove the animals and visitors on the tile (the litterer stays);
- visitors walk over them, and over paths on water (section 3).

Garbage blocks planting like any fixed object, and nothing else is affected by it. It does not
age, but it **is removed immediately** (clearing its tile) if local foraging brings its health
to 0 (`hazards.md` §3). Each week, in pass A (visited in random species order alongside animal
species), every surviving Garbage regains 2 health (its vigor) up to 15. Animals whose diet
includes the garbage food group (bit 14) and that forage locally (Black Bear, Grizzly Bear,
Raccoon, Rat; [`animals.md`](animals.md)) can eat the health of Garbage and Garbage Dump
objects on tiles they forage. The Vulture also has bit 14 but is a flyer, which never eats at
a tile, so it does not eat Garbage. (corrected 2026-11-30, cross-check with R14; confidence:
high)

**Garbage Dump.** Litter is the link between visitors and the Garbage Dump (189): every
5-second disaster roll (section 10) adds 0.2 + 0.2 *G* to a dump pressure *C*, where *G* is
the number of Garbage objects, capped at 1000. A roll that picks the dump (1 in 4) creates a
Garbage Dump with chance 1/(1201 − ⌊*C*⌋) and resets *C* to 0. Trash cans have no other
effect (they are never emptied and do not remove existing litter). (confidence: high for the
formula; what the dump does is in `objects.md` and a future disaster spec)

### 9. Colour sets and remarks

**Colour set.** Each visitor carries a colour-set number *n*, 0 … 107, drawn uniformly at
creation (section 1). The 108 sets are R2's table extended to six shirt colours
(*n* = 18 *a* + 3 *b* + *c*, *a* = 0–5; see the corrected
[`park-rendering.md`](park-rendering.md#9-visitor-colours) §9). A facility in use is drawn with
the colour set of the visitor inside, and the visitor that comes out has the same set, so a
visitor keeps its colours (and voice, below) for good. (confidence: high)

**Microphone.** The microphone on a visitor (after sound 20010, `interface.md`) plays one
remark from `RIZZO.SPD` type 5: with *g* = *n* mod 4, the sound with ID
1000 + 100 *g* + rand(*c<sub>g</sub>*), where *c* = (36, 16, 13, 9). The counts are hard-coded
and equal the number of entries in those groups. So the voice group is fixed per visitor and
the line is random each time. A facility in use is not a visitor for the microphone (it
gives no remark). (confidence: high)

### 10. What the number of visitors affects

Let *V* be the number of visitors walking the park at the moment of counting. Visitors inside
a facility (states arriving, in use, leaving) do not exist as walkers and are **not
counted**.

- **Park Revenue.** At the year-end *V* is the visitor count in R1's 10 · *V*
  ([`clock-and-money.md`](clock-and-money.md#year-end-each-time-s-becomes-a-multiple-of-48)). This answers R1's open question.
- **Disasters.** Every 5 s of real time while the clock runs (R1), unless a fire, kudzu,
  Garbage Dump or Alien Tile is already in the park (then the roll, including the
  accumulation below, is skipped) and unless disasters are switched off for the park (a
  per-park setting; which control sets it is not known), the game adds to four pressures and then rolls one of four disasters (rand(4)).
  The visitor-related ones:
  - fire pressure *A* ← min(950, *A* + 0.1 + 0.2 *V* + 0.3 *F*), *F* = number of Campfires
    (201); if fire is rolled, a fire starts with chance 1/(1001 − ⌊*A*⌋), and *A* ← 0 when it
    does;
  - kudzu pressure *B* ← *B* + 0.02 + 0.02 *V*, and if *B* > 750 then *B* ← 800; if kudzu is
    rolled, it starts with chance 1/(801 − ⌊*B*⌋), and *B* ← 0 when it does (so once *B*
    passes 750 the next kudzu roll is certain);
  - the dump pressure *C* of section 8.

  The fourth pressure does not involve visitors. When the roll picks the dump, the fourth
  disaster also gets its own chance check in the same 5 s turn, straight after the dump's
  (whether or not a dump was created); so the fourth disaster is checked on half of all rolls,
  the other three on a quarter each. (confidence: high for the formulas; the disasters
  themselves are outside this spec)
- **Rizzo's hints.** *V* also feeds Rizzo's advice (a "trampling" hint becomes eligible when
  there are visitors and fewer than ⌊*V* / 20⌋ path tiles, or no path at all). The hint system
  belongs to its own spec. (confidence: medium)

### 11. Happiness

Visitors have no happiness, satisfaction or needs. Nothing about a visitor (age, health,
facilities used, litter, crowding, nature around it) is ever evaluated, and the number of
visitors is not tied to how good the park is: it depends only on how many facilities were
built (section 1). The game's happiness calculations concern plants and animals.
(confidence: high)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Visitor type terrain | land only | hard-coded | high |
| Visitor *h*<sub>max</sub>, vigor, appetite, lifespan | 85, 1, 1, 2,400 weeks (none has an effect) | hard-coded | high |
| Visitor speed *p* | 3 (2 until definition 30000 is first read) | data (type 1 ID 30000 `Speed`); default hard-coded | high |
| Visitor walking frames | `Toward` 8, `Away` 8 | data (type 1 ID 30000) | high |
| Movement and facility animation rate | one step per working 125 ms frame | hard-coded | high |
| Arrival queue | stack of 20 types, newest taken first, oldest dropped when full | hard-coded | high |
| Arrival scatter | anchor + rand(7) − 3 per axis, clamp 0 … 127; fallback 1 + rand(126) | hard-coded | high |
| Gazebo rental scatter | anchor + 5 − rand(10) per axis, clamp 1 … 126, 500 retries | hard-coded | high |
| Deer Hunter's rental | 40 Deer (type 111) | hard-coded type; count from the email table (R1) | high |
| Colour sets | 108, uniform | hard-coded | high |
| Path following chance | 94/100 per decision | hard-coded | high |
| Wander turn chance | 1/3 per decision | hard-coded | high |
| Default `LLinger` | 3 | hard-coded | high |
| Merry-Go-Round sound | 20085 | hard-coded | high |
| Litter chance | 20/1000 per visitor per week | hard-coded | high |
| Trash Can protection | full within *d*² < 64; ⌊64,000 / *d*²⌋ within *d*² < 1024; cap 1000 | hard-coded | high |
| Garbage regrowth | +2 health per week, cap 15 | data (Garbage record vigor 2, *h*<sub>max</sub> 15) | medium |
| Remark groups | `RIZZO.SPD` type 5, 1000 + 100 *g*, counts 36, 16, 13, 9 | hard-coded counts; data sounds | high |
| Fire pressure | +0.1 + 0.2 *V* + 0.3 Campfires per 5 s, cap 950, chance 1/(1001 − ⌊*A*⌋) | hard-coded | high |
| Kudzu pressure | +0.02 + 0.02 *V* per 5 s, jumps to 800 above 750, chance 1/(801 − ⌊*B*⌋) | hard-coded | high |
| Dump pressure | +0.2 + 0.2 Garbage per 5 s, cap 1000, chance 1/(1201 − ⌊*C*⌋) | hard-coded | high |
| Trample hint threshold | 20 visitors per path tile | hard-coded | medium |

## Edge cases and quirks

- **One pending visitor at a time.** Building ten facilities in one week yields one arrival
  that week and nothing more: the queue holds the visitor type once. Each later placement
  queues it again only if it is not already waiting. Other queued arrivals (attracted
  animals) compete for the one weekly slot, newest first.
- **Visitors inside facilities don't pay.** The year-end count misses everyone who is on a
  swing at that moment.
- **Reserved forever.** If the visitor that reserved a facility disappears before its tile
  changes (it can only be removed in that one-second window by a structure placed on it, a
  terrain change or a disaster), the facility stays reserved and no visitor can use it again
  until it is bulldozed. The state is saved with the park.
- **Lost visitors.** A facility whose exit is not beside its footprint, or is off the map,
  swallows its visitors. None in the shipped data.
- **Exit onto anything.** A visitor is put back on the exit tile even if that tile is water
  or occupied. It then walks on by the normal rules (it may be stuck if no neighbour is
  passable), and it can drop litter there, even on water.
- **Litter can replace plants and Packed Earth**, but never a mature tree or a pole.
- **Colour set 0** (1 visitor in 108): a walking visitor with set 0 is drawn with no colour
  substitution at all, i.e. with the art's own trousers (210, 244) and hair (57) instead of
  set 0's (244, 242; 55). Facilities in use always substitute, so the same visitor changes
  trouser and hair colour while on a swing. Drawing a set-0 walker also leaves R2's shared
  substitution table as it was (so it does not count as "the visitor drawn last" for R2's
  index-119 quirk). (confidence: high for both; whether the BEAUREGARD cheat recolours a
  set-0 walker is an open question) (answered 2026-11-30, R12: it does not. The cheat only
  changes the substitution colours, and a set-0 walker is drawn without substitution, so it
  keeps the art's colours. In-use frames, set 0 included, are recoloured. See
  `park-rendering.md` §9.)
- **Kudzu certainty.** The kudzu pressure jumps from just over 750 to 800, which makes the next
  kudzu roll certain (chance 1/1).
- **The visitor's age** increases weekly and is saved, but nothing reads it.

## How to verify

Observation was not run for this task (the reference game was in use). Checks for O-tasks
with `ref-driver`:

1. New park, place one Bench on open land, no paths. Within about a week (5 s) one visitor
   appears within 3 tiles of it. Place nine more facilities in the same week: still only one
   visitor that week, then one more per further placement week.
2. Watch a visitor off paths: it walks straight for a few tiles, turning left or right now and
   then (about every third tile), at 1 s per tile, and turns at water's edge.
3. Lay a long straight path. A visitor on it walks along it to the end (rarely stepping off),
   and crosses a bridge over water.
4. Put a path tile on a Swingset's entrance tile (0, 1 from its anchor). A visitor reaching
   that tile walks in; the visitor vanishes, the swing animates in the visitor's colours for a
   few seconds, and a visitor in the same colours reappears on the same tile walking away.
   A second visitor at the entrance meanwhile turns away.
5. Use the microphone on visitors: the same visitor always speaks with lines from the same
   voice group.
6. With no trash can, a park with many visitors gains Garbage objects over the months; place
   a Trash Can and no new Garbage appears within 8 tiles of it. Visitors walk over Garbage.
7. Count walking visitors on 31 December and compare with the January Park Revenue (10 per
   visitor; visitors on a facility at that moment are not paid for).
8. Accept the Deer Hunter's club rental: 40 Deer appear around the Gazebo and it animates.

## Confidence and open questions

Overall: **high**. Movement, path following, facility use, arrival, litter and the remark
choice were read in full; the formulas are exact, and so are the tick conditions on pause and
resume. **Medium** for the garbage-as-food link (animal spec) and for the Rizzo hint
threshold (that system was not studied).

Open questions:

- Disasters can be switched off per park; which control or option does that is not known.
- ~~Whether the BEAUREGARD cheat (R2 §9) recolours a walking visitor with colour set 0, which is
  otherwise drawn without substitution.~~ Answered (answered 2026-11-30, R12): no; see
  `park-rendering.md` §9.
- Whether disasters (fire, Garbage Dump, aliens) remove visitors on the tiles they clear.
- The full Rizzo hint conditions involving visitors, paths, trash cans and hydrants (a hint
  or email spec).
  *Answered (2026-11-30, R10):* `rizzo.md` §5.9 and §5.11. The trampling hint is as stated
  here (Dirt Paths only); the trash-can and hydrant hints compare against a facility total
  that is always 0 and are never spoken.
- Observation of the walking speed and visit times (derived, not measured).

## Questions from implementation

None yet.

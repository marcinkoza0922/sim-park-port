# Hazards and specials: behaviour spec

> Provenance: research task R9; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); 2026-11-30.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: pending.

## Summary

SimPark has four disasters: **Fire**, **Kudzu**, **Garbage Dump** and **Alien Invasion**.
Every 5 s of real time, while the clock runs and the park's "No Disasters" option is off and
no disaster is in progress, the game adds to four pressures and rolls for one disaster; the
Disasters menu starts any of them at once. Fire spreads tile to tile on every creature tick,
burns plants, litter and most structures, kills nothing but removes the creatures on the tiles
it takes, and leaves Charred Ground; Fire Hydrants protect the tiles around them and the Water
tool puts a fire out. The Garbage Dump drops a 5 × 5 heap with a swarm of Rats; the aliens
write one of 26 pictures in Alien Tiles across the map. This spec also covers the typed cheat
words other than BEAUREGARD.

Terms used here:

- **rand(*n*)**: the game's single random generator (`clock-and-money.md`), giving an integer
  in 0 … *n* − 1. Every call consumes one draw; the order of draws is given where it matters.
- **tick**: one creature movement step, about 8 per second while the clock runs
  ([`animals.md`](animals.md#1-ticks) §1).
- **fixed object** of a tile: the plant (live or dead) or structure standing on it (R4). A
  structure's footprint (R4) covers *f* × *f* tiles, *f* = its footprint field (0 counts as 1);
  placed with its anchor at (*x*, *y*) it covers columns *x* … *x* + *f* − 1 and rows
  *y* − *f* + 1 … *y*.
- **land**, **occupied land**, **developed land**: tile states of
  [`objects.md`](objects.md#terrain-and-tile-states).
- **creatures** of a tile: the animals and visitors currently counted on it.
- *V*: the number of visitors walking the park ([`visitors.md`](visitors.md#10-what-the-number-of-visitors-affects) §10).

## Data it reads

| Data | Where | Use |
|---|---|---|
| Object types 188 Garbage, 189 Garbage Dump, 190–192 Fire (ground, shrub, tree), 193 Charred Ground, 194–195 Kudzu, 196 Alien Tile, 122 Rat, 147 Pelican, 173 Dirt Path, 174 Packed Earth, 176 Trash Can, 185 Fire Hydrant, 201 Campfire, 203–204 awards, 205 UberGarbage | object table (`SIMPARK.SPD` type 3; `docs/formats/object-table.md`) | type numbers are hard-coded; category, special kind, footprint, terrain mask, vigor and max health come from the records |
| Garbage Dump footprint 5 | Garbage Dump record, footprint field | size of the heap |
| Alien pictures | `COMPUTER.SPD` sprite group 14000, entries 0–25 (resource IDs 14000–14025), 128 × 128 sprites (`docs/formats/sprite.md`) | the shape laid in Alien Tiles |
| Disaster sounds | `SOUNDZ.SPD` sounds 4000 (fire), 4001 (garbage dump), 4002 (aliens), 4003 (kudzu): group 4000, entries 0–3 | played once when a disaster starts |
| Fire ambience loop | `SOUNDZ.SPD` sound 2005 (group 2000, entry 5) | loops while any fire burns |
| Fire animation | animation definitions 39500, 39550, 39600 (`Loop 1..5`, no `Away`; `Speed 6` unused) | a fire loops its five frames, one per tick (5 ticks = 0.625 s per pass), for as long as it exists; see section 2, "Animation" |
| Disaster emails | `COMPUTER.SPD` type 7 group 16000, entries 59, 61, 62, 65–68 | which email follows which disaster (R8 sends them) |
| "No Disasters" option | saved park (a park option flag) | stops the random rolls |

## Behaviour

### 1. The disaster scheduler

**When.** The game keeps a free-running 5,000 ms real-time cycle (the same 5-second tick that
paces the clock in [`clock-and-money.md`](clock-and-money.md)). At each 5-second tick, after
that tick's clock bookkeeping, the disaster roll runs if all of these hold:

1. the simulation clock is running (not paused, a park is open);
2. the park's **No Disasters** option is off (Disasters menu, below);
3. no disaster is **in progress**: there is no Fire (190, 191 or 192), no Kudzu (194 or 195),
   no Garbage Dump (189) and no Alien Tile (196) in the park.

If any condition fails the whole roll is skipped, including the pressure growth: pressures do
not grow while paused, while disasters are off, or while a disaster is in progress. (An Alien
Tile is permanent until removed by the player or fire; a Garbage Dump also blocks random
disasters until removed by the player, fire, aliens, or being eaten down to health 0 by
garbage-eating animals — see section 3; corrected 2026-11-30, cross-check with R14.)
(confidence: high)

**Pressures.** Four non-negative real numbers, *A* (fire), *B* (kudzu), *C* (dump) and *D*
(aliens). Each roll first updates them, in this order:

- *A* ← *A* + 0.1 + 0.2 *V* + 0.3 *N*<sub>201</sub>
- *B* ← *B* + 0.02 + 0.02 *V*
- *C* ← *C* + 0.2 + 0.2 *N*<sub>188</sub>
- *D* ← *D* + 0.7 + 0.7 *N*<sub>147</sub>

then clamps them: *A* ← min(*A*, 950); if *B* > 750 then *B* ← 800; *D* ← min(*D*, 2200);
*C* ← min(*C*, 1000). Here *N*<sub>201</sub> is the number of Campfires, *N*<sub>188</sub> the
number of Garbage (litter) objects and *N*<sub>147</sub> the number of live **Pelicans**
(type 147) in the park. The alien pressure really is driven by pelicans; nothing else about
pelicans is linked to aliens. The pressures are double-precision (64-bit) floating-point
numbers, and each line above is two or three separate additions made in the order written
(the constant first, then each product), rounded after each; the counts are converted
exactly. `plants.md` writes the kudzu step as 0.02 · (1 + *V*); the amount is the same up to
that rounding, and the two-step form above is the one the game computes. (confidence: high)

**The roll.** *k* = rand(4) picks the case, then, writing ⌊·⌋ for the integer part:

| *k* | Test | If it succeeds |
|---|---|---|
| 0 | rand(1001 − ⌊*A*⌋) = 0 | start a fire (section 2); *A* ← 0; end |
| 1 | rand(801 − ⌊*B*⌋) = 0 | start kudzu (section 4); *B* ← 0; end |
| 2 | rand(1201 − ⌊*C*⌋) = 0 | start a garbage dump (section 3); *C* ← 0. In addition, whatever the outcome, the alien test of the next row is then made |
| 3 | rand(2501 − ⌊*D*⌋) = 0 | start an alien invasion (section 5); *D* ← 0 |

So when *k* = 2 the roll makes two tests: the dump test (and any dump start), then the alien
test (R5 noticed this). The alien test is therefore made on half of all rolls, and a dump and
an alien invasion can begin in the same roll. A pressure is reset whenever its test succeeds,
even if the disaster then finds nowhere to happen. Because *B* jumps from just over 750 to
800, the first kudzu case after that is certain. (confidence: high)

Per roll, the chance of each disaster is therefore ¼ / (1001 − ⌊*A*⌋) for fire,
¼ / (801 − ⌊*B*⌋) for kudzu, ¼ / (1201 − ⌊*C*⌋) for the dump and ½ / (2501 − ⌊*D*⌋) for
aliens. Examples: with 100 visitors *A* reaches its cap of 950 in about 47 rolls (4 minutes),
after which a fire comes on average every 204 rolls (17 minutes); with no visitors and no
Campfires *A* needs 9,500 rolls, about 13.2 hours of running time, to get there.

**Pressure lifetime.** All four start at 0 when the program starts and are reset to 0 when a
new park is started. They are not among the values written to the saved park. Whether loading
a park resets them was not established (they appear to carry over from the park played
before). (confidence: high for start and new park; medium for not saved; low for loading)

**No Disasters.** The Disasters menu item "No Disasters" toggles a park option, shown checked
while set. It is stored with the saved park; a new park starts with it off (disasters on). It
only stops the random rolls. (confidence: high)

**The Disasters menu.** The items Fire, Kudzu, Garbage Dump and Alien Invasion start that
disaster at once, exactly as a successful roll would (sections 2–5), without touching the
pressures. They work whatever the No Disasters option, whether paused or not, and even while
the same or another disaster is in progress: a second fire or a second garbage dump can be
added this way. Only the alien invasion refuses to start while any Alien Tile exists. Each item
is checked while its disaster is in progress (Fire: any of 190–192 exists; Kudzu: 194 or 195;
Garbage Dump: 189; Alien Invasion: 196). (confidence: high)

**More than one at a time.** The random scheduler never starts a disaster while another is in
progress, except the dump-then-aliens case above. The menu (and the HIALIENS cheat) can stack
any of them. (confidence: high)

### 2. Fire

#### What burns

Each attempt to set a tile alight ("ignite", below) looks at the tile's fixed object. A tile
can burn only if:

- it is on the map and is **land** (water never burns, so water plants never burn);
- it has a fixed object, live or dead; empty tiles never burn;
- it passes the **hydrant check**: let *P* be the protection of the tile (below) and draw
  *r* = rand(1000); the tile burns only if *r* ≥ *P*. This draw is made whenever the two
  conditions above hold, before the next check;
- the fixed object is not a Fire (190–192), Charred Ground (193), Ranger Award (203), Rizzo
  Award (204), Trash Can (176), Fire Hydrant (185), Dirt Path (173, which includes bridges)
  or Packed Earth (174).

Everything else burns: trees of every stage, shrubs, grasses and flowers (alive or dead),
Kudzu, UberGarbage, Garbage (litter), the Garbage Dump, Alien Tiles on land, Campfires and all
other people stuff. Paths, Packed Earth, water, trash cans and hydrants are therefore
firebreaks. (confidence: high)

**Hydrant protection.** *P* starts at 0. For each Fire Hydrant in the park, in the order they
were placed, while *P* < 1000, with (Δ*x*, Δ*y*) the hydrant's tile offset from the tile being
lit and *d*² = Δ*x*² + Δ*y*²:

- if *d*² < 144 (closer than 12 tiles), *P* ← 1000;
- else if *d*² < 2304 (closer than 48 tiles), *P* ← *P* + ⌊144,000 / *d*²⌋.

*P* is capped at 1000. So a hydrant makes every tile within 12 tiles fireproof (at exactly 12,
⌊144,000 / 144⌋ = 1000 too), protects a tile 20 tiles away 36 % of the time, and does nothing
beyond 48 tiles; several hydrants add up. This is the same rule as the trash-can protection
against litter in [`visitors.md`](visitors.md#8-litter-and-garbage) §8, with 12 in place of 8.
(confidence: high)

**Burning.** When a tile burns:

1. If the fixed object is a structure, the fire takes its whole footprint: the anchor tile and
   footprint of that structure are used from here on (whichever footprint tile was lit). The
   land, hydrant and type checks above are made only for the tile being lit; the other
   footprint tiles are taken without any check.
2. The object is removed (no refund).
3. The fire type follows the burnt object's category: a **shrub** gives Fire (shrub) 191, a
   **tree** gives Fire (tree) 192, anything else (grasses and flowers, Kudzu, structures,
   litter) gives Fire (ground) 190.
4. On every tile of the footprint (one tile for a plant), all creatures on the tile are
   removed (animals and visitors alike; they vanish, no death is recorded), and a new fire of
   that type is placed on it. The tiles are taken column by column, from the anchor's column
   towards larger *x*, and within a column from the smallest *y* to the anchor's row; the new
   fires join the end of their type's list in that order. Creating a fire uses no random
   draw. Each fire is a 1 × 1 structure: its tile becomes occupied and
   developed land, so visitors cannot walk into it, and it starts its looping animation.

(confidence: high)

#### Starting a fire

The fire disaster (random roll or menu item; both behave the same) makes up to **300 tries**.
In each try:

1. **Choose a type.** The candidate types are all object types 1 … *T* (*T* = the number of
   types in the object table), held in a list that starts in type order and is rebuilt
   for every try. They are drawn in random order without repetition: one random
   draw is made and discarded; then the first position is rand(*n*) with *n* = *T*; the type at
   that position is taken out, the last remaining candidate moves into its place, and, if any
   candidates remain, the next position rand(*n* − 1) is drawn at once (before the taken type
   is examined). The first type taken that qualifies is used. A type qualifies if it is a tree,
   shrub, grass/flower or people-stuff type, has at least one live individual, and is not
   Dirt Path, an award, a Fire, Charred Ground, Trash Can or Fire Hydrant. If none qualifies,
   the try fails. Packed Earth (174) is not excluded here, so it can be chosen; since it
   never burns, such a try then fails at step 3 (as does one whose individual stands on
   water).
2. **Choose an individual**: one of that type's live individuals, chosen with rand(count) in
   the order they were added.
3. **Ignite its tile** (for a structure, its anchor tile) as above.

The first try that sets a tile alight ends the disaster start: sound 4000 plays once and the
game notes a fire for the email system (section 7). If all 300 tries fail (an empty park, a
park of water plants, everything within reach of hydrants), nothing happens and no sound
plays. In either case the background ambience is then re-evaluated (below). (confidence: high)

A fire never starts on its own in any other way: Campfires only raise the pressure *A*, and
visitors never light fires. (confidence: high)

#### Spreading and burning out

Every fire individual is updated on every tick, in the same pass in which structures animate
([`animals.md`](animals.md#1-ticks) §1; fires go type by type, 190, 191, 192, each in the order
the fires were created). For each fire:

1. Draw rand(10). If it is not 0, nothing else happens this tick (the fire still advances its
   animation, see "Animation").
2. Otherwise draw rand(18). If it is 0, the fire **burns out**: it is removed and Charred
   Ground (193) is placed on its tile. The tile stops being occupied or developed. Nothing
   else happens for this fire this tick.
3. Otherwise draw *dx* = rand(3) − 1 and then *dy* = rand(3) − 1 and try to ignite the tile
   (*x* + *dx*, *y* + *dy*) with the rules above. The fire's own tile (*dx* = *dy* = 0) never
   burns again, since it holds a fire.

So each tick a fire burns out with chance 1/180 and tries a neighbour with chance 17/180; a
fire lives on average 180 ticks (about 22.5 s of running clock) and makes about 17 spread
attempts, about 15.1 of them (17 × 8/9) at a real neighbour. Fires do not age (the lifespan of 20
in their records is never used), are not touched by the weekly update and do not spread or
burn out while the clock is paused. (confidence: high)

**Visiting order within a tick.** The fires of one type are visited in list order, and the
game takes note of which fire comes next *before* the current fire acts. Hence:

- a fire that burns out is simply taken out of its list; the fires after it keep their order
  and none is skipped (a spreading fire never removes another fire, since fires do not burn);
- new fires join the end of their type's list. A new fire of the type being visited is
  visited later in the same pass, unless the fire that created it was the last of its list at
  that moment (then the pass has already ended for that type). New fires of a later type
  (191 or 192 while 190 is being visited) are visited in this tick when that type's turn
  comes; new fires of an earlier type wait for the next tick. Whether a type has individuals
  is judged when its turn comes, not at the start of the tick (as for every species in
  [`animals.md`](animals.md#1-ticks) §1), so a fire type that had no fires at the start of the
  tick but gains one before its turn is visited this tick.

(confidence: high)

**Animation.** A fire starts in its looping animation at the first `Loop` entry. Each tick in
which it does not burn out, after its spread step, it advances one entry (the definitions'
`Speed 6` is not used by structures), so the five frames repeat every 5 ticks (0.625 s), as
for any structure ([`visitors.md`](visitors.md#5-using-a-facility) §5,
[`animals.md`](animals.md#7-animation-definition-keywords) §7). At the end of each pass
through the five entries the game makes one rand(3) draw (the default `LLinger` of 3, R7),
which has no effect because fires have no `Away` list. Open: before a fire type's definition
has been read (`animals.md` §7, "When it is read"), the pass length may be unknown and the
draw may then happen every tick. (confidence: high for the timing and the draw; low for the
case before the definition is read)

**Charred Ground** is an ordinary grasses-category plant (R5): it is drawn even when flowers
and grasses are hidden (R2), any plant seed may replace it (R5 §4), visitors' litter may
replace it (R7), it can be bulldozed, and it cannot burn.

#### How it ends, and what the player can do

A fire ends only by burning out, by a terrain change, or by being covered by an Alien Tile.

- **The bulldozer cannot remove a fire** (R4): clicking one does nothing.
- **The Water tool puts a fire out.** Making a fire's tile shallow water removes the fire,
  because fire types are land-only (R4, "Terrain changes"); no Charred Ground is left. The
  tile can then be bulldozed back to land. This costs the Water tool's price for each tile.
- **Fire Hydrants** stop fires from reaching the tiles they protect.
- **Firebreaks**: paths, Packed Earth, water, Trash Cans and empty tiles do not burn.

No other counter exists: no email, Rizzo line or button puts fires out. Ranger John's "Fire
help" email (section 7) offers help, but it cannot be accepted and has no effect
([`events.md`](events.md) §4.4, R8). (confidence: high)

**Fire as a counter.** Kudzu, litter, Alien Tiles on land and the Garbage Dump all burn, so a
fire (for example one started from the Disasters menu) clears them too. Otherwise: Kudzu and
litter go only tile by tile (bulldozer; Water tool); the Garbage Dump goes with the Water tool
on any one of its tiles; Alien Tiles go tile by tile with the bulldozer, all at once with the
SDI cheat, and not with the Water tool. Besides fire, the PAVEME cheat clears Kudzu in bulk
(it turns it into Packed Earth), and the other disasters remove Kudzu and litter by replacing
them: an alien invasion on every tile of its picture, a Garbage Dump on its 25 tiles. No
player tool clears litter in bulk.
(confidence: high)

#### Fire ambience and Rizzo

Whenever any fire exists, the background ambience is in its **fire** mode; otherwise it is in
the winter mode (vegetation in its winter state, `clock-and-money.md`) or the normal mode. In
fire mode, and only if background sounds are on (Options menu), sound 2005 loops on top of the
background music; leaving fire mode stops it. The mode is re-evaluated when a fire start
finishes, whenever a fire is removed (burnt out, watered, covered), and when the vegetation
state changes. Kudzu, the dump and the aliens do not change the ambience. (confidence: high
for when; medium for "on top of the music")

While any fire exists, Rizzo does not appear: his appearance cycle is held in its idle state
for as long as a fire burns (R10 owns Rizzo). (confidence: medium; confirmed 2026-11-30 by
R10, high: `rizzo.md` §1)

Animals forage away from fires ([`animals.md`](animals.md) "Local foraging"). (R6)

### 3. Garbage Dump

The dump disaster (random roll or menu item):

1. **Find a place.** Up to 100 attempts. Each draws *x*₀ = rand(*W* − 4) and then
   *y*₀ = rand(*H* − 4), *W* × *H* the map size (128 × 128, so 0 … 123). The attempt succeeds
   if all 25 tiles *x*₀ … *x*₀ + 4 × *y*₀ … *y*₀ + 4 are land and none is occupied land (so no
   structure footprint, fire or land Alien Tile; paths, Packed Earth, litter, plants and
   creatures do not prevent it). If all 100 attempts fail, nothing happens: no dump, no rats,
   no sound, no email note.
2. **Clear it.** The fixed object of each of the 25 tiles is removed (plants, paths, Packed
   Earth, litter; no refund).
3. **Place the dump**, one Garbage Dump (189) with its anchor at (*x*₀, *y*₀ + 4), so its
   5 × 5 footprint is exactly those tiles. Placing it removes all creatures (animals and
   visitors) on the 25 tiles and makes them occupied, developed land.
4. **Release rats.** *n* = 20 + rand(20) Rats (122), so 20 to 39. For each rat, draw
   *x* = *x*₀ + 6 − rand(12) and then *y* = *y*₀ + 10 − rand(12), each clamped to 0 … 127;
   repeat the two draws until the tile is land and not occupied (so never on the dump
   itself). The rat is placed there as an ordinary new Rat (free; R6 governs its life). The
   rats thus land in the 12 × 12 square of columns *x*₀ − 5 … *x*₀ + 6 and rows
   *y*₀ − 1 … *y*₀ + 10. Compared with the heap (columns *x*₀ … *x*₀ + 4, rows
   *y*₀ … *y*₀ + 4), the square's centre is shifted 1.5 columns towards smaller *x* and
   2.5 rows towards larger *y*, so most rats end up on the heap's high-*y* side.
   Each rat is created as a new individual ([`animals.md`](animals.md#8-new-individuals) §8),
   which makes its own random direction draw. The order of draws is therefore: this rat's
   position draws (repeated until accepted), then its direction draw, then the next rat's
   position draws. If, for one rat, the first position and the next 500 redraws are all
   refused, the game draws one more position (not checked) and raises an internal error that
   the dump itself catches: no more rats are placed (those already placed stay) and the
   disaster goes on to step 5 as usual. Nothing is shown. (corrected 2026-11-30, cross-check
   with R13; see Edge cases)
5. Sound 4001 plays once and the game notes a dump for the email system (section 7).

(confidence: high)

**The dump afterwards.** The Garbage Dump has vigor 200 and max health 200 (data). Each week,
in pass A (in random species order alongside animal species,
[`clock-and-money.md`](clock-and-money.md)), every surviving Garbage Dump regains its vigor
(+200, up to 200) in health. Garbage-eating animals that forage locally (Black Bear, Grizzly
Bear, Raccoon, Rat; [`animals.md`](animals.md) §9) eat its health. **Reaching health 0 removes
the dump immediately**, clearing all 25 tiles of its 5 × 5 footprint (they cease to be occupied
or developed land). Because pass A visits species in random order, a dump eaten below 200 in an
earlier week faces foraging first whenever a garbage-eating species runs before Garbage Dump in
pass A; if that foraging pushes its health to 0, the dump vanishes before its own recovery turn
can run, while any surviving dumps are then restored to 200 when Garbage Dump's turn runs. When
Garbage Dump runs before the foragers, all dumps first heal to 200 and are then eaten down
below 200 for the rest of that week. Placing a Garbage Dump sets food-mark bit 14 (garbage)
**only on its single anchor tile (*x*₀, *y*₀ + 4)**, not on the other 24 footprint tiles
(another footprint tile gains bit 14 only if its food mark is later recomputed while the dump
stands, e.g. when a flying animal leaves that tile). It never ages. **It cannot be bulldozed**
(R4). It ends only by:

- being **eaten to health 0** by locally foraging garbage-eating animals (the whole 5 × 5 heap
  is removed and all 25 tiles become free land again);
- the **Water tool** on any of its 25 tiles: the dump is land-only, so the whole heap is
  removed (R4, "Terrain changes"); its tiles become free land again except the watered one;
- **fire**: it burns like any structure, turning into 25 Fire (ground) tiles that later
  become Charred Ground (only a menu-started fire, or one already burning, can reach it,
  since no random disaster happens while it exists);
- an **Alien Tile** laid on any of its tiles (section 5).

While it exists no random disaster can happen. (corrected 2026-11-30, cross-check with R14;
confidence: high)

**Garbage (litter, 188)** is dropped by visitors and regains its vigor (+2, up to 15) weekly in
pass A (in random species order alongside animals; R7 §8); like the Garbage Dump, it does not
age, **is removed immediately** (clearing its tile) if local foraging reduces its health to 0,
adds to the dump pressure *C*, can be bulldozed, burns, and is covered or removed like any
other fixed object. (corrected 2026-11-30, cross-check with R14; confidence: high)

**UberGarbage (hidden, 205)** is never created by the game: no disaster, cheat, card,
arrival or email places it. It exists only if a park file already contains one. When present
it is an ordinary grasses-category plant (R5) whose food group is garbage (R4, R6); it burns
(as Fire (ground)) and kudzu may overgrow it. (confidence: medium; the conclusion rests on
finding no place that creates it)

### 4. Kudzu

Kudzu's spread and its start are specified in [`plants.md`](plants.md#8-kudzu) §8 and agree
with what this task found: the start picks a species in random order, in the same way as the
fire start (one discarded draw, then positions drawn without repetition), among shrub and
grass/flower types with at least one live individual that are not Dirt Path, Kudzu or Charred
Ground; it converts one random live individual of that type if its tile is land; sound 4003
plays and the kudzu email note is made even if nothing was converted. If no species
qualifies, nothing happens: no sound and no note (corrected 2026-11-30, cross-check with
R13). The pressure rule is section 1 above (it agrees with R5 and R7). The extra test R5
noticed belongs to the Garbage Dump case, which is followed by the alien test (section 1); no
kudzu case is affected. Kudzu burns (as Fire (ground)), so a fire clears it in bulk; so do the
PAVEME cheat (section 6) and, by covering it, an alien invasion or a Garbage Dump (sections 3
and 5).
(confidence: high)

### 5. Alien invasion

The alien disaster (random roll, menu item, or the HIALIENS cheat):

1. **Choose a picture**: from the Disasters menu or a random roll, picture *p* = rand(10)
   (entries 0–9 of `COMPUTER.SPD` sprite group 14000); from the HIALIENS cheat,
   *p* = 10 + rand(16) (entries 10–25).
2. If any Alien Tile (196) is in the park, nothing more happens (the draw of step 1 has
   still been made).
3. **Lay it out.** The picture is a 128 × 128 sprite. Its pixel at column *c*, row *r* maps to
   map tile (*x* = *c*, *y* = *r*): the picture always covers the whole map from tile (0, 0).
   Every **opaque** pixel (any colour, per the sprite format's transparency rules) becomes an
   Alien Tile; transparent pixels leave their tile alone. For each such tile, in row order and
   left to right: the tile's fixed object is removed (a whole structure if it was one, including
   a Fire or the Garbage Dump; no refund), and an Alien Tile is placed. Alien Tiles accept every
   terrain level, so they are laid on water too. On a land tile, placing it removes all
   creatures on the tile and makes it occupied, developed land; on water it removes nothing
   but the fixed object.
4. Sound 4002 plays once and the game notes an alien event for the email system (section 7).

The pictures are hand-written messages: entries 0–9 read "We walk among YOU", "MAXIS ROCKS",
"SURRENDER DOROTHY", "RESISTANCE IS USELESS", "Eat your vegetables", "SimTunes is COOL",
"TAKE ME TO YOUR LEADER", "WE are from FRANCE", "Who's Rizzo?", "KILROY WAS HERE"; the
HIALIENS set 10–25 reads "Phone HOME!", "www.maxis.com", "Rizzo 4 PREZ", "Humans taste like
CHICKEN", "You're my hero", "Be kind to your Mom week", "When is your birthday?", "NO
CHEATING", "GOODBYE EARTHLINGS", "VACATION 4-EVER", "WE COME IN PEACE", "BRUSH YOUR TEETH",
"Anyone home?", "ROUND UP THE USUAL SUSPECTS", a doodle, and "EXTERMINATE!". Each covers
roughly 440 to 1,200 tiles. (The texts are read off the data, for testing; the game uses only
the pixels.) (confidence: high)

**Alien Tiles afterwards** have no behaviour of their own: they do not age, spread or change.
They end only when removed: each can be **bulldozed** (free, R4), the **SDI** cheat removes
them all, and those on land burn. The Water tool does not remove them. While any remains, no
random disaster happens. (confidence: high)

### 6. Cheat words

How typed words are recognised (the last ten typed characters, upper-cased, matched against
the list; first match wins) is in [`interface.md`](interface.md#keyboard). The words are
stored reversed among the executable's strings and are checked in this order: WARBUCKS,
RIZME, EMAIL, HIALIENS, CATSNDOGS, BEAUREGARD, MERRYMERRY, SDI, PAVEME, NOLAN. None costs money,
none is recorded, and none shows a message unless stated.

| Word | Effect | Confidence |
|---|---|---|
| WARBUCKS | Money set to exactly $100,000 (`clock-and-money.md`). The text "Wow! So much money!" exists but goes only to a disabled debug channel: nothing is shown, no sound. | high |
| RIZME | Rizzo appears at once, with lines chosen by his normal selection after an immediate re-rating of the sources; no peek, always from the bottom; works even during a fire or with Rizzo Off; nothing if no line is eligible (`rizzo.md` §11). (corrected 2026-11-30, cross-check with R10) | high |
| EMAIL | Accepts the mailbox's Yes/No messages at once, without marking them; repeatable. R8 owns the details: see [`events.md`](events.md#edge-cases-and-quirks). | see `events.md` |
| HIALIENS | Starts the alien invasion with a picture from entries 10–25 (section 5); nothing if an Alien Tile exists. | high |
| CATSNDOGS | Sound 4003, then 2,500 tries: each draws a type rand(171) + 1 (types 1–171: trees through reptiles; type 172, the Snapping Turtle, is never dropped, a quirk), then a column rand(128) and a row rand(128) (128 being the map size); the type is placed there if its terrain mask includes the tile's level, the tile is not occupied land, and, for a plant, the tile has no fixed object (animals ignore the fixed object). A placed animal is a new individual ([`animals.md`](animals.md#8-new-individuals) §8) and makes its direction draw right after this try's three draws, before the next try's; a placed plant makes no draw. Free. | high |
| BEAUREGARD | Toggles the visitor-colour mode of [`park-rendering.md`](park-rendering.md) §9 (R2). | high (R2) |
| MERRYMERRY | Sound 20061 (an empty sound) and the Merry-Go-Round (181) is made available on its card strip with price $200 (R4). | high |
| SDI | Removes every Alien Tile (196) in the park. No sound. | high |
| PAVEME | Every tile whose fixed object is a plant (tree, shrub, grass or flower, live or dead, including Kudzu, Charred Ground and UberGarbage) has it removed and Packed Earth (174) placed instead, even on water (water plants become Packed Earth on water). Structures, animals and visitors are untouched. Free. | high |
| NOLAN | A message box titled "NoLaN WaS HeRe" with a question icon and an OK button, text "No burger, but Scott and Serdar still get" + line break + fourteen spaces + "in the game." Nothing else. | high |

PAVEME's Packed Earth is a firebreak (section 2) and does not stop the dump being placed.

### 7. Links to emails and Rizzo

R8 owns when emails are sent and what accepting them does; R10 owns Rizzo. What the disasters
contribute:

- Each disaster start that actually happens notes "the last disaster" (a later one replaces an
  earlier note). The next email the game chooses is then decided by that note, and the note is
  cleared:
  - fire: one of entry 59 (Ranger John, "Fire help"), 61 (Ranger Pat, "Recent
    fire") or 62 (Professor Webster, "Post-fire study"), one third each;
  - kudzu: 65 (Ranger Pat, "Kudzu gone crazy!") or 66 (Ranger John, "Kudzu all
    over"), even odds (as in R5);
  - garbage dump: 67 (Ranger Sue, "Garbage dump") or 68 (Ranger Pat, "Trash
    heap"), even odds;
  - aliens: no email; that email turn yields nothing.
  Entry 60 (Ranger Sue, "Firestorm") is never chosen by a fire. Entries 59, 65 and 67 read
  like offers but cannot be accepted (R8, `events.md` §4.4).
- While any disaster is in progress, the email system changes its own scheduling
  (`events.md` §3.3).
- Rizzo stays away while a fire burns (section 2). No Rizzo line tied to a particular disaster
  was found.

(confidence: high for the email choices; medium for the Rizzo and scheduling links)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Disaster roll period | 5,000 ms real time, while the clock runs | hard-coded | high |
| Fire pressure | +0.1 + 0.2 *V* + 0.3 Campfires per roll, cap 950 | hard-coded | high |
| Kudzu pressure | +0.02 + 0.02 *V* per roll, above 750 jumps to 800 | hard-coded | high |
| Dump pressure | +0.2 + 0.2 Garbage per roll, cap 1000 | hard-coded | high |
| Alien pressure | +0.7 + 0.7 Pelicans (147) per roll, cap 2200 | hard-coded | high |
| Case choice | rand(4): 0 fire, 1 kudzu, 2 dump then aliens, 3 aliens | hard-coded | high |
| Start tests | rand(1001 − ⌊*A*⌋), rand(801 − ⌊*B*⌋), rand(1201 − ⌊*C*⌋), rand(2501 − ⌊*D*⌋) equal to 0 | hard-coded | high |
| Fire start tries | 300 | hard-coded | high |
| Fire update | every tick: 1/10 acts; then 1/18 burns out, else spreads to (rand(3) − 1, rand(3) − 1) | hard-coded | high |
| Hydrant protection | full within *d*² < 144; else +⌊144,000 / *d*²⌋ for *d*² < 2304; cap 1000; burns if rand(1000) ≥ *P* | hard-coded | high |
| Never burn | Fires, Charred Ground, awards, Trash Can, Fire Hydrant, Dirt Path, Packed Earth, water tiles, empty tiles | hard-coded | high |
| Fire types | shrub → 191, tree → 192, else 190 | hard-coded | high |
| Burn-out result | Charred Ground 193 | hard-coded | high |
| Dump placement | 100 attempts, corner rand(*W* − 4), rand(*H* − 4) | hard-coded; size from data (footprint 5) | high |
| Rats | 20 + rand(20) Rats (122) at (*x*₀ + 6 − rand(12), *y*₀ + 10 − rand(12)) | hard-coded | high |
| Rat placement redraw limit | 500 redraws per rat, then an internal error | hard-coded | high |
| Pressure arithmetic | double precision, one addition per term, in order | hard-coded | high |
| Dump health | vigor 200, max 200 | data (Garbage Dump record) | high |
| Alien pictures | menu/roll: entries 0–9; HIALIENS: entries 10–25 | hard-coded; pictures are data (`COMPUTER.SPD` sprite group 14000) | high |
| Start sounds | fire 4000, dump 4001, aliens 4002, kudzu 4003 | hard-coded IDs; sounds are data | high |
| Fire ambience loop | sound 2005 | hard-coded ID | high |
| Disaster emails | fire 59/61/62; kudzu 65/66; dump 67/68; aliens none | hard-coded IDs; texts are data | high |
| CATSNDOGS | 2,500 tries, types 1–171 | hard-coded | high |

## Edge cases and quirks

- **Pelicans attract aliens.** The alien pressure grows with the number of Pelicans.
- **A dump roll also tests aliens.** A dump roll also makes the alien test; both can start in
  the same roll, and the alien test runs on half of all rolls.
- **Pressures reset on a successful test even when nothing happens** (a fire with nothing to
  burn, a dump with no room).
- **Dump and aliens block the scheduler** while any remain: Alien Tiles never go away by
  themselves (only the player or fire removes them), whereas a Garbage Dump can also disappear
  on its own if garbage-eating animals eat its health to 0 (section 3), after which random
  disasters resume. (corrected 2026-11-30, cross-check with R14)
- **Garbage Dump anchor-only food mark.** Placing a 5 × 5 Garbage Dump sets bit 14 of the food
  mark only on its single anchor tile (*x*₀, *y*₀ + 4), not on the other 24 footprint tiles
  (another footprint tile gets bit 14 only if its food mark is later recomputed while the dump
  stands, e.g. when a flyer leaves it). Local foragers such as Rats can therefore only find a
  newly placed dump via that single corner tile; rats wandering on the north or east side of a
  heap can miss it repeatedly and starve. (added 2026-11-30, R14)
- **Menu disasters stack**: the menu adds fires to a burning park, a second dump next to the
  first, kudzu during a fire, all regardless of No Disasters or pause.
- **Rat placement can fail.** If, for one rat, 500 redraws in a row find no free land
  tile (a dump on a small island surrounded by water and buildings), the game raises an
  internal error. The dump catches it: the remaining rats are simply not placed, and the
  sound and email note follow as usual. The player sees nothing unusual, only fewer rats.
  (corrected 2026-11-30, cross-check with R13: "what the player sees" was open)
- **Fire takes whole structures** from any one of their tiles, and a burning 5 × 5 dump
  becomes 25 fires.
- **Fire removes creatures** on every tile it takes (animals and visitors vanish, no death
  recorded); so do the dump (all 25 tiles) and land Alien Tiles.
- **Fire on dead plants**: dead plants burn; only live individuals can be chosen as the
  starting point.
- **Fire (shrub) is drawn with the ground-fire frames** (its animation definition reuses base
  39500).
- **HIALIENS when Alien Tiles exist** does nothing at all (no sound), but still consumes one
  random draw.
- **PAVEME on water plants** leaves Packed Earth standing on water.
- **CATSNDOGS never drops a Snapping Turtle** (type 172): its type draw covers 1–171 only.
- **EMAIL can be repeated** (`events.md`).
- **WARBUCKS shows nothing**: the "Wow! So much money!" text is never displayed.

## How to verify

1. Turn on Disasters > No Disasters, save, load: the item is still checked. Start a new park:
   unchecked.
2. Disasters > Fire in a park of trees and flowers: sound 4000; a Fire (tree) or Fire (ground)
   appears and creeps to neighbours over the next seconds, each fire turning into Charred
   Ground after about 20 s on average. The fire ambience loop plays while fires exist. Pause:
   the fire stops spreading. Paths and water stop it.
3. Place a Fire Hydrant in a forest and start fires repeatedly: no tile within 12 tiles of it
   ever burns.
4. Bulldoze a fire: nothing. Use the Water tool on it: it is gone, no Charred Ground.
5. A building next to a fire: when it catches, its whole footprint becomes fire. Visitors and
   animals standing on burnt tiles vanish.
6. Disasters > Garbage Dump: sound 4001, a 5 × 5 heap and 20–39 Rats, mostly on the heap's
   high-*y* side. The heap cannot be bulldozed; the Water tool on one of its tiles removes it.
7. Disasters > Alien Invasion: sound 4002 and one of ten messages written in Alien Tiles
   across the whole map (from the top-left corner), on water too. The item stays checked until
   the last tile is bulldozed; typing SDI removes them all at once. Typing HIALIENS (after SDI)
   gives one of the other sixteen messages.
8. Leave a busy park running with no disasters in progress and No Disasters off: fires come
   most often; with many Pelicans, aliens come much sooner.
9. Type NOLAN in the park view: the message box above. Type WARBUCKS: money becomes 100,000,
   no message.
10. After a fire, the next email is "Fire help", "Recent fire" or "Post-fire study"; after
    aliens, no disaster email.

None of these has been run on the reference game yet (the shared instance was in use).

## Confidence and open questions

Overall **high**: the scheduler, pressures, fire rules, hydrant protection, the dump, the alien
pictures and the cheats were read directly and agree with the reviewed specs R1–R4 and the
pending R5–R7, including the within-tick fire order. **Medium**: the Rizzo link, the
fire loop being layered on the music, UberGarbage never being created. **Low**: whether loading
a park resets the pressures; RIZME's exact behaviour; fire animation draws before the
definition is read. The EMAIL cheat is R8's (`events.md`).

Open:

- Whether loading a saved park resets the four pressures.
- What the player sees when the rat placement fails 500 times (section 3). (answered
  2026-11-30, R13: nothing; the remaining rats are not placed and the dump finishes as usual.)
- Whether a fire's animation makes its rand(3) draw every tick until its definition has been
  read (section 2, "Animation").
- Whether accepting "Fire help" (59), "Kudzu gone crazy!" (65) or "Garbage dump" (67) does
  anything (R8). (answered 2026-11-30, R8: they can't be accepted; the game shows no Yes/No for
  them, whatever the text's `?` marker says, and they have no effect. `events.md` §4.4.)
- How the email system's scheduling changes while a disaster is in progress (R8), and what
  "no email" means for the alien turn. (answered 2026-11-30, R8: while a disaster is in
  progress the general-mail source is always active at the two-minute evaluation instead of
  half the time, so the note normally arrives at the next evaluation; the alien note makes that
  one pick send nothing and is cleared. `events.md` §3.3.)
- The exact Rizzo behaviour while a fire burns, and what RIZME shows (R10).
  *Answered (2026-11-30, R10):* `rizzo.md` §1 and §11. While any fire exists his try state is
  forced to idle on every pass (no peeks; an appearance falling due is lost); evaluations and
  mail go on. RIZME ignores fires.
- Not yet observed in the running game.

## Questions from implementation

1. **(3E) When does a kudzu start leave its note?** §4 says sound 4003 and the email note
   come "even if nothing was converted", `plants.md` §8 says the same for an individual on
   water and adds "If no such species exists, nothing happens", and `events.md` §3.3 says
   kudzu leaves a note "always (even when nothing was converted)". The port reads them
   together: once the scan finds a qualifying species the disaster counts as started (sound,
   note, `DisasterStarted`) whether or not its individual stood on land; when no shrub or
   grass/flower type qualifies (a park of trees, kudzu and Charred Ground) nothing happens:
   no sound, no note. Is "always" in `events.md` meant to include that last case?

   **Answer (R13, 2026-11-30):** No; the port's reading is right. The start scans the species
   in random order for a shrub or grass/flower type with a live individual that isn't Dirt
   Path, Kudzu or Charred Ground. If one is found, one random individual of it is converted
   (only if its tile is land), and then sound 4003 plays and the kudzu note is made, whether or
   not the conversion happened. If the scan finds none, nothing at all happens: no sound, no
   note. `events.md` §3.3 ("always") is corrected, and §4 here now says so. Confidence: high.
   Port: matches, no change.
2. **(3E) Rat placement after 500 refusals.** §3 leaves what follows the internal error open.
   The port (as decided for wave 3: "stop quietly") places no further rats from that dump;
   the dump itself, its sound and its note stand, and the one extra unchecked draw is not
   made. Is any of the dump undone in the original after the error (for example, is the
   note still made, or do the remaining rats still come)?

   **Answer (R13, 2026-11-30):** Nothing is undone, and the port's "stop quietly" is what the
   original does. The dump disaster catches its own error. The failing rat and all remaining
   rats are not placed; the rats already placed stay, and so do the heap and the cleared
   tiles. Then the disaster finishes as usual: sound 4001 plays once and the garbage-dump
   note is made. Nothing is shown to the player. The only difference is in the draws: the
   original makes the one extra, unchecked position draw (two numbers) before giving up. That
   doesn't matter, since sequences aren't reproduced. §3 and the edge case are corrected.
   Confidence: high. Port: no change.
3. **(O3c, 2026-11-30) Garbage Dump vanishing at health 0 and health recovery timing.** In two
   independent reference runs from `GD_10.prk` (10 dumps, 302 rats, No Disasters ON;
   `docs/research/observations/hazards-mail-comparison.md` step 5), **4 of 10 Garbage Dumps
   vanished between steps 19 and 21** (clearing all 25 occupied/developed tiles), specifically
   the 4 dumps whose health dropped lowest in week 1 (76, 84, 96, 96), including an isolated
   dump at (72, 76) with only 34 rats nearby (max 34 × 4 = 136 < 200 per week). Moreover,
   surviving dumps read `< 200` at `week_phase = 7` on steps 19, 21, 22, 24, 29, 30, 54, yet
   all 6 jumped to 200 on steps 27 and 42, and rat counts dropped far faster than the port
   (302 → 19 over 36 weeks vs port median 191 at 30 weeks). This contradicts §3 ("reaching
   health 0 does not remove it"). Does reaching health 0 from rat foraging actually remove a
   Garbage Dump, and what is the exact dump health-recovery timing/order relative to rat
   foraging?

   **Answer (R14, 2026-11-30):**
   - **Removal at health 0:** Yes. When local foraging reduces either a Garbage Dump (189) or
     regular Garbage (188) to health 0, it is **removed from the park immediately**. Because
     neither is a plant (both are People Stuff), it leaves no dead form and its full footprint
     is cleared at once: all 25 tiles for a Garbage Dump (1 tile for Garbage) lose their fixed
     object and have both their occupied and developed land flags cleared, and the anchor
     tile's food mark is recomputed. Neither ages in pass D; they vanish only via being eaten
     to health 0, fire, Alien Tiles, the Water tool, or (for Garbage only) bulldozing.
   - **Recovery timing and pass A order:** Both Garbage Dump (+200, cap 200) and Garbage (+2,
     cap 15) regain their vigor in **pass A** — the same weekly pass as animal foraging — and
     pass A visits every present species in **random order** each week. On weeks when Garbage
     Dump runs before Rat (probability 1/2), every dump heals to 200 first and Rats then forage
     against it, leaving dumps below 200 at the end of the week. On weeks when Rat runs before
     Garbage Dump (probability 1/2), Rats forage first against each dump's **remaining health
     from the previous week**: any dump pushed to 0 is removed immediately (clearing all 25
     tiles) before Garbage Dump's turn runs, and Garbage Dump's turn then adds +200 to every
     surviving dump, clamping all survivors to 200 at the end of the week. That explains O3c
     step 5 completely: the 34-rat dump at (72, 76) dropped from 200 to 96 in week 1 (Dump
     before Rat) and was then eaten from 96 to 0 and removed on the next week when Rat ran
     before Dump; the other 3 lowest-health dumps (76, 84, 96) met the same fate while dumps at
     ≥ 120 survived; and all 6 surviving dumps read `< 200` on Dump-before-Rat weeks (steps 19,
     21, 22, 24, 29, 30, 54) and all jumped to 200 together on Rat-before-Dump weeks (steps 27
     and 42).
   - **Why rat attrition was much faster (302 → 19 over 36 weeks):** There is no missed rat
     foraging or death rule in pass A or pass D (Rat 122 has lifespan 156, vigor 3, appetite 4,
     max health 10, weak threshold ⌊10/4⌋ = 2, cold threshold −30 °F, overpopulation cap 600,
     diet fruit/nuts/seeds/garbage). Two missing rules explain the steeper drop:
     1. **4 of 10 dumps vanished**, removing the only food source for their local rats (and
        denying food to rats foraging after a dump reached 0).
     2. **Anchor-only food mark on placement:** placing a 5 × 5 Garbage Dump sets food-mark
        bit 14 (garbage) **only on its single anchor tile (*x*₀, *y*₀ + 4)**, not on the other
        24 footprint tiles. Another footprint tile only acquires bit 14 if its food mark is
        later recomputed while the dump stands (e.g. when a flying animal leaves that tile,
        since walkers cannot enter occupied tiles). In `GD_10.prk` (no flyers), rats can only
        detect and eat from a dump through that single corner tile. Rats spawned or wandering
        on the north/east side of a 5 × 5 heap lie outside the 8 × 8 near-search window of
        (*x*₀, *y*₀ + 4) and miss the 16 × 16 wide search half the time (columns with remainder
        0 or 3 mod 4 are skipped), explaining why only 26 of 34 rats ate at (72, 76) in week 1
        and why rats around even surviving dumps repeatedly miss food for three weeks
        (10 → 7 → 4 → 1 < 2, entering the unrecoverable weakness spiral).

   §1, §3, Edge cases, `animals.md` §9 and `visitors.md` §8 are corrected. Confidence: high.
   **Port changes needed:**
   1. Remove Garbage (188) and Garbage Dump (189) immediately when health reaches 0, clearing
      the whole footprint (fixed object and occupied/developed flags on all 25 tiles for a dump,
      1 tile for Garbage) and recomputing the anchor tile's food mark.
   2. Run Garbage and Garbage Dump weekly health recovery in pass A in the same random species
      order as animals (not before or after all animals).
   3. When placing a Garbage Dump, set food-mark bit 14 only on its anchor tile (*x*₀, *y*₀ + 4),
      not on the other 24 footprint tiles (a footprint tile's mark gets bit 14 only if later
      recomputed while the dump stands).

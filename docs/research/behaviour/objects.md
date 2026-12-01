# Objects and placement: behaviour spec

> Provenance: research task R4; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); data
> `SIMPARK.SPD`, `SOUNDZ.SPD`, `COMPUTER.SPD` from the player's copy; 2026-11-29.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: spec review (wave 1), 2026-11-29.

## Summary

Every placeable or simulated thing in a park (trees, shrubs, flowers and grasses, mammals,
birds, reptiles and amphibians, "people stuff", paths, and special things such as fire,
garbage and kudzu) is an **object type** defined by one record of the object table
(`SIMPARK.SPD`, type 3). The record gives the type's category, the terrain it may stand on,
its price, its life-history numbers for the ecosystem simulation, and, for structures, its
footprint and entrance tile. Everything else about a type (its images, animation, sound and
field-guide page) is found by fixed numbering from the type's number *N*. This spec gives
the on-disk record, what every field means, how a type's art is resolved, and the rules for
buying, placing and removing objects. It also sketches how the weekly simulation uses each
field, enough for the field meanings to be unambiguous; the full ecology is not specified
here.

Terms used below:

- **type number *N***: the object type's number, 1–207 (the record's resource ID).
- **individual**: one instance of a type in the park (one tree, one deer, one bench).
- **health**: an individual's current vitality, from 0 up to its type's max health
  *h*<sub>max</sub>. At 0 it dies. (corrected 2026-11-29, cross-check with R4)
- **age**: an individual's age in weeks (one week = one simulation step, see
  [`clock-and-money.md`](clock-and-money.md)).
- *t*: step within the year, 0–47 (four per month), as defined in `clock-and-money.md`.
- **tile**: one cell of the park grid, 128 × 128 tiles.
- `rand(n)`: a uniform random integer 0…*n*−1 from the game's random generator.

## Data it reads

### Where the table is

`SIMPARK.SPD`, resource type 3, one group with ID 1 and 207 entries. Entry *i* (0-based) is
the record of type number *N* = *i* + 1; in general a type-3 resource ID is "group ID +
entry index", the same rule as for sprites. At start-up the game loads types 1, 2, 3, … and
stops at the first number that has no record, so the table size comes from the data, not a
constant. (confidence: high)

### Record layout

All multi-byte integers are little-endian. *n* is the name length. Offsets are from the
start of the record.

**Header (all records):**

| Offset | Size | Field | Meaning |
|---|---|---|---|
| 0 | u16 | type number | Always equals the resource ID *N* (observed). The game uses the resource ID and ignores this copy. |
| 2 | u16 | special kind | 0 for ordinary types; otherwise a behaviour selector, see [Special kinds](#special-kinds). |
| 4 | u8 | *n* | Name length. |
| 5 | *n* bytes | name | Windows-1252, no terminator. Shown on cards ("%s ($%u)"), in the field guide and the census. |

**Common block** (offset *o* = 5 + *n*):

| Offset | Size | Field | Meaning, units, range (observed) |
|---|---|---|---|
| *o*+0 | u8 | category | Bit set, see [Categories](#categories). Selects which record extension follows. |
| *o*+1 | u8 | terrain mask | Terrain levels the type may stand on: bit 0 land, bit 1 shallow water, bit 2 deep water. Values seen: 1, 2, 3, 4, 6, 7. |
| *o*+2 | u16 | price | Purchase price in dollars. 0 for types that cannot be bought (growth stages, disasters). Seen: 0, 15, 25, 40, 50, 100, 200. |
| *o*+4 | u16 | lifespan | Maximum age in weeks before old-age death becomes possible. Not used for structures. Seen 2–31,200 (oak: 31,200 weeks = 650 game years; mouse: 104). |
| *o*+6 | u8 | vigor | Size of most health changes per weekly update (gain when well, loss when stressed); also the food a plant or prey individual is worth in the food census. Seen 0–255. |
| *o*+7 | u8 | (unused) | Always 0; skipped by the game. |
| *o*+8 | u8 | appetite | Food an animal needs per week (see [Feeding](#feeding-animals)). Plants: no known effect. |
| *o*+9 | u8 | max health | *h*<sub>max</sub>, the health cap and starting health. Seen 1–255. |

**Natural-species extension** (category has any of bits 0–2 or 4–6, i.e. not a structure):

| Offset | Size | Field | Meaning |
|---|---|---|---|
| *o*+10 | u16 | breeding months | Bit *m* set = the type reproduces readily in month *m* (0 = January … 11 = December). |
| *o*+12 | u8 | alternate breeding | Nonzero: only every second individual (in the game's iteration order) is considered when the type reproduces. Plants 1 (a few tree stages 0), animals 0. |
| *o*+13 | u8 | brood size | Upper bound on offspring per individual per breeding event; 0 = never reproduces. |
| *o*+14 | u32 | offspring type | Type number of what this type produces, or 0 for none. Also what is actually planted when the card is bought (see [Natural species](#natural-species-tree-shrub-flower-mammal-bird-reptile-cards)). |
| *o*+18 | u32 | food groups | Bit set: the food groups this type counts as when eaten. See [Food groups](#food-groups). |
| *o*+22 | u8 | cold limit | Lowest temperature tolerated, in °F + 50 (so 0 = −50 °F, 60 = 10 °F, 110 = 60 °F). |
| *o*+23 | u8 | rainfall classes | Bit set of tolerated rainfall classes: bit 0 dry, bit 1 moderate, bit 2 wet. |
| *o*+24 | u8 | disturbance | 1, 2 or 4. Only the value 4 has an effect: the individual loses health when it stands on developed land (a path or structure tile). |
| *o*+25 | u32 | attracts | Type number of a species that this type draws into the park, or 0. |

Plants (trees aside) end here: record length 29 + 5 + *n* bytes.

**Animal extension** (category has any of bits 4–6), 4 more bytes:

| Offset | Size | Field | Meaning |
|---|---|---|---|
| *o*+29 | u32 | diet | Bit set of food groups the animal eats; same numbering as *food groups*, plus bit 15 insects and bit 16 fish. |

**Tree extension** (category bit 0), 9 more bytes:

| Offset | Size | Field | Meaning |
|---|---|---|---|
| *o*+29 | u32 | growth age | Age in weeks at which this growth stage may turn into the next. 0 on the final stage. |
| *o*+33 | u32 | next stage | Type number of the next growth stage, 0 on the final stage. |
| *o*+37 | u8 | (unused) | Always 0; never read. |

**Structure extension** (category bit 3, "people stuff" and specials):

| Offset | Size | Field | Meaning |
|---|---|---|---|
| *o*+10 | u8 | footprint | Side length *s* of the square footprint in tiles; 0 means 1. Seen 0, 2, 3, 4, 5. |
| *o*+11 | u8 | visitor draw | Nonzero: placing one draws a park visitor (see [Attraction](#attraction-and-arrivals)). 1 on visitor facilities and awards, 0 on paths, terrain items and specials. |
| *o*+12 | s8 | entrance dx | Entrance tile offset from the footprint anchor, x. |
| *o*+13 | s8 | entrance dy | Entrance tile offset, y. (0, 0) = no entrance. |
| *o*+14 | 1 or 2 bytes | (unused) | Never read by the game. Gazebo, Fountain and Fire Hydrant carry a second byte of value 1, all others one byte 0. |

The entrance offset duplicates the `EntryTile` line of the type's animation definition; when
both exist the animation definition's value wins (they agree in the shipped data).
(confidence: high for the layout and the reading order; per-field meaning confidence is in
[Confidence and open questions](#confidence-and-open-questions))

### Categories

| Bit | Value | Category (card strip / census name) |
|---|---|---|
| 0 | 0x01 | Trees (all three growth stages) |
| 1 | 0x02 | Shrubs |
| 2 | 0x04 | Grasses and Flowers (also Charred Ground, Kudzu, UberGarbage) |
| 3 | 0x08 | People Stuff and other structures (paths, terrain items, garbage, fire, awards) |
| 4 | 0x10 | Mammals |
| 5 | 0x20 | Birds |
| 6 | 0x40 | Reptiles and Amphibians (also the jumping fish) |
| 7 | 0x80 | Flies (added to a mammal or bird: Bat 0x90, flying birds 0xA0). Dirt Path, Packed Earth and Garbage, although recorded as plain People Stuff (0x08), behave as ground coverings; see [People Stuff](#people-stuff-and-other-structures) step 4 (corrected 2026-11-30, cross-check with R7) |

Grouse, Roadrunner and the three water-bird forms are birds without the fly bit (0x20). The
table's ranges: 1–57 trees (19 species × sapling, pole, mature), 58–76 shrubs, 77–100
grasses and flowers, 101–129 mammals, 130–156 birds, 157–172 reptiles and amphibians
(Sycamore's three stages sit at 133, 138, 170 among them), 173–187 and 201–204 people stuff
and terrain items, 188–200 and 205–207 specials. (confidence: high)

A separate **visitor** type (category 0, type number 0) is built in, not stored in the table;
its animation definition is group 30000 (see below). (confidence: medium)

### Special kinds

| Kind | Types (type numbers) | Effect relevant here |
|---|---|---|
| 0 | ordinary | none |
| 1 | Dirt Path (173) | Joins neighbouring paths and entrances; becomes a bridge on water (see [Paths](#paths-and-bridges)). |
| 2 | Garbage Dump (189) | Cannot be bulldozed. Appears through a disaster: a 5 × 5 area is cleared and filled, and 20–39 Rats (122) are released nearby (corrected 2026-11-30, cross-check with R9; details in `hazards.md`). |
| 3 | Fire (ground 190, shrub 191, tree 192) | Cannot be bulldozed. Removing one re-evaluates the background music. |
| 4 | Kudzu (ground 194, shrub 195) | Spreads instead of taking the normal plant health update; the microphone plays a fixed sound on it. |
| 5 | Alien Tile (196) | Laid in a picture by the alien disaster. |
| 6 | Mallard (water) 197, Loon (water) 198, Swan (water) 199, Snp Turtle (water) 200 | Water form of a land species (of 134, 144, 153 and 172); chosen automatically on water (see below). |
| 7 | Water (175) | The terrain tool: deepens water instead of being placed. It is the only kind-7 type; paths are kind 1 and use the normal structure placement. (corrected 2026-11-29, cross-check with R4) |
| 8 | Garbage (188) | Litter. |
| 9 | Ranger Award (203), Rizzo Award (204) | Award statues. |
| 10 | UberGarbage (hidden) (205) | Hidden food source for the garbage-eating animals (its food group, bit 14, is in Black and Grizzly Bear's diet). |
| 11 | Fish B (206), Fish A (207) (jumping) | Decorative fish that appear on water tiles each week and vanish again. |

Other special types are ordinary kind 0: Charred Ground (193), Campfire (201), Picnic Table
(202). Type numbers added (corrected 2026-11-29, cross-check with R4). (confidence: high for
the kind numbers and which types carry them; medium for the disaster descriptions, which only
sketch subsystems outside this spec)

### Food groups

Bit *k* of a type's *food groups* says what it is as food; bit *k* of an animal's *diet* says
it eats that. The groups have no names in the data; the labels below are descriptive,
inferred from the members.

| Bit | Members (as food) | Label |
|---|---|---|
| 0 | Bearberry, Blueberry, Currant, Elderberry, Oregon Grape, Serviceberry, Viburnum, Winterberry, Juniper | berries |
| 1 | all birds | birds |
| 2 | Deer, Elk, Moose | browsing deer |
| 3 | Palm, Prickly Pear | fruit |
| 4 | most shrubs, grasses and flowers, Kudzu (ground) | foliage |
| 5 | Black Bear, Grizzly Bear, Bison, Bighorn Sheep, Deer, Elk, Moose | large mammals |
| 6 | most trees | tree |
| 7 | Beaver, Bobcat, Cougar, Coyote, Fox, Otter, Wolf | medium mammals |
| 8 | Beech, Black Walnut, Hickory, Oak | nuts |
| 9 | all reptiles and amphibians | reptiles and amphibians |
| 10 | Elm, Cherry, Fir, Loblolly, Magnolia, Ponderosa, Alder, Spruce, White Pine, Sycamore, Giant Sunflower | seeds and cones |
| 11 | small mammals (Armadillo, Bat, Chipmunk, Jackrabbit, Mouse, Opossum, Porcupine, Cottontail, Raccoon, Rat, Shrew, Skunk, squirrels, Weasel) | small mammals |
| 12 | Cattail, Water Hyacinth, Water Lily, Sedge | water plants |
| 13 | Elm, Aspen, Cherry, Beech, Walnut, Cottonwood, Hickory, Joshua Tree, Maple, Oak, Alder, Sycamore, Cinquefoil | leaves and bark |
| 14 | UberGarbage | garbage |
| 15 | (diet only) | insects: a park-wide pool, not individuals |
| 16 | (diet only) | fish: a park-wide pool, not individuals |

(confidence: high for the bit memberships, which are read straight from the data; the labels
are ours)

### Resources found from the type number *N*

| Resource | ID | Used for | Present for (in this data) |
|---|---|---|---|
| sprite (type 0) | 5000 + *N* | normal still image | 1–196, 201–204 |
| sprite | 6000 + *N* | autumn image | some trees, flowers and the three Sycamore stages |
| sprite | 7000 + *N* | winter image; also the dead image when no 4000 image exists | deciduous trees, many shrubs and flowers, Sycamore |
| sprite | 4000 + *N* | dead image | evergreens (Fir, Joshua Tree, Juniper, Loblolly, Palm, Ponderosa, Spruce, White Pine) and some shrubs and flowers |
| sprite | 8000 + *N* | card picture; its existence makes the type buyable | mature trees, all shrubs, flowers, animals (except water forms), Sycamore, 173–187, 201–204 |
| animation (type 1) | 30000 + 50 · *N* | animated drawing (animals, animated structures, the path) | 101–172 except the Sycamore stages 133, 138, 170; 173, 177–182, 184, 186, 187, 190–192, 197–200, 202, 206, 207; 30000 for the visitor |
| sound (type 5, `SOUNDZ.SPD`) | 21000 + *N* | the species' ambient call only; the microphone does not use it (corrected 2026-11-29, cross-check with R4) | most of 102–156 (45 of 55 slots filled) |
| Rizzo voice (type 10, `RIZZO.SPD`) | 28000 + *N* | the spoken species name that starts the microphone report (see `interface.md`) | species with a card |
| encyclopedia (type 6, `COMPUTER.SPD`) | 13000 + *N* | field-guide page | each species' card type; for trees the mature stage (13003 American Elm, 13006 Quaking Aspen, …) |

Whether each of 4000/6000/7000/8000 + *N* exists is checked once at load and remembered.
Check is "the archive has a non-empty entry with that ID". (confidence: high for the ID
scheme and which images exist; medium for the season and dead labels, see
[Image selection](#image-selection))

**Species status and resource flag byte (`NSPC` saved flags)** (added 2026-11-30, R15). Each
species keeps an 8-bit run-time flag byte that is written verbatim when saving a park (`NSPC`
record):

| Bit | Mask | Meaning |
|---|---|---|
| 7 | `0x80` | available / buyable (card picture 8000 + *N* exists; also updated by ranger-class unlocks and `MERRYMERRY`) |
| 6 | `0x40` | has winter sprite (7000 + *N* exists) |
| 5 | `0x20` | has autumn sprite (6000 + *N* exists) |
| 4 | `0x10` | has dead sprite (4000 + *N* exists) |
| 3 | `0x08` | has animation definition (30000 + 50 · *N* exists) |
| 2 | `0x04` | has ambient call sound (21000 + *N* exists) |
| 1 | `0x02` | unused (always 0; never read or written) |
| 0 | `0x01` | identified via Identa-Species |

Because bits 2–7 are derived from the `.SPD` archives at program start-up (and bit 7 is
recomputed from the saved ranger class when `STAT` loads), only bit 0 is per-park mutable state.
Loading a saved park therefore preserves bits 2–7 from start-up and restores **only bit 0** (and
rebuilds the session's identification count from the species whose bit 0 is set). (confidence:
high)

### Animation definitions (type 1)

Text, one keyword per line, `;` starts a comment. Group ID = 30000 + 50 · *N*. The first word
is `Animal` or `Building`. Keywords (matched case-insensitively on their leading letters, so
the data's `Turner` is read as `Turn` and `EntryTile` as its 8-letter prefix):

| Keyword | Meaning |
|---|---|
| `BaseID b` | Frame numbers below are relative: sprite ID = *b* + frame. The path uses 0, i.e. absolute IDs. |
| `Toward`, `Away`, `Loop` | Frame lists, comma-separated numbers and `a..b` ranges, repeats allowed. Animals: frames when moving toward or away from the viewer. Structures: the arriving, leaving and in-use sequences of a visitor using it. |
| `Turn` | Turning frames (animals). `Turn` and `Loop` fill the same list; the last one given wins. (corrected 2026-11-30, cross-check with R6) |
| `Speed v` | Movement step: an animal's progress changes by *v* per movement tick, and its frame index is the progress divided by *v*, so the frame advances once per tick while walking (`animals.md` §3, §6). Not used by structures. (corrected 2026-11-30, cross-check with R6) |
| `Simple 1` | Simplified animal drawing (any nonzero value; corrected 2026-11-30, cross-check with R6). |
| `AltBase v` | Structure: *v* is an absolute sprite ID (not added to `BaseID`). While a visitor uses the structure, sprite *v* is drawn underneath the in-use frame instead of the seasonal still; when idle the structure still shows 5000 + *N*. In the data *v* equals the `BaseID` (Swingset 38850, Merry-Go-Round 39050). (corrected 2026-11-30, cross-check with R12: an earlier version said the still is replaced by the first animation frame) |
| `EntryTile dx,dy` / `ExitTile dx,dy` | Structure entrance and exit tile offsets. Exit defaults to the entrance. |
| `LLinger k` | Structure: a visitor in the in-use loop leaves at the end of each pass through the loop with chance 1/*k*. Default 3. |

The definition is parsed the first time the type is drawn or used. How the frames are drawn
belongs to the rendering spec (R2). (confidence: high for keywords and the ID rule; `Turn`,
`Simple` and `Speed` semantics are now high, settled in `animals.md` §5–§7 (corrected
2026-11-30, cross-check with R6))

## Behaviour

### Load-time links

After all records are loaded, the *offspring type*, *attracts* and *next stage* numbers are
resolved to the types they name. A number with no matching type is left unresolved and has
no effect. (confidence: high)

### Climate suitability (card rating)

When a park's climate is set, every natural type gets a suitability rating shown on its card.
The rating is held by the game at run time (it is not a field of the record) as one of three
values: **good** = 8, **fair** = 16, **poor** = 32. These are the values that choose the card
frame in `interface.md`: 8 → frame 3100 (green), 16 → 3101 (yellow), anything else → 3102
(red) (colour names corrected 2026-11-30, cross-check with R12: they were read with the
palette in the wrong byte order). The microphone's extra "content" line (`interface.md`) is also given only to types
rated good. (corrected 2026-11-29, cross-check with R4) With the climate's yearly low
*L* and high *H* (°F + 50, table under [Constants](#constants)) and the type's cold limit *c*:

*p* = ⌊100 · (*H* − *c*) / (*H* − *L*)⌋

- Animals, and plants whose rainfall classes include the climate's class: **poor** if
  *p* < 50, **fair** if 50 ≤ *p* < 95, **good** otherwise.
- Plants whose rainfall classes miss the climate's class but would accept it on moist ground
  (classes shifted one step drier, see [Health](#health-weekly)): **poor** if *p* < 50,
  otherwise **fair**.
- Plants that accept neither: **poor**.

*p* is a whole-number division truncated toward zero. There is **no upper bound** and no heat
limit anywhere in the game: a type whose cold limit is far below the climate's low gets a large
*p* (Black Spruce in a Tropical park: *p* = 510) and is rated good if its rainfall fits. "Shifted
one step drier" means the plant's rainfall classes together with the same classes moved down
one bit (wet adds moderate, moderate adds dry, dry adds nothing). (added 2026-11-30, cross-check
with R12)

Structures are always rated **good** (green frame). (confidence: high)

### Which objects can be bought

Choosing a category tool fills the card strip with every **available** type of that
category. Availability is a run-time flag per type, not a field of the record: at load it is
set when the type has a card picture (8000 + *N*); afterwards only the ranger class (below)
and the MERRYMERRY cheat change it. The strip has room for 32 cards; the game does not check
the limit, but no category in the data has more than 29 available types. Natural types are
sorted by name (byte order); People Stuff stays in table order. Each card shows
"name ($price)". (corrected 2026-11-29, cross-check with R4) (confidence: high)

**Sort quirk** (corrected 2026-11-30, cross-check with R12): the sort leaves out the **last**
available type of the category in table order. That type stays at the end of the strip, after
the sorted rest. In the shipped data this shows in three categories: Trees end "… White Oak,
White Pine, **Sycamore**", Grasses and Flowers end "… Water Hyacinth, Water Lily, **Violet**",
Reptiles and Amphibians end "… Skink, Tree Frog, **Snapping Turtle**". In Shrubs (Winterberry),
Mammals (Wolf) and Birds (Woodpecker) the left-out type sorts last anyway. The list is built and
sorted when the category's strip is opened. (confidence: high; all three were seen in the
running game)

**MERRYMERRY** (added 2026-11-30, cross-check with R12) sets the Merry-Go-Round's availability
(and its price to 200, which is already the record's price). The ranger-class rule below is
applied again, and overrides the cheat, whenever a park is started or loaded. Park > New resets
the class to Skink, and a load sets the saved class. So the cheat lasts until the next Park > New
or Open in that session, unless the class in play is Wolf or higher anyway. It is not saved.
(confidence: high)

Three People Stuff cards depend on the player's **ranger class**, the same counter as the
promotions in `clock-and-money.md`: 0 Skink, 1 Duck, 2 Owl, 3 Wolf, 4 Elk. It rises by one
each time a promotion email is sent, up to Elk. Duck or higher makes the **Rizzo Award (204)**
available, Owl or higher the **Ranger Award (203)**, Wolf or higher the **Merry-Go-Round
(181)**; below those classes the card is absent even though a card picture exists. (corrected 2026-11-29, cross-check with R4)
(confidence: high for the thresholds and the link to promotions; promotion criteria are
outside this spec) (answered 2026-11-30, R8: the criteria and when they are checked are in
[`events.md`](events.md#31-promotion); the class rises when the promotion email is delivered,
not when it is read.)

A type can also carry **free units** ("free credits"), granted by the gift emails listed in
`clock-and-money.md` (40 units on Ponderosa Pine 48, Moose 115, Quaking Aspen 6, Red Maple 39,
Shooting Star 96; 0 on Sedge 95). Only natural types receive gifts. While a type has units its
card shows $0. Units are used up: (a) one each time a card page showing the type is built
(switching category, paging), and (b) by placement attempts as described under
[Placing objects](#placing-objects). (corrected 2026-11-29, cross-check with R4) (confidence: high for (b), medium for (a))
Free units belong to the session's object table, not to the park. They are **not saved**, and
neither Park > New nor Open resets them: within one session a pending gift survives both, and
after a restart every count is 0. (corrected 2026-11-30, cross-check with R12; confirms task
2D's finding)

### Tools and cursor

The tool modes relevant here: one per card category (Trees, Shrubs, Grasses and Flowers,
Mammals, Birds, Reptiles and Amphibians, People Stuff), the **Bulldozer**, the **Net**
(tooltip "Net"; the toolbar's name string is "The NOT Button") and the **Microphone**.
Choosing a category tool also turns that category's visibility on. Clicking the active
category tool again deselects it; clicking the active Net, Bulldozer or Microphone again keeps
it selected. Each tool choice plays sound 20010. (corrected 2026-11-29, cross-check with R4) (confidence: high)

The cursor tile under the mouse is found from the screen position by the isometric mapping of
R2. Placement tools act only when that tile is inside the map.

**Footprint outline:** in People Stuff mode, an *s* × *s* tile outline follows the cursor,
covering the tiles the selected structure would occupy (*s* = footprint, at least 1). No
other tool shows a placement outline, and nothing in the cursor changes when a placement
would be invalid; the only feedback is a sound (below). (confidence: medium; the outline's
drawing belongs to R2)

**Dragging:** with the button held, Trees, Shrubs, Grasses and Flowers and People Stuff repeat
the action each time the cursor enters a new tile (painting rows of flowers or a path);
Bulldozer and Net repeat on every mouse move. Animal tools act once per click.
(confidence: high)

### Terrain and tile states

Each tile has a terrain level: **land**, **shallow water** or **deep water**. Two derived
states matter for placement and health:

- **occupied land**: a land tile inside a structure's footprint (not a path, Packed Earth or
  Garbage; see the next section, corrected 2026-11-30, cross-check with R7);
- **developed land**: a land tile under a path or inside a structure's footprint;
- **moist**: a tile that is water, low-lying land of a generated map (height below 110, the
  "soil bit" of `park-rendering.md` section 13), or a tile that has been water at any time
  since the map was generated. Nothing ever clears it; it is saved with the park. Filling water in with the
  bulldozer leaves the tile moist. (corrected 2026-11-30, cross-check with R5: new maps do
  start with moist land; see [`plants.md`](plants.md#7-moisture))

A tile **accepts** a type when the type's terrain mask includes the tile's level and the tile
is not occupied land. (confidence: high for the rules, including how "moist" starts and
persists)

### Placing objects

All successful placements subtract the price from the money and add it to a per-category
spending total (plants; animals; people stuff), see `clock-and-money.md` for the budget lines.
The game refuses only if price > current money; there is no minimum balance.

#### Natural species (Tree, Shrub, Flower, Mammal, Bird, Reptile cards)

Let the card's type be *C* and the cursor tile *x*.

1. **Price.** If *C* has free units, one unit is used at once and the price is 0, whether or
   not the placement then succeeds; otherwise the price is *C*'s price. If the price exceeds
   the money: sound 20065, nothing else.
2. **What gets placed.** Normally the card's *offspring type*, or *C* itself if that is 0.
   This is how buying a mature tree (American Elm, $50) plants its **sapling** (Am Elm
   (sap)). For shrubs, flowers and animals the offspring type is the type itself. For the
   four species with a water form (Mallard Duck, Loon, Swan, Snapping Turtle): if the tile
   accepts the water form, the water form is placed; else if it accepts *C*, *C* is placed.
3. **Validity.**
   - The tile must accept the card type *C* (for the four water-form species: *C* or its
     water form). There is no other way round the terrain rule: in particular an animal is
     not allowed onto unsuitable terrain because a plant stands there. (corrected 2026-11-29, cross-check with R4) The placed type is not checked separately; in the data a sapling always
     has the same terrain mask as its card.
   - Plants (trees, shrubs, flowers) need a tile with no fixed object on it: no plant (alive
     or dead), path or structure.
   - Animals may share a tile with anything except occupied land, and with each other.
   - No spacing rule: plants may be placed on adjacent tiles (crowding only matters later,
     see [Health](#health-weekly)).
4. **Invalid terrain:** sound 20065. If the tile is land, the game counts consecutive
   invalid-terrain attempts whose tile has exactly the same complete tile state as the
   previous attempt's (level, moist, developed or occupied, and the shoreline markers the
   renderer uses), whatever species is being placed; a different state restarts the count
   at 1 and a successful placement resets it. At the third it raises a hint event about the
   species last tried (Rizzo's advice). An occupied tile on acceptable terrain fails silently
   and does not touch the count. (corrected 2026-11-29, cross-check with R4)
   Precisions (corrected 2026-11-30, cross-check with R12): the count does not stop or reset at
   3. Every further matching attempt counts on and raises the hint again, until Rizzo acts on
   it (`rizzo.md`), which zeroes the count. Refused attempts on water tiles neither count nor
   reset it, and do not change the remembered tile state. Only a successful **natural-species**
   placement resets it. People Stuff, the Water tool, the bulldozer, the Net and refusals for
   lack of money leave it alone. A land tile inside a structure's footprint counts as invalid
   terrain (20065, and it counts).
5. **Success:** a new individual at full health (*h*<sub>max</sub>) and age 0 appears on the tile;
   the price is charged; sound 20023 for a plant, 20024 for an animal.

(confidence: high)

#### People Stuff and other structures

Let the card's type be *C*, cursor tile (*x*, *y*), footprint *s* = max(1, footprint).

1. **Price.** If *C* has free units, one is used now, before validity, and the
   affordability check is skipped. Otherwise, if the price exceeds the money, nothing happens
   (no sound). On success the price is waived only if a further unit remains, which is then
   used too (see the free-unit quirk). No gift gives People Stuff free units, so in normal
   play this path is never taken. (corrected 2026-11-29, cross-check with R4)
2. **Water tool** (kind 7): if the tile is land it becomes shallow water; if shallow it
   becomes deep (see [Terrain changes](#terrain-changes)). Sound 20027. Deep water: nothing.
   The price (the record's, $100) is charged on each use that changes the tile, and goes to
   the People Stuff line. On deep water the tool falls through to the ordinary structure rule
   below; Water's terrain mask is land only, so nothing happens there: no sound, no charge.
   With too little money nothing happens and the tile is not changed. When dragging, each new
   tile entered is one use. (added 2026-11-30, cross-check with R12)
3. **Any other structure:** the footprint is the square of tiles
   *x* − *s* + 1 … *x* by *y* − *s* + 1 … *y* (the cursor tile is the footprint corner with the
   largest x and y). Every footprint tile must be inside the map, must accept *C*, and must
   have no fixed object. If any tile fails, nothing happens (no sound).
4. **Success:** the structure is placed; sound 20025; the price is charged (see the quirk on
   free credits). Every land tile of the footprint becomes occupied and developed land, and
   any animals or visitors standing on those tiles are removed from the park. Exception:
   Dirt Path (173), Packed Earth (174) and Garbage (188) are **ground coverings**: they only
   make a land tile developed, the tile does not become occupied, and nothing standing on it
   is removed. Animals and visitors walk on them, visitors even where they lie on water
   (bridges), and visitors never "enter" them (`visitors.md`). The only other observable
   difference: litter may replace Packed Earth (`visitors.md` section 8). Drawing, picking,
   the layer buttons and the map treat them as ordinary People Stuff (confidence: medium for
   this last point). (corrected 2026-11-30, cross-check with R7)
5. The structure's **anchor** is the footprint corner (*x* − *s* + 1, *y*). The **entrance**
   is anchor + (entrance dx, entrance dy), a tile just outside the footprint in the shipped
   data. If a path is on the entrance tile, the path joins the structure (below).

Paths are structures with footprint 1 and terrain mask land + shallow + deep, so a path can
be laid on water. (confidence: high)

#### Paths and bridges

A path tile records which of its four edge-neighbours it joins: a neighbour joins if it is a
path, or a structure whose entrance is this tile. Joins are updated on both sides whenever a
path or structure is placed or removed.

- On land, a path tile shows sprite 3060 + *j*, where *j* is a 4-bit join number: +1 joined
  toward −y, +2 toward +x, +4 toward +y, +8 toward −x. A path on land makes the tile
  developed land.
- On water (shallow or deep) it is a **bridge**, drawn with one of three bridge sprites
  38651 + *b*: *b* = 0 for joins on the y axis only (*j* = 1, 4 or 5), *b* = 1 for joins on
  the x axis only (*j* = 2, 8 or 10), *b* = 2 otherwise (no joins, corners, junctions).

These are the path type's animation definition lists (`Toward` 03060..03075, `Away`
38651..38653). (confidence: high for the rule, medium for which screen direction each axis
is)

### Removing objects

There is **no refund** for anything removed, and removal is free.

- **Bulldozer:** picks the topmost visible plant or structure drawn under the cursor (only
  categories currently visible), else the fixed object on the cursor tile. If one is found,
  it is removed with sound 20027, unless it is a Fire or the Garbage Dump, which cannot be
  bulldozed (nothing happens). If the cursor tile has no object, the bulldozer **dries** the
  tile one level: deep → shallow, shallow → land (sound 20027). Land with nothing on it:
  nothing. Bulldozing a structure removes its whole footprint and frees the tiles (no longer
  occupied or developed); bulldozing a path unjoins its neighbours.
- **Net:** removes the topmost visible animal under the cursor (mammal, bird, reptile
  or amphibian), sound 20026. It never removes plants or structures.
- **Microphone:** removes nothing. It plays 20010, then a visitor's remark, Kudzu's sound
  4003, or, for plants and animals, Rizzo's spoken report (species name 28000 + *N*, then
  condition lines), as described in `interface.md`. It does not play the 21000 + *N* species
  calls. (corrected 2026-11-29, cross-check with R4)

Dead plants stay on their tile (drawn with their dead image) and can be bulldozed like live
ones. (confidence: high)

### Terrain changes

When a tile's level changes (water tool, bulldozer; no disaster changes levels, corrected
2026-11-30, cross-check with R5):

- every individual on the tile whose terrain mask does not include the new level is removed
  (plants, structures, paths and animals alike: the water tool on a building's footprint
  removes the building);
- deep water may never touch land along an edge: making a tile land turns its deep
  neighbours shallow, and making a tile deep turns its land neighbours shallow; each such
  change applies these rules again (so it can remove objects on the neighbours too).
  Neighbours are the four edge neighbours (±1 in x or y); diagonal neighbours are not
  affected, so deep water and land may touch at a corner. Neighbours outside the map are
  ignored. (corrected 2026-11-29, cross-check with R4)
- edge masks (`park-rendering.md` §3) are updated for the tile and its neighbours. For the
  sides at *x* = 0 (NW) and *x* = 127 (SE) the update uses the same storage-order row-wrap
  neighbour as the map generator: the last tile of the row above, or the first tile of the row
  below. That wrapped tile's kind decides the edited tile's bit, and the wrapped tile's own
  facing bit is set or cleared. The deep/land knock-on change, however, never crosses the
  wrap: the edit addresses that neighbour as *x* − 1 = −1 or *x* + 1 = 128, which is off the
  map and ignored. A deep tile can therefore end up storage-adjacent to new land across the
  wrap. The *y* edges do not wrap. (added 2026-11-30, cross-check with R12)
- a path that ends up on water becomes a bridge, and back.

(confidence: high)

### Attraction and arrivals

Whenever an individual is added to the park (placed, born or arriving):

- if its type has an *attracts* type, and that type's population as recorded at the end of
  the previous week is 0, the attracted type is queued for arrival. For the four land forms
  with a water form the recorded population includes the water form; types without a card
  always count as 0 (corrected 2026-11-30, cross-check with R6: was "currently has no
  individuals");
- if it is a structure with a *visitor draw*, a visitor is queued.

The queue holds each type at most once and at most 20 types. It works as a stack: a new
type goes in at the front, and adding to a full queue first drops the **oldest** entry (the
one at the back). (corrected 2026-11-30, cross-check with R7: earlier versions said the
newest entry is replaced and the oldest are kept) Once a week one type is taken from the
front, i.e. the most recently queued type arrives first:

- a visitor appears within ±3 tiles (clamped to the map) of a random individual structure
  whose type has a *visitor draw* (a random such type present in the park, then a random
  individual of it; details in [`visitors.md`](visitors.md#1-where-visitors-come-from),
  added 2026-11-30, cross-check with R7); with none in the park, on a random tile as below;
- anything else appears on a random tile with 1 ≤ x ≤ 126 and 1 ≤ y ≤ 126;
- the arrival happens only if the tile accepts the type (and, for a plant, has no fixed
  object). Otherwise the arrival is lost.

Examples: planting American Elm (attracts Tree Squirrel) or Mouse (attracts Owl) eventually
brings a Tree Squirrel or an Owl if none is in the park. (confidence: high for the queue
rules, medium for the visitor placement)

### What the weekly simulation does with the fields

The weekly order of passes is in `clock-and-money.md`. Pass A is the health update, pass B
tree growth, pass C (first week of each month) reproduction, pass D aging; the park-wide
updates handle dead plants, one arrival, the food census and the jumping fish. The rules
below are a summary for field meanings; every gain or loss is applied with health clamped
to 0…*h*<sub>max</sub>. (confidence: medium overall; per-rule notes below)

#### Health (weekly)

Let *T* be the current temperature (°F + 50), *c* the cold limit, *v* the vigor, and the
**cold stress** *k* = min(1, (*c* − *T*) / 16) (negative when warm enough). The park's
rainfall class *R* comes from the climate (1 dry, 2 moderate, 4 wet). A plant **tolerates
the rainfall** if its rainfall classes include *R*, or if it stands on a moist tile and its
classes shifted one step drier (a wet-tolerant plant also accepts moderate, a moderate one
also dry) include *R*.

Trees: each week three adjustments are applied in turn.

- *Climate:* if *k* > 0.01 the tree loses ⌊*v* · *k*⌋ health; otherwise it gains *v*.
- *Disturbance:* with disturbance 4, standing on developed land costs a further ⌊*v* / 2⌋.
- *Water and spacing:* if the rainfall is not tolerated the tree loses *v* + rand(*v* + 1).
  If it is tolerated and another live mature-stage tree stands within the 5 × 5 square
  centred on it, the tree loses *v* or 2*v* (even odds). This is the tree **spacing** rule.

Shrubs, grasses and flowers: the first case that applies is used.

- *Weak:* health below ⌊*h*<sub>max</sub> / 4⌋: loses ⌊*v* / 2⌋, nothing else.
- *Cold:* *k* > 0.01: loses ⌊*v* · *k*⌋.
- *Otherwise:* gains *v*; with disturbance 4 on developed land loses ⌊*v* / 2⌋; if the
  rainfall is not tolerated loses *v* + rand(*v* + 1).

Animals: the first case that applies is used.

- *Weak:* health below ⌊*h*<sub>max</sub> / 4⌋: loses ⌊*v* / 2⌋.
- *Overpopulation:* with population *P* of the type and cap *Q* (below), when *P* > *Q*, with
  probability (*P* − *Q*) / *Q* the animal loses ⌊*v* / 2⌋. (When the chance fails, the next
  cases are tried.) *P* is the population recorded at the end of the previous week, not the
  live count. It includes the water form for the four land forms, and is 0 for types without
  a card (`animals.md` §11). (corrected 2026-11-30, cross-check with R6)
- *Cold:* *k* > 0.001: loses ⌊*v* · *k*⌋.
- *Otherwise:* with disturbance 4 on developed land loses ⌊*v* / 2⌋; then it feeds (below).

The wording of this section was rewritten from step lists into prose; the rules are unchanged
(corrected 2026-11-29, cross-check with R4).

The population cap *Q* is hard-coded from the animal's own *food groups*: 100 if it is a
bird (bit 1); otherwise 600 for reptiles (bit 9); otherwise 400 for medium mammals (bit 7);
otherwise 100 for large mammals or deer (bits 2 or 5); otherwise 600.
(confidence: medium for the order and amounts; high for the thresholds 0.01 and 0.001 and the
divisor 16. The tree and shrub/grass/flower rules are confirmed exact by R5, confidence high,
with precisions in [`plants.md`](plants.md) section 2; corrected 2026-11-30, cross-check with
R5)

#### Feeding (animals)

Flying animals choose a random prey type, weighted by population, among types (other than
their own) with individuals at the previous week's census whose food groups meet their diet
(corrected 2026-11-30, cross-check with R6: not the live count); they eat
*e* = min(appetite, prey individual's health) from one random individual of it, which loses
that much health. With no prey, a diet including fish or insects eats up to *appetite* from
the park's fish pool (the number of water tiles) or insect pool. Fish come first, and insects
are tried only when the fish pool is empty. Both pools are rebuilt by the weekly census and
used up by flyers during the week (`animals.md` §10; corrected 2026-11-30, cross-check with
R6). The prey weights are the previous week's census populations. The animal's health then
changes by trunc((2*e* / appetite − 1) · *v*): +*v* when fully fed, −*v* when starving.
With appetite 0 the formula is undefined; the original then changes health by 0. No flying
animal in the data has appetite 0, so this never happens with the shipped table. (corrected 2026-11-29, cross-check with R4)
Non-flying animals forage locally: see `animals.md` §9 (corrected 2026-11-30, cross-check
with R6). (confidence: medium)

The **food census** (weekly) sums, per food group, supply = Σ *v* · population over types in
that group and demand = Σ appetite · population over animals whose diet includes it. It is
used by reproduction (below) and the PDA. (confidence: medium)

#### Reproduction (monthly, first week of the month)

For each type with brood size *b* > 0 and an offspring type, per individual (every second
one if *alternate breeding* is set):

- chance: 7/8 if the current month's bit is set in *breeding months*, else 1/88;
- the individual must be older than 23 weeks and have health ≥ ⌊*h*<sub>max</sub> / 4⌋;
  animals need health > *h*<sub>max</sub> − ⌊*h*<sub>max</sub> / 4⌋;
- number of offspring: animals rand(*b* + 1), plants rand(2*b* + 1);
- each offspring goes to a random tile within ±*r* of the parent in x and y, where *r* is 64
  for flying animals, 5 for trees, 7 for shrubs, 3 for flowers, 32 for non-flying birds and
  1 for other animals; positions outside the map are skipped;
- the tile must accept the offspring type. Animals: if it does not accept the offspring type
  but accepts that type's own offspring type (the water or land form), that form is used;
  if both are accepted, each is chosen with even odds;
- a plant offspring needs an empty tile, or a tile holding Charred Ground, a dead shrub or
  flower, or a dead tree stage whose own offspring type is 0 (most saplings); that object is
  replaced;
- offspring start at full health, animals then lose rand(⌊*h*<sub>max</sub> / 2⌋ + 1). If
  the **offspring** type's *h*<sub>max</sub> ≤ 1 the new individual is not added (the parent's
  *h*<sub>max</sub> doesn't matter). (corrected 2026-11-30, cross-check with R5: an earlier
  version read as if it were the parent's)

(confidence: medium for the odds and conditions, high for the radii; for plants the rules are
confirmed exact by R5, confidence high, with precisions in [`plants.md`](plants.md) section 4)

#### Growth (trees)

A tree stage with a next stage turns into it when its age ≥ *growth age*, its health is above
*h*<sub>max</sub> − ⌊*h*<sub>max</sub> / 4⌋, and a 1-in-6 weekly chance succeeds. Age is kept;
health is set to the new stage's *h*<sub>max</sub>. American Elm: sapling → pole at 96 weeks or later, pole
→ mature at 240 weeks or later (ages are cumulative). (confidence: high)

#### Aging and death

Every week every live natural individual's age increases by 1; dead plants don't age
(corrected 2026-11-30, cross-check with R5). Once age > lifespan, each week has
a 1-in-6 chance of death by old age. Structures do not age.

At health 0 an individual dies. A dead plant whose type has a 4000 + *N* or 7000 + *N* image
stays on its tile as a dead plant; any other dead individual is removed. Each week a dead
plant revives (health ⌊*h*<sub>max</sub> / 2⌋, age reset to 0) with chance 2 / (6 · *h*<sub>max</sub> + 1); otherwise,
unless it is a non-final tree stage, it is removed with chance 1/100. (confidence: high; the
age reset added 2026-11-30, cross-check with R5; full rules in [`plants.md`](plants.md))

### Image selection

For a still image (plants, still structures) the game uses the **vegetation state** from
`clock-and-money.md`:

- green: 5000 + *N*;
- autumn: 6000 + *N* if it exists, else 5000 + *N*;
- winter: 7000 + *N* if it exists, else 6000 + *N* if it exists, else 5000 + *N*;
- dead plant: 4000 + *N* if it exists, else 7000 + *N* (one of them always exists, otherwise
  the plant would not have stayed).

Animated types (those with an animation definition) are drawn from their animation frames
(R2). (confidence: high for the ID order, medium for the state names)

### Sounds

| ID (`SOUNDZ.SPD`) | When |
|---|---|
| 20010 | choosing a tool; microphone pick |
| 20023 | plant placed |
| 20024 | animal placed |
| 20025 | structure placed |
| 20026 | animal removed with the Net |
| 20027 | bulldozer removal; any terrain change by bulldozer or water tool |
| 20065 | natural species: cannot afford, or terrain not accepted |
| 21000 + *N* | species call, ambient only (corrected 2026-11-29, cross-check with R4) |
| 4001 | Garbage Dump disaster |
| 4003 | microphone on Kudzu; start of the Kudzu disaster (`plants.md` section 8) (corrected 2026-11-30, cross-check with R5) |

(confidence: high)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Map size | 128 × 128 tiles | hard-coded | high |
| Image ID bases | dead 4000, normal 5000, autumn 6000, winter 7000, card 8000 (+ *N*) | hard-coded | high |
| Animation definition ID | 30000 + 50 · *N* | hard-coded | high |
| Species call ID | 21000 + *N* | hard-coded | high |
| Field-guide page ID | 13000 + *N* | data (`COMPUTER.SPD` type 6 group 13003) | high |
| Card strip capacity | 32 slots, not checked; at most 29 available types per category in the data | hard-coded | high (corrected 2026-11-29, cross-check with R4) |
| Cold stress divisor | 16 (°F) | hard-coded | high |
| Cold stress thresholds | plants 0.01, animals 0.001 | hard-coded | high |
| Animal population caps | 100 / 600 / 400 / 100 / 600 (see Health) | hard-coded | medium |
| Reproduction chance | 7/8 in season, 1/88 out of season | hard-coded | medium |
| Minimum breeding age | > 23 weeks | hard-coded | high |
| Offspring radius | trees 5, shrubs 7, flowers 3, non-flying birds 32, flying 64, other animals 1 | hard-coded | high |
| Tree crowding square | 5 × 5 centred | hard-coded | high |
| Growth chance | 1/6 per week | hard-coded | high |
| Old-age death chance | 1/6 per week once age > lifespan | hard-coded | high |
| Dead plant: revive / removal | 2 / (6 · *h*<sub>max</sub> + 1); 1/100 | hard-coded | high (corrected 2026-11-30, cross-check with R5) |
| Arrival queue | 20 types, one arrival per week; a stack: newest arrives first, oldest dropped when full (corrected 2026-11-30, cross-check with R7) | hard-coded | high |
| Visitor arrival spread | ±3 tiles | hard-coded | medium |
| Arrival area | 1…126 in x and y | hard-coded | medium |
| Ranger-class unlocks | Duck: Rizzo Award (204); Owl: Ranger Award (203); Wolf: Merry-Go-Round (181) | hard-coded | high (corrected 2026-11-29, cross-check with R4) |
| Garbage Dump disaster | 5 × 5, 20–39 Rats (corrected 2026-11-30, cross-check with R9) | hard-coded and data (footprint 5) | high |
| Random generator | *r* ← 1103515245 · *r* + 12345 (mod 2³²), output bits 16–30 | hard-coded | high |

Climate table (index order as on the setup screen; temperatures in °F + 50):

| Climate | Low *L* | High *H* | Rainfall class | Rainfall shown (in/yr) |
|---|---|---|---|---|
| Tropical | 115 (65 °F) | 143 (93 °F) | wet | 60 |
| Subtropical | 80 (30 °F) | 140 (90 °F) | wet | 45 |
| Maritime | 80 (30 °F) | 125 (75 °F) | wet | 60 |
| Continental Warm | 40 (−10 °F) | 130 (80 °F) | moderate | 35 |
| Continental Cool | 30 (−20 °F) | 120 (70 °F) | moderate | 30 |
| Semi-Arid | 30 (−20 °F) | 134 (84 °F) | moderate | 25 |
| Arid | 60 (10 °F) | 145 (95 °F) | dry | 10 |
| Mountain | 20 (−30 °F) | 120 (70 °F) | moderate | 20 |
| Mediterranean | 80 (30 °F) | 137 (87 °F) | moderate | 20 |

(hard-coded; confidence high for the values, medium for the row order, which follows the
order of the climate names in the executable's strings; shared with `clock-and-money.md`)

## Edge cases and quirks

- **Buying a tree plants a sapling.** The card is the mature tree at $50; the object placed is
  its sapling (offspring type). Saplings and poles have no card and price 0.
- **Cherry, Palm, Ponderosa and Sycamore saplings** list themselves as offspring; all other
  saplings list 0. Every sapling has brood size 0, so no sapling ever reproduces; the
  difference only shows when they are dead: those four block seedlings (and litter) instead
  of being overgrown. Poles do reproduce (brood 2–4, offspring the sapling). (corrected
  2026-11-30, cross-check with R5: an earlier version said the four saplings can reproduce)
- **Water forms:** a Mallard Duck card placed on water creates "Mallard (water)"; the two forms
  point at each other as offspring, so ducks born on water are water forms and vice versa.
  Snapping Turtle's land form cannot stand on water but its water form can, so on water the
  card still succeeds.
- **Free units are used early.** Natural species: a unit is used on every placement click,
  before validity, so an invalid click wastes it (that attempt is free). Building a card
  page also uses one unit per card shown, so a gift can run out from browsing alone (see
  `clock-and-money.md`). People Stuff (never gifted in the shipped game): a unit is used
  before validity; after a successful placement, if another unit remains it is used too and
  the item is free, otherwise the full price is charged without an affordability check.
  (confidence: high for placement, medium for page building) (corrected 2026-11-29, cross-check with R4)
- **Money never goes negative in normal play.** The only way past the affordability check is
  the People Stuff free-unit path above, and no gift or other event gives People Stuff free
  units. If a port ever gives People Stuff free units it should decide that case itself: in
  the original one unit would charge the full price unchecked and could push money below 0,
  after which the affordability test, which compares as an unsigned number, would let any
  purchase through. (confidence: high that it is unreachable; low for the hypothetical)
  (corrected 2026-11-29, cross-check with R4)
- **Building placement fails silently**, unlike natural species which play 20065.
- **The water tool ignores what is on the tile.** Deepening a tile removes anything that cannot
  stand on the new level, including a structure's whole footprint, and can turn neighbouring
  land into shallow water, removing objects there too.
- **Bulldozer on Fire or Garbage Dump** does nothing, and does not fall through to drying the
  tile.
- **Dead plants block planting** until bulldozed, revived or decayed.
- **Food-shortage brood halving:** during reproduction an animal type compares its diet's
  census balance per individual; if it is negative, each individual's brood is halved
  (rounded up) with even odds. The balance is divided as an unsigned number, so it is only
  ever negative when the type has exactly one individual. (confidence: high, confirmed by R6;
  corrected 2026-11-30, cross-check with R6, was low)
- **Disturbance on plants:** never happens. A tile is developed only while a path or
  structure stands on it: the mark is cleared when that object goes and whenever the tile's
  level changes, and plants never set it. A plant is its tile's fixed object, so it is never on
  developed land; the rule only affects animals on paths, ground coverings and the like.
  (corrected 2026-11-30, cross-check with R13, `plants.md` question 2; was medium.
  Confidence: high)

## How to verify

Observations for O1/O2 (patched original under Wine):

1. Buy American Elm on land: money −$50, sound 20023, the placed object's census name is
   "Am Elm (sap)". Try it on water: sound 20065, money unchanged.
2. Buy Cattail (shallow only) on land and on shallow water; Water Lily on deep water.
3. Place a Mallard Duck card on land and on water; check the census for "Mallard Duck" vs
   "Mallard (water)".
4. Select Swingset: a 2 × 2 outline follows the cursor; the occupied tiles extend from the
   cursor tile toward the screen directions of −x and −y. Try overlapping a flower: nothing
   happens, no sound.
5. Lay a path ending at the Swingset's entrance and watch the path tile change to a joined
   sprite. Lay a path across shallow and deep water: bridge sprites.
6. Bulldoze a bench, a path, a flower and a dead tree: each disappears, no money back, sound
   20027. Bulldoze an empty shallow tile (becomes land) and a deep one (becomes shallow).
   Try to bulldoze a fire: nothing.
7. Use the Net on a deer: it disappears, sound 20026; on a tree: nothing.
8. Use Water on land under a 2 × 2 structure: the structure disappears.
9. Plant one American Elm in a park without squirrels and watch for a Tree Squirrel to
   arrive within a few weeks somewhere in the park.
10. Fast-forward: an Elm sapling becomes a pole no earlier than ~2 game years after planting,
    and mature no earlier than 5 years.
11. Check card ratings in a Tropical park: Iguana (cold limit 60 °F) rated good, Black Spruce
    poor. (corrected 2026-11-30, cross-check with R12: Black Spruce is rated **good** (green) in
    a Tropical park, *p* = 510 with wet rainfall, and fair (yellow) in Semi-Arid. Both were seen
    in the running game. There is no upper bound.)
12. Accept a free-trees gift email, then page the card strip back and forth and watch the
    free count drop (card shows $0 until it runs out); click the gift tree on water and check
    that a unit is used.
13. Re-click an active category button (tool drops) and an active Bulldozer (stays).

## Confidence and open questions

Overall: **high** for the record layout, categories, terrain mask, price, special kinds,
resource numbering, placement validity, footprint geometry, costs, sounds and removal rules;
**medium** for the simulation summary (health, feeding, reproduction, arrivals), which was
traced to establish field meanings but is not a complete ecology spec; **low** where marked.

Per field:

| Field | Confidence |
|---|---|
| type number, special kind, name | high |
| category, terrain mask, price | high |
| lifespan, growth age, next stage | high |
| vigor | medium (several uses, all scaled by it) |
| appetite | medium (flying animals traced; local foraging not traced) |
| max health | high |
| breeding months, alternate breeding, brood size, offspring type | medium–high |
| food groups, diet | high for the mechanism; labels are ours |
| cold limit | high |
| rainfall classes | high |
| disturbance | medium (only value 4 has any effect found) |
| attracts | high |
| footprint, entrance, visitor draw | high |
| unused bytes | high that the game never reads them |

Open questions:

- ~~How non-flying animals forage, move and choose tiles (and how appetite works for them).~~
  Answered by R6 (2026-11-30): see `animals.md` §4 and §9.
- ~~What the insect pool counts.~~ Answered by R5 (2026-11-30): an eighth of the tiles
  whose occupants carry food group 0, 2, 3, 4, 6, 8, 10 or 13 (mostly plants); see
  `plants.md` section 10.
- ~~Whether new maps start with land near water marked moist.~~ Answered by R5
  (2026-11-30): yes, generated land below height 110 starts moist; see `plants.md`.
- The criteria for ranger promotions are outside this spec.
- ~~How visitors choose and use structures (`Loop`, `LLinger`, entrance and exit)~~
  Answered by R7 (2026-11-30) in [`visitors.md`](visitors.md). Still open: the
  people-stuff spending line's label in the budget.
- Fire, Kudzu, garbage, aliens and the Garbage Dump are only sketched.

## Questions from implementation

Review questions (wave 1 cross-check with `clock-and-money.md` and `interface.md`), answered
by research on 2026-11-29.

**Q1. Free units: when are they used up, and who grants them?**
A. Gifts come only from the "?" emails listed in `clock-and-money.md`, all for natural types.
A unit is used per placement click (before validity) and per card page build. The People
Stuff rule ("only on success") in `clock-and-money.md` was wrong and is corrected there: a
People Stuff unit would be used before validity, with a second one on success; the path is
unreachable in normal play.

**Q2. Can money go negative?**
A. Not in normal play; `clock-and-money.md` is right in practice. See the quirk "Money never
goes negative in normal play".

**Q3. Which name does the animal-removing tool have?**
A. Its tooltip is "Net"; this spec now uses that name.

**Q4. Does the microphone play the 21000 + *N* calls?**
A. No. It plays Rizzo's spoken report (28000 + *N* and condition lines); 21000 + *N* is only
the ambient call.

**Q5. What is kind 7?**
A. Only the Water item (175). Paths are kind 1 and are placed like other structures.
`interface.md` is corrected.

**Q6. What chooses the card frame?**
A. The run-time suitability rating: 8 good (green 3100), 16 fair (yellow 3101), 32 poor (red
3102); structures are always 8. (colour names corrected 2026-11-30, cross-check with R12)

**Q7. Habitat placement, availability, the 32-card limit, re-clicking tools.**
A. There is no "animal on a matching plant" rule; `interface.md` misread the water-form
rule and is corrected. Availability is a run-time flag (card picture at load, then ranger
class and the MERRYMERRY cheat), not a field of the record. The strip has 32 slots and no
check; the data never needs more than 29. Re-clicking deselects only category tools.

**Q8. Is the award level the ranger class?**
A. Yes. It is the same counter (Skink 0 … Elk 4) that drives the promotion emails.

**Q9. The Health section read like code.**
A. Rewritten as prose: each rule now says what is gained or lost and which case wins.

**Q10. A camel-case name for max health looked like an internal identifier.**
A. Replaced by *h*<sub>max</sub> ("max health") throughout.

**Q11. Deep/land adjacency: 4 or 8 neighbours?**
A. Four edge neighbours only; diagonal contact is allowed. Neighbours outside the map are
ignored.

**Q12. "Same terrain state" for the hint counter: level only, or level plus moist?**
A. The complete tile state: level, moist, developed/occupied and the shoreline markers. Any
difference restarts the count at 1; a successful placement resets it to 0. The species tried
does not matter.

**Q13. Feeding with appetite 0?**
A. Undefined in the formula; the original changes health by 0. No flying animal has appetite
0 in the data.

**Q14. What happens when the arrival queue is full?**
A. The most recently queued entry is dropped and the new type takes its place; the oldest
19 are kept. (corrected 2026-11-30, cross-check with R7: this answer was wrong. New types go
in at the front and the weekly arrival takes the front, so the queue is a stack; when it is
full, the **oldest** entry is dropped and the 19 newest are kept, plus the new one.)

**Q15. Type numbers for the special kinds and award unlocks.**
A. Added to the special-kinds table and the constants: Dirt Path 173, Water 175, Garbage
188, Garbage Dump 189, Fire 190–192, Charred Ground 193, Kudzu 194–195, Alien Tile 196,
water forms 197–200, Ranger Award 203, Rizzo Award 204, UberGarbage 205, Fish 206–207,
Rats 122; unlocks Rizzo Award 204 (Duck), Ranger Award 203 (Owl), Merry-Go-Round 181 (Wolf).

From the wave 2 observation run O2 (2026-11-30, details in
[`verify-wave1.md`](../observations/verify-wave1.md)):

**Q16. Card frame colours.** Climate suitability says good → 3100 (green), fair → 3101
(cyan), poor → 3102 (blue). On screen the frames are green, yellow and red. Sprites 3101 and 3102
read with the palette as blue-green-red are yellow (255, 231, 0) and red (215, 0, 0). Please
correct the colour names (the mapping of ratings to sprites is unchanged as far as seen).

*Answer (answered 2026-11-30, R12):* only the names were wrong: good → 3100 green, fair → 3101
yellow, poor → 3102 red. Corrected in "Climate suitability" and in `interface.md`. Seen again
in a Tropical park: Black Spruce green, Black Cherry and others red. Confidence: high.

**Q17. Card order.** "Natural types are sorted by name (byte order)", but in a Continental Cool
park the tree strip's page 2 ends White Fir, White Oak, White Pine, **Sycamore**. Sycamore
(type 170, the last tree record) sits after White Pine. What is the actual ordering rule?

*Answer (answered 2026-11-30, R12):* a sort that stops one short. The strip's list is collected
in table order and sorted by name in byte order, but the sorted range leaves out the last
element, so the category's last available type in table order stays at the end. Predicted from
the data and then seen in the running game: Grasses and Flowers end "… Venus Flytrap, Water
Hyacinth, Water Lily, **Violet**" and Reptiles and Amphibians "… Rattlesnake, Salamander, Skink,
Tree Frog, **Snapping Turtle**". In Shrubs, Mammals and Birds the left-out type (Winterberry,
Wolf, Woodpecker) sorts last anyway. Body corrected ("Sort quirk"). Confidence: high.

**Q18. Census names.** "How to verify" items 1 and 3 expect the census to show the placed
object's own name ("Am Elm (sap)", "Mallard (water)"). The PDA's Park Census only ever listed
"American Elm (n)" and "Mallard Duck (3)", after placing an elm sapling, a Mallard on land and a
Mallard on deep water that showed as a swimming duck. Does the census group growth stages and
water forms under the card species, and are those individuals counted in that line?

*Answer (answered 2026-11-30, R11; `pda.md` §9 Park Census):* yes. The census lists only
available types, so a tree appears under its mature, card name and an animal with a water form
under its land form's name. The count is the last weekly population sample ("graph
population"), read as the sum of the tree's three stages (following the next-stage links) or of
the land and water forms. So "American Elm (n)" counts saplings, poles and mature elms, and
"Mallard Duck (3)" counts the ducks on land and on water. The sapling, pole and water-form types
never get a line of their own. Items 1 and 3 of How to verify should expect the card name.

From implementation wave 2 (tasks 2A, sim core, and 2D, saved parks), answered by R12 on
2026-11-30:

**Q19 (from 2A). Black Spruce rating.** Verify item 11 expects poor in a Tropical park, but the
record (cold limit 0, wet) gives *p* = 510, which rates good. Is there an upper bound, or is the
verify item wrong?

*Answer (answered 2026-11-30, R12):* the verify item is wrong. There is no upper bound and no
heat limit: *p* = ⌊100 (*H* − *c*) / (*H* − *L*)⌋ is only compared with 50 and 95. Black Spruce
is good in Tropical (wet rainfall, *p* = 510). In the running game its frame was green in a
Tropical park and yellow (fair, wet-only plant in a moderate climate) in Semi-Arid. Verify item
11 corrected. Confidence: high.

**Q20 (from 2A). The Water tool's price.** Is the $100 charged per use, to People Stuff, only
when the tile changes? What happens on deep water?

*Answer (answered 2026-11-30, R12):* yes to all three. Each use that turns land into shallow or
shallow into deep charges the record's price ($100) to the People Stuff line, with sound 20027.
With too little money nothing happens and the tile stays as it was, silently. On deep water the
tool falls through to the ordinary structure placement, which fails because Water's terrain
mask is land only: no change, no sound, no charge. Dragging repeats per new tile. Body updated
(People Stuff step 2). Confidence: high.

**Q21 (from 2A). The invalid-terrain hint counter.** After the third attempt, does it reset or
keep counting? Do attempts on water reset it? Do structure placements or the Water tool reset
it?

*Answer (answered 2026-11-30, R12):*
- It keeps counting. The hint is raised again at every further matching attempt (4th, 5th, …)
  until Rizzo acts on the hint, which zeroes the count and clears the hint (`rizzo.md`, terrain
  hint). With Rizzo off nothing zeroes it, and the hint stays pending.
- Refused attempts on water neither count nor reset it, and leave the remembered tile state
  as it was. So land, water, land with the same land state counts 1, 2.
- Only a successful natural-species placement resets it to 0. Structure placements, the Water
  tool, bulldozing, netting and "not enough money" refusals do not touch it.

Body updated (Natural species step 4). Confidence: high.

**Q22 (from 2A). Edge masks after terrain edits at *x* = 0 and *x* = 127.** Do edits use the
generator's row-wrap neighbours?

*Answer (answered 2026-11-30, R12):* for the masks, yes. The NW side of a tile at *x* = 0 and
the SE side of a tile at *x* = 127 are judged against the storage-order neighbour (last tile of
the row above, first tile of the row below), and that neighbour's facing bit is updated too,
exactly as the generator would compute it. The *y* edges never wrap. The deep/land knock-on
conversion does not wrap: it targets *x* − 1 = −1 or *x* + 1 = 128, which is ignored, so the
wrapped neighbour keeps its kind. Only the edited tile and its four real neighbours are
redrawn; a wrapped neighbour's new mask shows at its next redraw. Body updated (Terrain
changes). Confidence: high.

**Q23 (from 2A). MERRYMERRY.** Does it persist across new parks in a session? Is it saved?

*Answer (answered 2026-11-30, R12):* neither. The cheat sets the Merry-Go-Round available, but
every park start reapplies the ranger-class unlocks, which make it available only from Wolf
Class up. Park > New first resets the class to Skink, and a loaded park gets its saved class, so
the card disappears again after either, unless the class is Wolf or higher. No save field holds
it. (The ranger class itself **is** saved with the park, in `STAT`, and restored on load; 2D
couldn't see it because every test save was at Skink. Pointer for `docs/formats/prk.md`.) Body
updated ("Which objects can be bought"). Confidence: high.

**Q24 (from 2A). Rating on moist ground.** Is "shifted one step drier" the rainfall classes
shifted down one bit?

*Answer (answered 2026-11-30, R12):* yes, combined with the original classes: the tolerated set
on moist ground is classes OR (classes shifted down one bit). Wet (4) gains moderate (2),
moderate gains dry (1), dry gains nothing. The same test is used for the card rating and for
weekly plant health (`plants.md` §7). Body updated. Confidence: high.

**Q25 (from 2D). Free units and saves.** A loaded park shows full prices, while within a session
the running count survives a load. Confirm.

*Answer (answered 2026-11-30, R12):* confirmed. The counts belong to the session's object
table, are cleared only when the program starts, and are neither saved nor touched by Park >
New or Open. A pending gift therefore carries over into any park opened or started later in
the same session, and is lost on restart. Body corrected here and in `clock-and-money.md`
(Gifts). Confidence: high.

**Q26 (from 2D). Moisture and loading.** Moisture survives a load; R4's earlier "since it was
last generated or loaded" implied that loading clears it. Confirm.

*Answer (answered 2026-11-30, R12):* confirmed. The terrain bytes are loaded exactly as saved,
moist bit included, and nothing clears the bit at load or ever after. The body already says so
since R5's correction ("Terrain and tile states": "Nothing ever clears it; it is saved with the
park"). Confidence: high.

**Q27 (from 2D). Colour set in saved visitor records.** Is the value seen up to 97 the colour set?
That fits 108 sets.

*Answer (answered 2026-11-30, R12):* yes. That field of a `PERS` record is the visitor's colour
set *n* (0–107, `park-rendering.md` §9), written and restored as is, so a loaded visitor keeps
its clothes. The 0–65 range in older text was R2's error, corrected by R7. The same field
exists on `CRET` records: on a structure in use it holds the colour set of the visitor using
it, which the in-use frames are drawn with. It is 0 on idle structures and on everything else.
Confidence: high for visitors, medium-high for the structure case.

# Saved parks (`*.PRK`)

The file the game writes with Park > Save… and reads with "Play a Saved Park" or Park >
Open…. Parser: `park_formats::prk`; tool: `park-tool prk <file> [--map] [--histories]`.

**How this was learned.** Only from files the game wrote: about 60 saves made with
`ref-driver` in a reference install under controlled differences (task 2D, 2026-11-30):
a fresh park saved twice in a row; the same park after one tree, a scroll of the view, one
path tile, a gazebo, the Water tool once and twice, an animal, a bird, a shrub and a flower,
the WARBUCKS cheat, bulldozing, a hidden layer, and population graph slots; saves every
10 s and every 50 s while the clock ran (weeks, year-ends, arrivals, deaths, emails); a
new park in each of the nine climates and each difficulty; a 16-character name. Pairs of
saves were diffed chunk by chunk. Confidence is given per field: **high** = confirmed by a
controlled difference and consistent in every save, **medium** = consistent but inferred
from uncontrolled runs, **low** = a guess. The real-save test
(`crates/park-formats/tests/prk_saves.rs`) checks every rule marked high against a
directory of saves named by `SIMPARK_PRK_DIR`; it is skipped without one. Saves are
game-generated data and stay out of the repository.

All integers are little-endian.

## Container

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | `MIFF` |
| 4 | u32 | form size: the **sum of the chunk body sizes** (chunk headers and the form type are not counted, so it is smaller than the file) |
| 8 | 4 | form type `PARK` |
| 12 | … | chunks, back to back to the end of the file |

Each chunk is a 4-byte ID, a `u32` body size, and the body. There is no padding.

Four-character IDs (`MIFF`, `PARK` and the chunk IDs) are stored as a little-endian `u32` of
the multi-character constant, so their bytes are **reversed** on disk: `MIFF` is the bytes
`FFIM`, `MAP ` is ` PAM`. This spec writes IDs in reading order. (high)

Chunks always come in this order; the starred ones repeat zero or more times, the others
appear exactly once (high, every save):

| ID | Body size | Contents |
|---|---|---|
| `INFO` | 116 | platform tag and version; the rest uninitialised |
| `MAP ` | 68 + *w*·*h* | map size, climate, vegetation state, ranger name, terrain |
| `STAT` | 52 | budget, money, random generator, calendar step, temperature, difficulty |
| `CRET`* | 20 | one per individual: plant, animal, structure, path tile, dead plant |
| `PERS`* | 20 | one per visitor |
| `NSPC`* | 516 | one per species with a population history |
| `EML `* | 48 | one per email in the PDA list |
| `GRAF` | 20 | the five population-graph slots |

The parser rejects a wrong magic or form type, an unknown chunk ID, chunks out of this
order or missing, wrong fixed body sizes, and a body running past the end. It ignores the
form size when reading (and keeps it for writing back).

### Uninitialised bytes

Parts of `INFO` and of the `MAP ` header are copied from memory the game never sets: they
hold pointers and leftovers from the save dialog (for example the length of the chosen
path, `C:\SIMPARK\P0.prk` → 17, appears three times). They change between two saves made
one second apart with nothing else changed. A reader must ignore them; a writer can write
zeros. The parser keeps every chunk's bytes so a file is written back unchanged. (high)

## `INFO`

| Offset | Size | Field | Confidence |
|---|---|---|---|
| 0 | 4 | tag `_WIN` (stored reversed like a chunk ID: bytes `NIW_`) | high |
| 4 | u32 | 1 in every save; probably a version | medium |
| 8 | 108 | uninitialised; `SimPark\0` at +0x60 in every save | high (that it carries no park state) |

## `MAP `

| Offset | Size | Field | Confidence |
|---|---|---|---|
| 0 | u16 | width *w* (128 in every save) | high |
| 2 | u16 | height *h* (128) | high |
| 4 | u8 | climate, see below | high |
| 5 | u8 | vegetation state: 1 green, 2 autumn, 3 winter | high |
| 6 | u16 | 0 | high |
| 8 | 6 | uninitialised | high |
| 0x0e | 18 | the ranger's name, `Ranger ` + what was typed, Windows-1252, NUL-terminated. The name screen accepts at most 9 typed characters (16 in all); the bytes after the NUL are uninitialised | high for the start and the terminator, medium for the field length |
| 0x20 | 36 | uninitialised | high |
| 68 | *w*·*h* | terrain, one byte per tile, row by row: tile (*x*, *y*) at index *y*·*w* + *x* | high |

**Climate** (location screen region → value), from one new park per region:

| Value | Region | Value | Region |
|---|---|---|---|
| 0 | Tropical | 5 | Semi-Arid |
| 1 | Subtropical | 6 | Arid |
| 2 | Maritime | 7 | Mountain |
| 3 | Continental Warm | 8 | Mediterranean |
| 4 | Continental Cool | | |

**Vegetation state.** The value R1 calls green / autumn / winter, matched against R1's
thresholds over a two-year run in Continental Warm: 1 when *T* > 90 (first half-year) or
≥ 100 (second half), 2 at 80 ≤ *T* < 100 in the second half, 3 otherwise. A new park
inherits the value from the park played before it in the same session (and so does the
temperature in `STAT`) until its first weekly update; see [Findings](#findings-for-the-behaviour-specs).
(high)

### Terrain byte

| Bits | On land (kind 1) | On water (kind 2 shallow, 4 deep) |
|---|---|---|
| 0–2 | kind: 1 land, 2 shallow, 4 deep (no other value seen) | same |
| 3 | moist | always set |
| 4 | occupied: inside a structure's footprint | edge mask bit 1 (NE, toward *y* − 1) |
| 5 | developed: under a path or inside a footprint | edge mask bit 2 (SE, toward *x* + 1) |
| 6 | 0 | edge mask bit 4 (SW, toward *y* + 1) |
| 7 | 0 | edge mask bit 8 (NW, toward *x* − 1) |

- **Edge masks** follow R2 §3 exactly, including the row wrap at *x* = 0 and *x* = 127
  (the NW neighbour of a tile at *x* = 0 is the last tile of the previous row): on deep
  water a bit is set when that neighbour isn't deep, on shallow water when it is land, and
  never toward *y* = −1 or *y* = *h*. Checked on every water tile of every save (about
  60 000); without the wrap 54 tiles of one map disagree. (high)
- **Land flags**: a path tile gets 0x20 (`01` → `21`); each tile of a 2 × 2 gazebo gets
  0x30; bulldozing the gazebo returns its tiles to `01`. Planting a tree or placing an
  animal changes no terrain byte. (high)
- **Water tool**: land `01` became shallow `fa` (moist, mask 0xF); a second use made it deep
  `fc` and its four land neighbours shallow with masks that exclude the deep side (`ba`,
  `da`, `7a`, `ea`). (high)
- **Moist land**: present on new maps (between 1.4 % and 24 % of land tiles), as R2 §13's
  generator predicts for low land. (high that the bit is stored, medium for its origin)

## `STAT`

| Offset | Size | Field | Confidence |
|---|---|---|---|
| 0x00 | u32 | Balance from last year | high |
| 0x04 | u32 | Tax Revenue | high |
| 0x08 | u32 | Park Revenue | high |
| 0x0c | u32 | Eco Awards | medium (no email money seen yet; the only budget slot left) |
| 0x10 | u32 | spent on Plants this year | high |
| 0x14 | u32 | spent on Animals this year | high |
| 0x18 | u32 | spent on People Stuff this year | high |
| 0x1c | i32 | money *M* | high |
| 0x20 | u32 | random generator state | high |
| 0x24 | u32 | calendar step *s* (R1) | high |
| 0x28 | u16 | week phase: 7 between weeks; 0 and 4 seen in saves made while a week's work was in progress | medium |
| 0x2a | u16 | temperature *T* of the last climate update, °F + 50 | high |
| 0x2c | u8 | difficulty: 0 Easy, 1 Medium, 2 Hard | high |
| 0x2d | 3 | uninitialised | high |
| 0x30 | u32 | 0 | medium |

How each was established:
- **Budget and money**: a new Medium park stores Park Revenue = 10 000 and *M* = 10 000;
  Easy 15 000, Hard 5 000. Each purchase moved *M* and exactly one spending line (an Alder
  sapling → Plants +50; a path → People Stuff +50; the Water tool → People Stuff +100; an
  Armadillo and a Blue Jay → Animals +100). WARBUCKS set *M* to 100 000 and nothing else.
  At the first year-end (*s* 47 → 52): Balance from last year = 9 200 (the money before),
  Tax 4 000, Park Revenue 10 (one visitor in the park), spending lines 0, and
  *M* = 13 210 = 9 200 + 4 000 + 10. The second year-end gave *M* = 17 220 the same way.
- **Random generator**: the only field that changed between two saves a second apart with
  the clock paused; it changes on every save. Its values are consistent with a 32-bit state.
  Whether it is R1's generator state itself (rather than, say, its last output) can't be
  told from saves. (high that it is the state field, medium that it is the raw state)
- **Step**: 17 in a new park (R1's start), 18 after the first week; it then counted weeks
  with the date on screen (step 47 = December week 3, 52 = January week 0 of year 1).
- **Temperature**: matches R1's formula at every save (Continental Warm *L* = 40,
  *H* = 130: step 18 → 107, 19 → 111, 213 → 118, 47 → 43).
- **Week phase**: 7 in almost every save. Saves made right after the date changed (when
  R1 says the next week's work is under way) held 0 and 4, and in those saves some species'
  histories already had the current week's sample and others didn't (see `NSPC`). That
  matches R1's "the save records which pass of the week is in progress"; the numbering of
  the passes is not established.

## `CRET` and `PERS`: individuals

`CRET` holds one plant, animal, structure, path tile or dead plant; `PERS` one visitor. Both
use the same 20-byte record.

| Offset | Size | Field | Confidence |
|---|---|---|---|
| 0 | u8 | state: on a path, the join mask in bits 4–7; on an animal or visitor, a motion code (1–4) in bits 4–7 or a facing (1–8) in bits 0–3, never both; 0 on plants and structures | high for paths, medium for animals |
| 1 | u8 | progress *v* across the tile (0–48, R2 §8); 24 when just placed; 0 on plants and structures | medium |
| 2 | u8 | 0 | medium |
| 3 | u8 | flags: 0x10 on everything except paths; 0x80 (with 0x10) on dead plants | high |
| 4 | u32 | visitor colour-set number (32 and 51 seen; R2 §9 says 0–65); 0 on non-visitors | medium |
| 8 | u16 | object type number (R4); 0 on visitors | high |
| 10 | u16 | *x* | high |
| 12 | u16 | *y* | high |
| 14 | u16 | age in weeks: 0 when placed, +1 per week | high |
| 16 | u16 | health; every placed individual starts at its type's max health (Alder sapling 40, Bearberry 30, Bluebell 10, Armadillo 15, Blue Jay 10, and 10 for the path and the gazebo); 0 on dead plants | high |
| 18 | u16 | 0 | medium |

- **Order**: living individuals sorted by type number (ties in no known order), then the
  dead plants. Placing a shrub, flower, mammal and bird in one session put them between the
  tree and the path in type order. (high)
- **Tile**: the path's (*x*, *y*) is the tile whose terrain byte changed. A structure's
  tile is its **anchor**, the footprint corner with the smallest *x* and the largest *y*: a
  2 × 2 gazebo at (42, 110) covered *x* 42–43, *y* 109–110, as R4 says. (high)
- **Path joins**: a row of seven path tiles stored 0x20, 0xa0 × 5, 0x80: +2 (toward
  *x* + 1) at the west end, +8 (toward *x* − 1) at the east end, both in between. This is
  R4's join number *j* in the high nibble. (high)
- **Animals**: bits 4–7 took the values 1–4 and bits 0–3 the values 2, 5, 7. That fits
  R2 §8: a walking creature moves along one of four directions, a standing or turning one
  has a facing 1–8. Which code is which direction was not established. (low for the mapping)
- **What is not here**: the free-unit counts of gift emails, the ranger class, the arrival
  queue, the hint counter, the layer visibility mask and the view origin (see
  [Not stored](#not-stored)).

## `NSPC`: species records

One per species that has been in the park this session's park, including species that have
left or died out; sorted by type number. Paths and structures have none. (high)

| Offset | Size | Field | Confidence |
|---|---|---|---|
| 0x00 | u32 | type number | high |
| 0x04 | 12 | 0 | medium |
| 0x10 | u32 | unknown; 0 on plants, small single-precision floats on animals (0.03, 2.0, 7.0, 8.0, …), changing weekly | low |
| 0x14 | u32 | unknown, same kind of values | low |
| 0x18 | 10 | 0 | medium |
| 0x22 | u16 | unknown; 0 on plants, 2–12 on some animals | low |
| 0x24 | u16 | 0 | medium |
| 0x26 | u16 | equal to +0x22 in every save | low |
| 0x28 | u16 | flags: 0x60 (American Elm), 0xd0 (Bearberry), 0xe0 (Bluebell) on plants; 0x88 or 0x8c on animals | low |
| 0x2a | 12 | 0 | medium |
| 0x36 | 5 rings | population histories, below | high for ring 0, medium for the others |
| 0x19e | u32 | weeks counter (see below) | medium |
| 0x1a2 | 5 × (u32, u32) | per ring: capacity, position | high |
| 0x1ca | 58 | 0 | medium |

**Population histories.** Five rings of `u16` counts, back to back from 0x36:

| Ring | Offset | Capacity | One sample every | Spans |
|---|---|---|---|---|
| 0 | 0x36 | 50 | week | ≈ 1 year |
| 1 | 0x9a | 40 | 5 weeks | ≈ 4 years |
| 2 | 0xea | 25 | 10 weeks | ≈ 5 years |
| 3 | 0x11c | 40 | 50 weeks | ≈ 42 years |
| 4 | 0x16c | 25 | 100 weeks | ≈ 52 years |

- A sample is the number of living individuals of the species when the weekly pass reaches
  it (planting seven elms gave 7s; a shrub that died gave 1s then 0s). (high)
- The **position** of ring *k* is (samples taken) mod capacity; the newest sample is at
  the position (ring 0 in a fresh park: position 3 after the third week, the newest count
  at slot 3). (high for ring 0)
- The periods come from a 196-week park: positions 46, 39, 19, 3, 1 = 196 mod 50, ⌊196/5⌋,
  ⌊196/10⌋, ⌊196/50⌋, ⌊196/100⌋. (medium: one park; the graph's 1/5/10/50/100-year choices
  presumably read these rings, but which ring serves which choice was not checked)
- Every record carries the same counters. In a save made while the weekly pass is running,
  species already visited have counters one ahead of the rest. (high)
- **Weeks counter (+0x19e)**: in a session's first park it equals ring 0's sample count
  (weeks since the park started). After Park > New it keeps counting from the previous
  parks while the ring positions start again, so it is not a reliable age of the park.
  (medium)

## `EML `: emails

One per message in the PDA's email list, oldest first.

| Offset | Size | Field | Confidence |
|---|---|---|---|
| 0x00 | u32 | message: the resource ID in `COMPUTER.SPD` type 7 (16000 + entry index) | high |
| 0x04 | 3 × u32 | 0 in every save (unread, unanswered messages only); presumably the read and answer state | low |
| 0x10 | 32 | date shown in the list, `May. '00` style (R1), Windows-1252, NUL-terminated, zero-padded | high |

Seen: entry 93 dated the first month in every new park, entries 92, 2 and 4 (gazebo
rentals) arriving later. The tour's save holds 93 and 101.

## `GRAF`: population graph slots

| Offset | Size | Field | Confidence |
|---|---|---|---|
| 0 | 5 × u32 | the species in graph slots "Species 1" … "Species 5" (type number; 0 = none) | high |

Choosing Bearberry and Blue Jay for slots 1 and 2 stored 58 and 130. The number of years
selected (1/5/10/50/100) is not stored.

## Not stored

Changing these and saving changed no byte except the uninitialised ones and the random
state:

- **The view origin.** Scrolling the view two steps changed nothing. (high) How the game
  places the view on load is not established here.
- **The layer visibility mask.** Hiding the Shrubs layer changed nothing. (high)
- **The pause state.** Saves made paused and running differ only in the fields the clock
  moves. (medium; interface.md says a loaded park runs unpaused)

Not found in any field, and not testable with these saves (each would need its event to
happen): free-unit counts from gift emails, the ranger class, the arrival queue, the hint
counter, the MERRYMERRY cheat state, the cold level, insect and fish pools, active
disasters. A park that holds any of these may add chunks or use fields marked unknown.

## Importing a park (M8)

What a loader needs, in order:
1. `MAP `: the size, climate, vegetation state and name; terrain bytes as stored (kind,
   moist, edge masks, land flags). Recomputing the masks gives the same values.
2. `STAT`: money, the seven budget lines, step, temperature, difficulty; the generator
   state if the port wants it (the port's own generator is a different sequence, R1 Q4).
3. `CRET`: for each record, the object type, tile, age and health; the path join mask;
   dead plants by flag 0x80. Recompute footprints from the object table and the anchor.
   Animal motion and progress can be reset to standing at the tile centre.
4. `PERS`: visitors (type 0) with their colour set.
5. `NSPC`: population histories for the graphs (optional).
6. `EML `, `GRAF`: the email list and graph slots.

The cold level and the weekly pass position should be recomputed or restarted, as R1
describes for loading.

## Findings for the behaviour specs

- **R2 §3 terrain byte: confirmed.** Kind in bits 0–2 (1, 2, 4), bit 3 moist, edge mask in
  bits 4–7 on water with R2's exact rule including the row wrap. On land the high bits are
  R4's occupied (0x10) and developed (0x20) states.
- **R2 §11, view origin: not saved.**
- **R1, what a save stores: partly confirmed.** The generator state (+0x20 of `STAT`) and a
  week-progress field (+0x28) are saved, and a mid-week save shows some species already
  sampled for the week, as R1 Q3 says.
- **R1, new park resets: contradicted.** R1 says "a new park starts as green until the
  first climate update". After Park > New in a session whose previous park was in
  December, the new park's saved vegetation state was 3 (winter) and its trees were drawn
  bare in May until the first week; the saved temperature was also the previous park's.
  The vegetation and temperature are not reset by Park > New.
- **R4 moist**: filling and loading were not tested; see open questions.

## Open questions

- The three `EML ` status words: read, accepted, declined?
- `NSPC` +0x10, +0x14, +0x22, +0x26, +0x28.
- The animal motion codes and facings, against R2 §8 and the animation definitions.
- The week phase numbering.
- Whether bulldozing filled water leaves the moist bit, and whether loading clears it (R4).
- Where the view is placed on load.

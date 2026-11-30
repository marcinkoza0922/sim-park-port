# Object table (`SIMPARK.SPD` type 3)

One binary record per **object type**: every plant, animal, piece of "people stuff" and special
thing (fire, garbage, kudzu, …). The table is the only group of type 3 in `SIMPARK.SPD`:
group ID 1, 207 entries, 9,498 bytes, no empty slots. Entry *i* (0-based) is the record of
**type number** *N* = *i* + 1.

The layout below comes from a survey of all 207 records. Field **meanings** come from the
reviewed behaviour spec [`objects.md`](../research/behaviour/objects.md) (R4), which is the
authority on them; the survey was done first, independently, and then compared with it
([below](#comparison-with-the-behaviour-spec)). Parser: `park_formats::object_table`; tool:
`park-tool objects [--id N] [--csv]`.

## Record layout

All integers little-endian. Records have different lengths: a variable-length name, then a
**body** whose length depends on the category. Offsets marked +*k* are from the start of the
body (5 + name length).

### Header

| Offset | Size | Field | Observed |
|---|---|---|---|
| 0 | u16 | type number *N* | always the slot index + 1 |
| 2 | u16 | special kind | 0 on 188 records; 1–11 on the 19 specials ([table](#special-kinds)) |
| 4 | u8 | name length *n* | 3–20 |
| 5 | *n* | name | Windows-1252 (all ASCII), no terminator |

### Common block (all records), +0 to +9

| Offset | Size | Field | Observed |
|---|---|---|---|
| +0 | u8 | category: one bit of 0x01–0x40, plus 0x80 "flies" | 0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x90, 0xA0 |
| +1 | u8 | terrain mask: bit 0 land, bit 1 shallow water, bit 2 deep water | 1, 2, 3, 4, 6, 7 |
| +2 | u16 | price, dollars | 0, 15, 25, 40, 50, 100, 200 |
| +4 | u16 | lifespan, weeks | 2–31,200 |
| +6 | u8 | vigor | 0–255 |
| +7 | u8 | unused | always 0 |
| +8 | u8 | appetite | 0–20 |
| +9 | u8 | max health | 1–255 |

### Category and body length

The low seven bits of +0 hold exactly one category bit, and that bit decides what follows:

| Category bit | Category | Records | Extension after +9 | Body length |
|---|---|---|---|---|
| 0x01 | Trees (all growth stages) | 60 | natural + tree | 38 |
| 0x02 | Shrubs | 19 | natural | 29 |
| 0x04 | Grasses and Flowers (also Charred Ground, Kudzu, UberGarbage) | 28 | natural | 29 |
| 0x08 | People Stuff and other structures | 25 | structure | 15, or 16 on three records |
| 0x10 | Mammals (Bat: 0x90) | 29 | natural + animal | 33 |
| 0x20 | Birds (flying birds: 0xA0) | 28 | natural + animal | 33 |
| 0x40 | Reptiles and Amphibians (also the jumping fish) | 18 | natural + animal | 33 |

Bit 0x80 is set on the Bat and 23 birds; it is clear on Grouse, Roadrunner and the three
water-bird forms.

### Natural extension (plants and animals), +10 to +28

| Offset | Size | Field | Observed |
|---|---|---|---|
| +10 | u16 | breeding months: bit *m* = month *m* (0 = January) | bits 0–11 only |
| +12 | u8 | alternate breeding (non-zero = every second individual breeds) | 0, 1 |
| +13 | u8 | brood size | 0–6 |
| +14 | u32 | offspring type number, or 0 | 0 or 1–200 |
| +18 | u32 | food groups (bit set, [below](#food-groups)) | bits 0–14 |
| +22 | u8 | cold limit, °F + 50 | 0–110 |
| +23 | u8 | rainfall classes: bit 0 dry, bit 1 moderate, bit 2 wet | 1–7 |
| +24 | u8 | disturbance | 1, 2, 4 |
| +25 | u32 | attracts: type number, or 0 | 0 or 93–172 |

### Animal extension, +29 to +32

| Offset | Size | Field | Observed |
|---|---|---|---|
| +29 | u32 | diet: food groups eaten, plus bit 15 insects and bit 16 fish | bits 0–16 |

### Tree extension, +29 to +37

| Offset | Size | Field | Observed |
|---|---|---|---|
| +29 | u32 | growth age, weeks (0 on the final stage) | 0, 96–300 |
| +33 | u32 | next stage type number (0 on the final stage) | 0 or 2–170 |
| +37 | u8 | unused | always 0 |

Growth age and next stage are zero on exactly the same 20 records: the mature stages.

### Structure extension (category 0x08), +10 to +14 or +15

| Offset | Size | Field | Observed |
|---|---|---|---|
| +10 | u8 | footprint side *s* in tiles; 0 means 1 | 0, 2, 3, 4, 5 |
| +11 | u8 | visitor draw | 0, 1 |
| +12 | s8 | entrance dx | −1 to 3 |
| +13 | s8 | entrance dy | −2 to 1 |
| +14 | u8 | unused | always 0 |
| +15 | u8 | unused, present only on Gazebo, Fountain and Fire Hydrant | 1 |

### Parser rules

The parser rejects: a record shorter than its header or name; a category byte whose low seven
bits are not exactly one category bit; a body length that doesn't match the category; an empty
slot; a slot holding a type number other than its index + 1. Type-number fields (offspring,
attracts, next stage) are kept as stored: like the game, a number with no record is simply
unresolved (`ObjectTable::resolve` returns `None`); in the shipped data every non-zero one
resolves.

## Special kinds

| Kind | Records |
|---|---|
| 1 | 173 Dirt Path |
| 2 | 189 Garbage Dump |
| 3 | 190–192 Fire (ground, shrub, tree) |
| 4 | 194 Kudzo (ground), 195 Kudzu (shrub) (the misspelling is in the data) |
| 5 | 196 Alien Tile |
| 6 | 197–200 Mallard, Loon, Swan, Snp Turtle (water) |
| 7 | 175 Water |
| 8 | 188 Garbage |
| 9 | 203 Ranger Award, 204 Rizzo Award |
| 10 | 205 UberGarbage (hidden) |
| 11 | 206, 207 Fish B, Fish A (jumping) |

## Food groups

Bits of +18 (what a type is, as food) and of the animal +29 (what it eats) share one
numbering; the data has no names for them. The survey found the pattern on its own: predators'
diets hold exactly the bits their prey carry (Bobcat eats bits 1, 9, 11, the bits of birds,
reptiles and small mammals), and bits 15 and 16 appear only in diets, of insect eaters (bats,
robins, frogs) and fish eaters (heron, egret, pelican, otter, bullfrog). Labels used in the
code (`food_group::*`) follow `objects.md`: 0 berries, 1 birds, 2 browsing deer, 3 fruit,
4 foliage, 5 large mammals, 6 tree, 7 medium mammals, 8 nuts, 9 reptiles and amphibians,
10 seeds and cones, 11 small mammals, 12 water plants, 13 leaves and bark, 14 garbage,
15 insects, 16 fish.

## Cross-references (checked against the data)

Other resources are keyed by the type number *N*; none of them is named in the record.
`tests/object_table_game_data.rs` checks the starred rows on every run.

| Resource | ID | Present for |
|---|---|---|
| sprite, normal image | 5000 + *N* | 1–196, 201–204 (entry 0 of group 5000, ID 5000, is filled too) |
| sprite, dead / autumn / winter images | 4000 / 6000 / 7000 + *N* | evergreens and some plants have 4000, deciduous trees and most plants 6000 and 7000 |
| \* sprite, card picture | 8000 + *N* | exactly the ordinary natural types with a non-zero price (mature trees, shrubs, flowers, animals), plus 173–187 and 201–204; not Garbage (price 100) nor the water forms (price 50) |
| animation definition (type 1) | 30000 + 50 · *N* | 101–172 except the Sycamore stages, 173, 177–182, 184, 186, 187, 190–192, 197–200, 202, 206, 207; 30000 has no record. `Building` definitions are exactly the people-stuff ones; the others say `Animal` (fire included) |
| sound (`SOUNDZ.SPD` type 5) | 21000 + *N* | 45 animals in 102–156 |
| \* encyclopedia page (`COMPUTER.SPD` type 6) | 13000 + *N* | exactly the types with a card picture outside People Stuff (132 pages) |
| field-guide pictures (`COMPUTER.SPD` type 0) | 10000 + *N*, 12000 + *N* | the same 132 types |

Further checks the data supports:

- **Names**: 129 of the 132 encyclopedia titles equal the record name; the others are longer
  spellings: Juniper / "Rocky Mountain Juniper", Saguaro / "Saguaro Cactus", Spirea / "Spiraea".
- \* **Footprint**: the width of each structure's 5000 + *N* image is 80 px (one tile) times
  the footprint side: Swingset, Gazebo, Slide, Outhouse 160 (*s* = 2), Tent 242 (3),
  Merry-Go-Round 320 (4), Garbage Dump 400 (5), all others ≤ 80 (stored 0).
- \* **Entrance**: +12/+13 equal the `EntryTile` line of the type's animation definition
  wherever it has one (Slide 1,−2; Hot Dog Stand −1,0; Merry-Go-Round −1,−2; Tent 3,−1; …);
  Gazebo has none and stores 0,0.
- \* **Growth chains**: each mature tree's offspring is its sapling, and sapling → pole → mature
  through next stage (American Elm 3: offspring 1 Am Elm (sap) → 2 Am Elm (pole) → 3).
- **Water forms**: the offspring of Mallard Duck, Loon, Swan and Snapping Turtle is their
  water form (197–200), and the water forms' offspring is the land form.
- **Attracts**: e.g. the American Elm's 127 is the Tree Squirrel, the Mouse's 146 the Owl.
- \* **Gift IDs** in [`clock-and-money.md`](../research/behaviour/clock-and-money.md):
  48 Ponderosa Pine, 115 Moose, 6 Quaking Aspen, 39 Red Maple, 96 Shooting Star, 95 Sedge.
- **Lifespan** reads as plausible weeks: Mouse 104 (2 years), Black Bear 1,560 (30), White Oak
  31,200 (600).

## Comparison with the behaviour spec

The offsets, sizes and record shapes found by the survey agree with `objects.md` everywhere.
Points where the two differ in detail:

1. **+6/+7 and +10/+11.** The survey could not tell a u16 at +6 from a u8 at +6 plus an unused
   byte (+7 is always 0), nor a u16 at +10 from two bytes (+11 never exceeds 0x08). The parser
   follows `objects.md` (vigor u8, unused u8; breeding months u16): the values are the same
   either way.
2. **Which extension follows.** `objects.md` tests category bits ("any of bits 4–6" means an
   animal); the parser requires exactly one category bit and rejects anything else. Same
   result on the shipped data, stricter on other input.
3. **Alternate breeding** (+12): `objects.md` says plants have 1 except a few tree stages. The
   data also has 0 on the four grass-category specials (Charred Ground, both Kudzu,
   UberGarbage).
4. **Image 5000.** Entry 0 of sprite group 5000 is filled, a 5000 + *N* image for *N* = 0,
   which `objects.md` doesn't mention (it lists 1–196 and 201–204). Possibly the visitor's
   (category 0, type 0); unconfirmed.

## Open questions

- **Card frame colour.** `interface.md` says the card frame (3100 green, 3101 cyan, 3102
  blue) is chosen by "a kind field in the object record, values 8, 16 and anything else". No
  record field matches: the special kind never takes the value 16, and the category byte
  (8 = people stuff, 16 = mammals) would make every bird, reptile and plant card blue.
  `objects.md` gives every natural type a three-level climate rating shown on its card, which
  fits three frames better; the 8 and 16 may be rating codes computed at run time rather than
  a stored field. For R3/R4 to settle.
- **Kind 7.** `interface.md` says People Stuff "of kind 7 modify the ground (paths and
  similar)". In the data only Water has kind 7; Dirt Path is kind 1. `objects.md` agrees with
  the data (kind 7 is the water tool, paths are footprint-1 structures).
- The trailing byte (+15) on Gazebo, Fountain and Fire Hydrant: `objects.md` says it is never
  read. Why only these three carry it is unknown (an authoring artefact, most likely).

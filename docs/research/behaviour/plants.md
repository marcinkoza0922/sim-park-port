# Plants: behaviour spec

> Provenance: research task R5; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); data
> `SIMPARK.SPD` (object table) and `COMPUTER.SPD` (email texts) from the player's copy;
> 2026-11-30.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: pending.

## Summary

Plants are the individuals of the three plant categories of the object table: **trees** (three
growth stages per species), **shrubs**, and **grasses and flowers** (which also hold Charred
Ground, the two Kudzu types and the hidden UberGarbage). Each week every live plant takes a
health update driven by the climate's temperature and rainfall, the tile's moisture, nearby
development and, for trees, nearby mature trees; trees may then grow into their next stage;
in the first week of each month plants seed offspring onto nearby tiles; every plant ages and
may die of old age. A plant at health 0 dies at once and, if its type has a dead or winter
image, stays on its tile as a **dead plant** that may later revive or rot away. Kudzu takes no
health update: it spreads by taking over neighbouring shrubs and flowers.

This spec builds on [`objects.md`](objects.md) (R4), which defines the object-table fields and
already states most weekly rules; where R4 is right this spec refers to it and adds only what
R4 leaves open. The weekly order of passes is in [`clock-and-money.md`](clock-and-money.md)
(R1); how plants look (seasonal and dead images) is in [`park-rendering.md`](park-rendering.md)
(R2).

Terms (as in R4): *N* type number; **health** *h*, 0…*h*<sub>max</sub>; **age** in weeks;
*v* vigor; *c* cold limit and *T* current temperature, both in °F + 50; *R* the park's rainfall
class (1 dry, 2 moderate, 4 wet); `rand(n)` a uniform integer 0…*n*−1 from the game's shared
generator. A **fixed object** is the one plant or structure a tile can hold (animals don't
count). A plant **type** is one record of the object table; a growth stage is its own type.

## Data it reads

| What | Where | Use |
|---|---|---|
| Category, special kind, terrain mask, lifespan, vigor, max health, breeding months, alternate breeding, brood size, offspring type, food groups, cold limit, rainfall classes, disturbance | object table, `SIMPARK.SPD` type 3 group 1 (fields as in `objects.md` / `docs/formats/object-table.md`) | every rule below |
| Growth age, next stage | tree extension of the same record | growth (pass B) and "mature stage" (next stage 0) |
| Whether a dead image (4000 + *N*) or winter image (7000 + *N*) exists | `SIMPARK.SPD` type 0, checked once at load (R4) | whether a dead plant is kept |
| Current temperature *T*, rainfall class *R* | climate update at the start of each week (R1; climate table in R4) | health |
| Tile level (land, shallow, deep), moist, developed land, occupied land | park map (R4 "Terrain and tile states"; R2 section 13 for generated maps) | health, seeding, kudzu |
| The tile's fixed object, alive or dead | park map | crowding, seeding, kudzu |
| Current month | step counter (R1): month = ⌊(*s* mod 48) / 4⌋, 0 = January | breeding season |

Nothing about plants comes from an INI key. All constants below are hard-coded unless a data
location is given.

### Which types are plants

| Category | Types | Notes |
|---|---|---|
| Trees (bit 0) | 1–57 and the Sycamore stages 133, 138, 170: 20 species × sapling, pole, mature | the **mature** stage is the one with next stage 0 |
| Shrubs (bit 1) | 58–76 | all on land |
| Grasses and Flowers (bit 2) | 77–100; also Charred Ground (193), Kudzo (ground) (194), Kudzu (shrub) (195), UberGarbage (hidden) (205) | water plants: Cattail 79 and Sedge 95 (shallow), Water Hyacinth 88 and Water Lily 91 (deep) |

The specials in the grasses category take the ordinary grasses rules unless stated: Kudzu
(special kind 4) replaces the health update by spreading; Charred Ground (vigor 0, max health
3, all rainfall classes) never changes health in practice; UberGarbage (vigor 255) never loses
health in any climate. (confidence: high)

## Behaviour

### 1. Where plants sit in the week

In R1's order of events. Each pass draws the species one at a time in random order, as in
`clock-and-money.md` Q4 "Pass order", and checks whether a species has a live individual
**when it is drawn**, not when the pass starts: a species emptied earlier in the pass is
skipped, and one that gained its first individual earlier in the same pass is visited.
Within one type, individuals are visited in the order they joined the type (placement,
birth, arrival, growth or revival), and individuals that join during a pass are reached by
the same pass.

(corrected 2026-11-30, cross-check with R12) The skip applies to passes A–D only. The **final
pass** (step 5) visits **every** object type, empty ones included, one per work unit, in the
same random order. Two further details of the skip: the first species drawn in each of passes
A–D is visited without the check, so an empty first pick costs a unit and its visit does
nothing; and pass B skips non-tree types the same way, apart from that first pick. This
matches R1's work-unit count (one unit per record in the final pass).

| R1 step | What happens to plants | Section |
|---|---|---|
| 2. Climate update | *T* and the vegetation state for this week | R1 |
| 3. Pass A | health update of every live plant; kudzu spreads | 2, 8 |
| 3. Pass B | **tree types only**: growth to the next stage. Shrubs, grasses and animals are not visited | 3 |
| 3. Pass C (first week of a month) | reproduction: seeding | 4 |
| 3. Pass D | aging and old-age death | 5 |
| 4. First park-wide update | dead plants revive or are removed (after the visitors' litter, R7) | 6 |
| 4. Second park-wide update | one arrival (R4), the jumping fish, the food census | 10 |
| 5. Final pass | population history for the PDA graphs; decay of the cause tallies | 11 |

(confidence: high)

### 2. Health (pass A)

The rules of R4 (`objects.md`, "Health (weekly)") are exact for trees and for shrubs, grasses
and flowers; they are not restated here. Precisions:

- **Cold** happens exactly when *T* < *c*. The cold stress is
  *k* = min(1, (*c* − *T*) / 16), and R4's test "*k* > 0.01" is equivalent to *T* < *c*
  because both are whole numbers, so the smallest positive *k* is 1/16. The loss
  ⌊*v* · *k*⌋ is exact (no rounding beyond the floor). So a plant feels cold only while the
  week's temperature is below its cold limit, losing ⌊*v* · (*c* − *T*) / 16⌋, capped at *v*
  once the gap reaches 16 °F.
- **Each step is clamped**: every gain or loss is applied on its own and health is clamped to
  0…*h*<sub>max</sub> after each, in the order R4 lists. A plant at full health therefore gets
  nothing from the "gain *v*" step before a loss in the same week.
- **Death is immediate**: if health is 0 when the individual's update ends, it dies right
  away (section 5), in the same pass.
- **Trees** have no "weak" case: the climate step (gain *v*, or the cold loss), then
  disturbance, then water and spacing always run.
- **Shrubs, grasses and flowers** in the weak case (health < ⌊*h*<sub>max</sub>/4⌋) only lose
  ⌊*v*/2⌋ and never recover by themselves: a weak shrub or flower dies within a few weeks
  unless revived later as a dead plant. Thresholds in the data: below 5 for *h*<sub>max</sub> 20,
  below 2 for *h*<sub>max</sub> 10, below 7 for *h*<sub>max</sub> 30.
- **Rainfall** is tolerated as R4 says; with moisture this works out as in
  [section 7](#7-moisture).
- **Spacing** (trees): the 5 × 5 square is clipped at the map edge. The neighbour must be a
  live tree whose type is a mature stage (next stage 0), of any species, on any of the other
  24 tiles. One such neighbour is enough and more don't add: the loss is *v* or 2*v* with
  even odds, once per week. Saplings and poles suffer from mature neighbours too, but do not
  cause the loss themselves; dead trees never do. The spacing check runs only when the
  rainfall is tolerated (a tree failing the rainfall test takes that loss instead).
- **Kudzu** (special kind 4) skips the whole update (section 8).
- **Disturbance never applies to a plant.** A tile is developed only while a path or structure
  stands on it, and that object is then the tile's fixed object, so no plant is ever on
  developed land. (corrected 2026-11-30, cross-check with R13; question 2)
- Only live plants take part; dead plants are not updated.

Net effect per week, for orientation (warm enough, tolerated rainfall, not on developed land,
below full health): +*v*. A tree beside a mature tree: 0 or −*v*. A plant whose rainfall is
not tolerated: between 0 and −*v* (+*v*, then −*v*…−2*v*); a tree in that case also gets the
cold loss instead of +*v* in cold weeks. (confidence: high)

Plants also lose health when **eaten** by animals (R4 "Feeding"; local grazing is R6's
subject): the amount eaten comes off the plant's health, and a plant eaten to 0 dies at once
as in section 5. Dead plants are never eaten. (confidence: high for the effect on the plant)

### 3. Growth (pass B, trees only)

R4's rule ("Growth (trees)") is exact: a stage with a next stage becomes the next stage when
age ≥ growth age, health > *h*<sub>max</sub> − ⌊*h*<sub>max</sub>/4⌋ (of the current stage), and a
1-in-6 chance succeeds; it keeps its tile and age and its health becomes the new stage's
*h*<sub>max</sub>. Precisions:

- Pass B visits only tree types with at least one live individual; mature types do nothing.
- Growing is not an arrival: it does not queue the type's *attracts* species (R4
  "Attraction and arrivals").
- A tree can grow twice in one week if its new stage's type is drawn later in the same pass
  (presence is checked when drawn, section 1) and it is already old enough for that stage too (possible only for a sapling that stayed a
  sapling past the pole's growth age). (confidence: medium-high)

Growth ages in the data: sapling → pole 96–144 weeks (Sycamore 110), pole → mature 192–300
weeks. (confidence: high, read from the data)

### 4. Seeding (pass C, first week of each month)

R4's "Reproduction" rules are exact for plants. Restated where plants need more detail:

**Who seeds.** Every plant type with brood size *b* > 0. In the shipped data that is every
shrub and flower (*b* 3–6), every **pole** and every **mature** tree (*b* 2–4, offspring = the
species' sapling); **no sapling** (all have *b* = 0), and none of Charred Ground, Kudzu or
UberGarbage. (confidence: high)

**Per individual** (only the 1st, 3rd, 5th, … live individual of the type in visiting order
when *alternate breeding* is set, which it is for all plants except Juniper pole and mature
and Magnolia mature; the skipped individuals make no roll and use no random draws):

1. Season roll: if the current month's bit is set in *breeding months*, success with chance
   7/8, else 1/88. The roll is made for every visited individual, before the other checks.
2. Age ≥ 24 weeks and health ≥ ⌊*h*<sub>max</sub>/4⌋.
3. Number of seeds *n* = rand(2*b* + 1), so 0…2*b*, mean *b*. (No food check for plants.)
4. For each seed: *x* = *x*<sub>parent</sub> + rand(2*r* + 1) − *r*, then
   *y* = *y*<sub>parent</sub> + rand(2*r* + 1) − *r*, with radius *r* = 5 for trees, 7 for
   shrubs, 3 for grasses and flowers (by the parent's category). A seed whose tile is off the
   map is lost (it still counts toward *n*).
5. The tile must accept the offspring type: its level is in the offspring's terrain mask and
   it is not occupied land.
6. The tile's fixed object, if any, decides:
   - none: the seed grows;
   - Charred Ground (193), alive or dead: it is removed and the seed grows;
   - any live object (plant, kudzu, path, bridge, structure): the seed is lost;
   - a dead shrub or flower: removed, the seed grows;
   - a dead tree whose own offspring type is 0 (every sapling except Cherry, Palm, Ponderosa
     and Sycamore saplings): removed, the seed grows;
   - any other dead tree (poles, mature trees and those four saplings): the seed is lost.
7. The new individual is the **offspring type** (the same type for shrubs and flowers, the
   sapling for trees) at full health and age 0. It counts as an arrival for R4's attraction
   queue. The check on *h*<sub>max</sub> is on the **offspring** type, not the parent: if
   the offspring type's *h*<sub>max</sub> ≤ 1 the new individual is not added (a dead plant
   it was replacing is already gone). No plant offspring type has *h*<sub>max</sub> ≤ 1 in the
   shipped data, so this never happens to plants.

A plant's seeds can land on its own tile (then lost, the parent is there) and on water only if
the offspring may stand there (the water plants). Seeds of shrubs and flowers added during the
pass are visited later in the same pass; being age 0 they only use up a season roll (and, with
alternate breeding, shift which later individuals are skipped). (confidence: high)

### 5. Aging, old age and death

**Aging (pass D)** is R4's rule: every live plant's age goes up by 1 each week; once
age > lifespan, a 1-in-6 chance each week kills it (its health is set to 0). Dead plants do
not age. Kudzu, Charred Ground and UberGarbage age like any plant. (confidence: high)

**Death.** When a plant's health reaches 0 (health update, being eaten, old age) it dies at
once:

- if its type has a dead image (4000 + *N*) or a winter image (7000 + *N*), it becomes a
  **dead plant** on the same tile (drawn per R2);
- otherwise it is removed. In the data this removes Charred Ground, both Kudzu types and
  UberGarbage; every ordinary tree stage, shrub and flower has one of the two images.

A dead plant:

- no longer counts in its type's population (census, PDA, seeding, arrivals of that type);
- takes no health update, does not grow, age, seed, crowd trees or get eaten;
- still blocks player planting, arrivals, and seeds (except as listed in section 4);
- can be bulldozed (R4), overgrown by kudzu (shrubs and flowers only, section 8), or replaced
  by visitors' litter (R7);
- keeps its food mark on the tile (section 10).

(confidence: high)

### 6. Dead plants: revival and removal (first park-wide update)

Each week, every dead plant in turn:

1. **Revives** with chance 2 / (6 · *h*<sub>max</sub> + 1), *h*<sub>max</sub> of its own type. It
   becomes live again on its tile with health ⌊*h*<sub>max</sub>/2⌋ and **age 0**, rejoins its
   type's population, and is not counted as an arrival.
2. Otherwise, unless it is a tree stage that has a next stage (sapling or pole), it is
   **removed** with chance 1/100.

So dead saplings and poles never rot: they stay until revived, bulldozed, overgrown or
littered over. For other dead plants the weekly chance of leaving the dead state is
*p* + (1 − *p*)/100 with *p* = 2 / (6*h*<sub>max</sub> + 1):

| *h*<sub>max</sub> | Typical types | Mean weeks as a dead plant | Chance it revives rather than rots |
|---|---|---|---|
| 10 | most flowers and grasses | 23.6 | 77 % |
| 20 | most shrubs | 37.9 | 63 % |
| 30 | water plants, some shrubs | 47.8 | 53 % |
| 175 | e.g. White Oak, Quaking Aspen | 84.1 | 16 % |
| 250 | e.g. American Elm, White Fir | 88.3 | 12 % |
| 40 / 100 (sapling / pole, no removal) | e.g. American Elm (sapling *h*<sub>max</sub> is 10–50 in the data, pole 70–100) | 120.5 / 300.5 (until revival) | 100 % |

Because revival resets the age, a plant that dies of old age and revives gets a full new
lifespan. A revived plant faces the same conditions that killed it; one killed by cold in
winter will usually die again. (confidence: high)

### 7. Moisture

A tile is **moist** (R4 "Terrain and tile states", corrected by this task) when it is water,
when it is low-lying land of a generated map, or when it has been water at any time since the
map was generated:

- **New maps start moist** near water: R2's random-terrain classification gives every land
  tile with height below 110 the moist bit (R2 calls it the soil bit); shallow and deep tiles
  always have it. Land at height 110 or more starts dry. Since land starts at height 75 and
  water lies below 75, moist land forms a band around lakes and in low valleys, not a fixed
  distance from water.
- Making a tile water (the Water tool, and the deep-water rule's knock-on changes to
  neighbours, R4 "Terrain changes") sets the bit; making water into land (bulldozer) keeps
  it. No disaster changes terrain levels. Nothing clears it. It is saved and loaded with the park.

**Rainfall with moisture.** A plant tolerates the rainfall if its rainfall classes contain
*R*, or if it stands on a moist tile and its classes moved one step drier (wet → moderate,
moderate → dry) contain *R*. By climate:

| Park's rainfall (climates) | Tolerated on dry land | Tolerated on moist land |
|---|---|---|
| wet (Tropical, Subtropical, Maritime) | wet-tolerant plants | the same (moisture doesn't help) |
| moderate (Continental Warm and Cool, Semi-Arid, Mountain, Mediterranean) | moderate-tolerant | moderate- or wet-tolerant |
| dry (Arid) | dry-tolerant | dry- or moderate-tolerant |

The card's climate rating (R4 "Climate suitability") uses the same moist variant. Water plants
always stand on moist tiles. (confidence: high)

### 8. Kudzu

Kudzu is two types: **Kudzo (ground)** (194) and **Kudzu (shrub)** (195), special kind 4,
grasses category, max health 10, lifespan 5,200 weeks, brood 0.

**Spread (in pass A, instead of the health update).** For each live kudzu individual each
week:

1. With chance 1/3, and only if its age ≥ 3 weeks, it makes *m* = rand(4) attempts (0–3).
2. Each attempt picks a tile at offsets (rand(5) − 2, rand(5) − 2) from the kudzu, *x* first:
   a 5 × 5 square including its own tile. Tiles off the map are skipped.
3. The attempt succeeds only if the tile is **land** and its fixed object is a **shrub or a
   grass/flower**, alive **or dead**, that is not kudzu and not Charred Ground. Trees of any
   stage, water plants (on water), structures, paths and empty tiles are never taken.
4. On success the object is removed and replaced by a new kudzu at full health and age 0:
   Kudzo (ground) if the victim was in the grasses and flowers category, Kudzu (shrub) if it
   was a shrub.

So each kudzu makes on average 0.5 attempts a week once three weeks old. Kudzu takes no
health changes from climate, rainfall or crowding, never seeds, and is not stopped by
season. It ends only by bulldozing, by old age (after 5,200 weeks), by terrain changes,
by litter, by fire, or (Kudzo (ground) only, which carries the foliage food group) by being
eaten. Fire treats kudzu like any other land plant: it can catch fire and burn down to
Charred Ground (confidence: medium; fire spreading belongs to a disaster spec).

**Start (the Kudzu disaster).** Either the Disasters menu's Kudzu item (`interface.md`) or a
random disaster roll starts it:

1. Species are tried in random order until one is found in the shrubs or grasses categories
   with at least one live individual and which is not kudzu and not Charred Ground (water
   plants and UberGarbage qualify).
2. A random live individual of that type is converted as in step 4 above, if its tile is land.
3. Sound 4003 plays, even if the chosen individual stood on water and so nothing was
   converted, and the game notes a kudzu disaster for its emails: the next disaster email is
   Ranger Pat's "Kudzu gone crazy!" (`COMPUTER.SPD` type 7 group 16000, entry 65, an offer of 100
   volunteers) or Ranger John's "Kudzu all over" (entry 66), even odds. How and when emails
   are sent belongs to the email spec. No effect of accepting entry 65 on kudzu was found:
   kudzu is removed in bulk only by fire (kudzu burns), the PAVEME cheat, or by being covered
   by an alien invasion or a Garbage Dump (`hazards.md`; corrected
   2026-11-30, cross-check with R9). Unlike fire, kudzu does not switch the
   background ambience.

If no such species exists, nothing happens.

**Random roll** (the disaster scheduler; sketched here because it decides how often kudzu
appears, full treatment belongs to a disaster spec): every 5 s of real time while the clock
runs, disasters are not switched off and no disaster is in progress (fire, kudzu, garbage
dump or alien tiles present in the park), a kudzu pressure *K* grows by 0.02 · (1 + *V*), *V*
= number of visitors in the park. If *K* > 750 it is set to 800. Then one of four disasters
is picked with equal chance; if it is kudzu, it starts with chance 1 / (801 − ⌊*K*⌋), and
*K* returns to 0 when that chance succeeds, even if no species qualifies and nothing
happens (step 1 above). **Kudzu is "in progress"** while any individual of 194 or 195
exists; that is also what the menu's check mark shows. (confidence: high for spread and start,
medium for the scheduler; its 5 s timer and suspension are in R1)

### 9. Other things that change plants

Listed so an implementation knows where they come from; the rules belong to other specs.

- **Player**: planting and bulldozing, terrain changes that remove plants the new level does
  not suit (R4).
- **Arrivals**: a plant type queued by an *attracts* field appears on a random empty tile
  (R4). In the data only the Hummingbird attracts a plant (Paintbrush, 93).
- **Animals eating** (section 2; R4, R6).
- **Visitors' litter**: litter can replace a shrub, flower, kudzu, Charred Ground or a sapling
  with offspring type 0, alive or dead, but never a pole, mature tree or one of the four
  self-seeding saplings (R7). (confidence: medium)
- **Fire** spreads through plants and leaves **Charred Ground** (193), which any plant seed
  may then replace (section 4). (fire spec; confidence: medium)

### 10. What plants contribute to the food census

For R6, which owns how animals use these numbers.

- **Food supply.** In the weekly census, for each food group *g* (bits 0–15),
  supply<sub>*g*</sub> = Σ *v*<sub>*t*</sub> · *n*<sub>*t*</sub> over every natural type *t*
  (plants and animals alike) whose food groups contain *g*, with *n*<sub>*t*</sub> the number
  of **live** individuals of *t*. Dead plants add nothing. Plant groups in the data: 0 berries,
  3 fruit, 4 foliage, 6 tree, 8 nuts, 10 seeds and cones, 12 water plants, 13 leaves and bark,
  and 14 garbage, carried only by UberGarbage (vigor 255) (labels from R4).
- **Tile food marks.** Each tile carries the union of the food groups of its fixed object and
  of every animal on it. Bit 14 (garbage) is also set when the fixed object is Garbage, the
  Garbage Dump or a Fire, so local foragers are drawn to garbage and flee fire (`animals.md`
  §9; corrected 2026-11-30, cross-check with R6). An individual's groups are added when it is placed, born, arrives or
  walks onto the tile; the mark is rebuilt from what is left whenever something leaves the
  tile or is removed. Death, revival and growth do not change the mark, so a dead plant keeps
  marking its tile as food until it is removed, and a tree keeps its sapling's groups until
  the mark is next rebuilt (the Sycamore stages are the only ones whose groups differ).
- **Insect pool.** *I* = ⌊*M* / 8⌋, where *M* is the number of tiles whose mark contains any
  of food groups 0, 2, 3, 4, 6, 8, 10, 13. Plants (most shrubs, grasses, flowers and trees)
  and browsing deer are what set these bits. The map is also summarised per 4 × 4-tile block
  (32 × 32 blocks, block (⌊*x*/4⌋, ⌊*y*/4⌋)): with *M*<sub>block</sub> the number of the
  block's 16 tiles counted in *M*, the block's insect value is ⌊*M*<sub>block</sub> / 2⌋ + 2
  (2–10). Water plants (group 12) do not count.
- **Fish pool**: the number of water tiles; plants play no part.

(confidence: high for the formulas, medium for which of R6's rules read the block values)

### 11. Cause tallies for the microphone

Each health loss of a live plant is also added to a per-type tally of its cause, for types
available to the player: **disturbance** (the disturbance loss), **climate** (cold),
**water** (rainfall), **predation** (being eaten); and to a total. (Cause names aligned with
`animals.md` §13; corrected 2026-11-30, cross-check with R6.) A tree's sapling and pole stages
are not available themselves: their losses are recorded on the tree's mature (available) type,
as `animals.md` §13 does for water forms (corrected 2026-11-30, cross-check with R11; `pda.md`
§ Game state). The total is the sum of the attributed
losses only: the weak-case loss and the tree **spacing** loss are not attributed to any cause
and are not in the total either, so crowding is never named as a problem. Each week's tallies
are folded into running values *F* ← weekly + *F*/2, kept as single-precision real numbers, never rounded, as in `animals.md` §13 (corrected
2026-11-30, cross-check with R6), which
the microphone report (`interface.md`, R10) reads. As for animals (`animals.md` §13), a saved
park keeps the cause values but not the total. After a load the total is 0 until the next
final pass, so the microphone's threshold is 0 for that time (corrected 2026-11-30,
cross-check with R13). Old age is not a health loss and is not tallied. There is no "age"
problem line: `interface.md`'s mention of one was wrong and is
corrected (corrected 2026-11-30, cross-check with R6; line selection in `animals.md` §15). (confidence:
medium; the report's line choice is outside this spec)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Cold stress divisor | 16 °F | hard-coded | high |
| Cold threshold | *k* > 0.01, i.e. *T* < *c* | hard-coded | high |
| Weak threshold (shrubs, grasses, flowers) | health < ⌊*h*<sub>max</sub>/4⌋ | hard-coded | high |
| Losses: weak, disturbance | ⌊*v*/2⌋ | hard-coded | high |
| Loss: rainfall not tolerated | *v* + rand(*v* + 1) | hard-coded | high |
| Tree spacing square, loss | 5 × 5 centred, mature trees; *v* or 2*v* (even odds) | hard-coded | high |
| Growth | age ≥ growth age, health > *h*<sub>max</sub> − ⌊*h*<sub>max</sub>/4⌋, 1/6 per week | hard-coded; growth age and next stage are data (tree extension) | high |
| Breeding chance | 7/8 in a breeding month, 1/88 otherwise | hard-coded; months are data | high |
| Breeding conditions | age ≥ 24 weeks, health ≥ ⌊*h*<sub>max</sub>/4⌋ | hard-coded | high |
| Seeds per breeding plant | rand(2*b* + 1) | hard-coded; *b* is data (brood size) | high |
| Seed radius | trees 5, shrubs 7, grasses and flowers 3 | hard-coded | high |
| Old-age death | 1/6 per week once age > lifespan | hard-coded; lifespan is data | high |
| Dead-plant revival | chance 2 / (6*h*<sub>max</sub> + 1); health ⌊*h*<sub>max</sub>/2⌋, age 0 | hard-coded | high |
| Dead-plant removal | 1/100 per week, never for saplings and poles | hard-coded | high |
| Moist land on generated maps | height < 110 | hard-coded | high |
| Kudzu spread | chance 1/3 per week, age ≥ 3, rand(4) attempts, 5 × 5 square | hard-coded | high |
| Kudzu replacement types | 194 for grasses and flowers, 195 for shrubs | hard-coded | high |
| Kudzu start sound | 4003 | hard-coded | high |
| Kudzu pressure | +0.02 · (1 + visitors) per 5 s; >750 → 800; chance 1/(801 − ⌊*K*⌋) when picked (1 in 4) | hard-coded | medium |
| Insect pool | ⌊tiles marked with groups 0, 2, 3, 4, 6, 8, 10, 13 / 8⌋; block value ⌊count/2⌋ + 2 | hard-coded | high |
| Cause tally decay | *F* ← weekly + *F*/2 | hard-coded | medium |

## Edge cases and quirks

- **No sapling ever seeds**, although four saplings list themselves as offspring (corrected in
  R4). Poles do seed.
- **Weak shrubs and flowers can't recover**: below a quarter of max health they only lose.
- **Mature trees thin each other out**: a tree with another mature tree within two tiles
  changes by 0 or −*v* a week (−*v* or −2*v* while at full health, where the gain is
  wasted), so dense stands of mature trees die back; a parent also hurts its own saplings
  seeded within two tiles.
- **Dead saplings and poles never rot**; they wait for revival (mean (6*h*<sub>max</sub> + 1)/2
  weeks).
  Most dead saplings can be overgrown by seeds, dead poles cannot.
- **Revival resets age**, so trees that die of old age can come back as if new, and a
  revived pole needs its full growth age again before maturing.
- **A tree can grow two stages in one week** (section 3).
- **Kudzu eats dead shrubs and flowers too**, and the disaster can "start" on a water plant
  without placing any kudzu (sound and email only).
- **UberGarbage is a grasses-category plant** for these rules: kudzu can overgrow it (it would
  become Kudzo (ground)) and the kudzu disaster may pick it.
- **Tile food marks outlive the plant's death** and lag behind growth (section 10).
- **Health is clamped per step**: gains at full health are wasted before same-week losses.

## How to verify

Observations in the patched original (one park, fast-forward by waiting):

1. **Growth timing**: an American Elm sapling planted at full health in a suitable park
   becomes a pole no earlier than 96 weeks (2 years) after planting, usually within a few
   weeks after that (1-in-6 weekly chance). That pass B visits only trees has no visible
   effect beyond this, since only tree stages have a next stage; it is a static finding.
2. **Spacing**: plant two American Elms one tile apart in a Continental Cool park and wait
   until both are mature; their health (microphone report or census) falls while an isolated
   elm stays healthy.
3. **Moisture**: in a moderate-rainfall park, plant Cottonwood (rainfall classes: wet only)
   on land just above a lake's waterline and on high dry land; the lakeside one thrives, the
   other declines. On a fresh random map this works without using the Water tool, because
   low land starts moist.
4. **Dead plants**: let a flower die of cold (Ice Plant, cold limit 25 °F, in a Mountain park)
   and watch its dead image; a dead flower stays about 24 weeks on average before it either
   revives (about three times in four) or vanishes. A dead sapling never vanishes by itself.
5. **Seeding**: a single shrub in its breeding month spreads young shrubs up to 7 tiles away
   in each axis, a flower up to 3, a tree's saplings up to 5.
6. **Kudzu**: start it from the Disasters menu with a bed of flowers next to a row of trees:
   sound 4003, then kudzu creeps through the flowers (up to two tiles per hop) but never into
   the trees and never onto water tiles (it can hop a water channel one tile wide, not a
   wider one); the menu item stays checked until the last kudzu is bulldozed.
7. **No sapling seeds**: in a park holding only saplings (no poles or mature trees) no new
   saplings appear.

## Confidence and open questions

Overall **high**: every rule above was traced, and the data facts were read from the shipped
object table. **Medium** where marked: the disaster scheduler (shared with other disasters),
litter and fire effects (owned by R7 and a future disaster spec), and the cause tallies (owned
by R10).

Open questions:

- How the microphone turns the cause tallies into lines (R10).
  *Answered (2026-11-30, R10):* `rizzo.md` §10. Live plants: content lines 2913/2915 (+ *b*,
  coin) at health ≥ 60%, otherwise the same problem lines as animals; dead plants: "He is
  dead" (3030 + *b*, sometimes after humming 3023), then the qualifying causes, with climate
  needing to pass the threshold.
- ~~How local grazing picks the plant to eat, and how the per-block insect values are used
  (R6).~~ Answered by R6 (2026-11-30): `animals.md` §9 and §10.
- The other three disasters' pressures and the fall-through between two of their cases
  (disaster spec).
- Litter's chance of replacing a plant depends on something near the visitor (probably the
  distance to a trash can); R7 should settle it.
- Whether accepting the kudzu volunteers email (entry 65) has any effect at all (money or
  otherwise) is for the email spec; it does not touch kudzu.

## Questions from implementation

1. **(from R11's notes) Which passes skip absent species?** §1 says every pass checks, when it
   draws a species, whether it has a live individual. R11 noted that the final weekly pass
   visits every type, empty ones included, and only passes A–D skip absent species. Reconcile
   with R1's work-unit count, which already charges the final pass one unit per record.

   *Answer (answered 2026-11-30, R12):* R11 is right, and R1's count already reflects it.
   After each visit in passes A, C and D the next draw skips species with no live individual
   (pass B also skips non-trees) within the same unit. The final pass has no such skip: every
   type in the table (207 in the retail data) gets its own unit and visit, in random order,
   which is where the population history for the PDA graphs is sampled. Its plant-facing work,
   the decay of the cause tallies (§11), therefore also reaches species that are absent. One
   exception in passes A–D: the first species of each pass is drawn when the pass starts and
   visited without the check. §1 corrected. Confidence: high.

2. **(from 3A) Can a live plant stand on developed land?** §2 and R4 apply the disturbance
   loss (⌊*v*/2⌋ for disturbance 4) to plants on developed land, and R4 defines developed land
   as "a land tile under a path or inside a structure's footprint". A tile holds one fixed
   object, and a plant is its tile's fixed object, so read literally a plant is never on
   developed land and the rule never touches plants (R4's edge case "Disturbance on plants"
   suggests as much, at medium confidence). The port derives developed land from the tile's
   fixed object, so it never applies the loss to plants. Is "developed" a separate per-tile
   state in the original that can outlive its path or structure (for example after a
   structure is bulldozed, a fire burns out, a Garbage Dump or litter goes, or a path is
   replaced) so that a plant later seeded, planted or arriving there loses health to it? If
   so: which events set and clear it, and is it saved?

   **Answer (R13, 2026-11-30):** No. "Developed" is indeed a separate per-tile mark, kept in
   the map and saved with the park (it is the land "developed" bit of the terrain byte in
   `docs/formats/prk.md`), but it never outlives what made it, so the port's derivation from
   the fixed object gives the same result. It is set on a **land** tile only when a path or a
   structure is placed there (every land tile of a footprint, ground coverings and Fire,
   Garbage Dump and Alien Tiles included). It is cleared when that object leaves the tile by
   any route (bulldozer, fire, terrain change, a dump or an alien picture), and every change
   of a tile's level (Water tool, bulldozer drying, the deep-water knock-on) clears all of
   that tile's marks except moisture. When one such object replaces another (litter replacing
   Packed Earth, a dump or alien tile covering a path), the old one's removal clears the mark
   and the new one sets it again at once. Litter (Garbage) is itself a ground covering, so a
   littered tile stays developed while the litter lies there. Placing, seeding,
   growing, reviving or killing a plant never touches it. Loading a park restores the saved
   mark and re-applies it for each structure. Since a plant is its tile's fixed object, no
   plant ever stands on a developed tile. The disturbance loss therefore never applies to
   plants; it only affects animals on paths, ground coverings and the like. §2 and
   `objects.md` ("Disturbance on plants") are corrected. Confidence: high.

3. **(from O4) Elm poles wait longer than 1 in 6 predicts.** In a Mediterranean park (never
   below the elm's 0 °F cold limit, elm card green), eight American Elm saplings planted three
   tiles apart became poles at ages 96, 97, 100, 106, 111, 111, 111 and 115 weeks
   (`docs/research/observations/long-runs.md` §5). The minimum age of 96 holds, but the waits
   past the first eligible week total 79 weeks; at full health with a 1-in-6 weekly chance the
   expected total is 40 (standard deviation 15.5), so this is about 1 % likely. The same trees
   turned mature 0–4 weeks after age 240, as expected. Tree Squirrels arrived the week after
   the first planting and multiplied; in the object table the squirrel's diet shares a food
   group with the elm. Is grazing (eating a sapling down to 30 health or less, when growth
   needs more than *h*<sub>max</sub> − ⌊*h*<sub>max</sub>/4⌋ = 30) the expected cause, or
   does anything else in §2–§3 hold back saplings at full health (for example the season, the
   weekly visiting order, or a condition on the pole type's presence)?

   *Further evidence (O3b, 2026-11-30, `docs/research/observations/ecology-comparison.md`
   "Also seen"):* in a Continental Cool park with no Tree Squirrel from age 36 to age 108 of
   the trees, six American Elm saplings planted in one week (health 40 in 23 of the 24 sapling
   records of four saves, 34 once) became poles at ages 97–101: waits past the first eligible
   week of 0, 0, 1, 2, 2 and 4, sum 9 against 30 expected. With the O4 run this favours grazing
   as the cause of O4's long waits.

   **Answer (R13, 2026-11-30):** Grazing is the cause; nothing else holds back a sapling at full
   health. The growth test is exactly §3's: age ≥ growth age, then health above
   *h*<sub>max</sub> − ⌊*h*<sub>max</sub>/4⌋ (31 or more for the elm sapling), then a 1-in-6
   roll (drawn only when the first two hold). It does not depend on the season, the month, the
   pole type's presence, the tile, or where the sapling type falls in pass B's random order:
   pass B visits every tree type that has a live individual, every week. In O4's park nothing
   else in §2 costs an elm sapling health: never cold (Mediterranean never drops below its 0 °F
   limit), moderate rainfall tolerated, no disturbance (see question 2), and no mature tree
   within its 5 × 5 square until the first elm matured, after all the poles had grown. So at
   full health the chance is exactly 1 in 6 a week. The only losses left are animals eating it.
   The test is made in pass B, after the whole of pass A, where every forager has eaten. The
   Tree Squirrel's diet shares group 10 (seeds and cones) with every elm stage. Its appetite
   is 3, the same as the sapling's weekly regain (vigor 3), so with many squirrels foraging
   nearby a sapling is often at 30 or below by pass B and cannot grow that week. Flyers whose
   diet shares a group with the elm can also draw the sapling type from their prey table
   (`animals.md` §9). O3b's run without squirrels shows nothing holding back saplings at full
   health. If anything they grew faster than expected: 9 against 30 is about as unlikely on the
   fast side as O4's 79 is on the slow side, so that run is chance, not evidence of a
   different rate. Confidence: high.

# Ecology side-by-side comparison (O3b)

> Observed 2026-11-30 by task O3b (wave 3), on the implementation side: both games were run and
> compared, nothing comes from the original's code. Reference installs
> `SIMPARK_REF=~/simpark-reference-o3b` and `~/simpark-reference-o3b2` (patched `SIMPARK.EXE`
> 1.0, windowed, Wine in headless gamescope); the port at commit `79cb789` (plants 3A, animals
> 3B, visitors 3C merged). Screenshots and bursts were deleted once described; the reference's
> saved parks (`.prk`) are kept under `work/saves/` of those roots, outside the repository.

Compares the new ecology of wave 3 (plants, animals, visitors and facilities) between the
original and the port, as [`m4-comparison.md`](m4-comparison.md) did for M4. It doesn't repeat
O4's measurements ([`long-runs.md`](long-runs.md)) or 3C's visitor walking and swing timings
([`sim.md`](../../design/sim.md), "Visitors (3C)").

## Method

- **Saved parks as the reference's state.** The original's Park > Save writes every individual
  with its type, tile, age, health and dead flag, every visitor, the budget, and 50 weeks of
  population history per species (`docs/formats/prk.md`; `park-tool prk --histories`). Each
  reference run saved about every half year (Computer, Park > Save…, a name, Return, close:
  about 10 s, during which the date moves a little), so the population of every species is
  known week by week (ring *A* of successive saves overlaps) and every plant's state at each
  save. Saves stall the clock briefly, so the reference's save dates drift from the planned
  ones; comparisons are by calendar step, not by wall time.
- **The port: `sim-harness`, 20 seeds.** Each scenario was rebuilt as a `sim-harness` script
  with the reference's exact tiles (read back from its saves) and placement step, on the
  port's flat all-land map (the reference's plant and visitor areas were dry land too; the
  animal scenario's map had lakes elsewhere). Random sequences can't match, so the reference's
  run is compared with the spread of 20 port runs (seeds 1–20): median, range and the 10–90 %
  band, week by week, with the new `--dump species` population lines (see Tooling). Snapshot
  comparisons (dead plants, visitors, litter) use `dump` statements at the reference's save
  steps.
- **Screens.** The same clicks were sent to `park-game --script` (headless, seed 1, all land at
  the start view like the reference's maps) and compared frame against frame.
- **Bursts.** `ref-driver burst` at 8 frames a second (15–20 s) and 125 ms `shot` lines in the
  port; a small throwaway tracker followed the wolf's grey pixels from frame to frame.
- Throwaway Python scripts (scratch directory, not in the repository) parsed the `park-tool
  prk` and `sim-harness` outputs.

## Scenarios

All three are Easy parks on a generated map (the first one offered, except V, whose first map
was mostly water), driven by `ref-driver` with clicks at tile centres (40 *c*, 21 *r*) of the
start view.

| | Scenario | Reference run |
|---|---|---|
| **P** | **Plants**, Continental Cool. In Oct '00 (step 37) 42 plants in seven rows on dry land: 6 American Elms (good), 3 Palms (cold limit 10 °F, die-back) and 3 Cottonwoods (wet rainfall only, dry land), 6 Blueberries, 3 Rhododendrons (cold limit −15 °F) and 3 Willows (wet only), 6 Daisies, 3 Ice Plants (25 °F) and 3 Ferns (0 °F), 6 Bluebells. Watched to Jul '04 (step 216). | 8 saves, steps 61–216; a screenshot before each |
| **A** | **Animals**, Continental Warm. In Jul '00 (step 23) a 2 × 2 deep pond dug with the Water tool (shallow ring), Water Lilies on the deep tiles and Cattails on the shallow ones, a meadow of 18 flowers and 4 Blueberries, 2 Cottontails (a third was clicked on shallow water: refused in both games), 2 Deer, a Wolf, a Hawk and 2 Mallard Ducks on the pond. Watched to Jan '04 (step 192). | 8 saves; bursts of 15 s right after placing and at Apr '02 |
| **V** | **Visitors and facilities**, Continental Warm. In May '00 (step 17) a cross of 21 Dirt Path tiles with a Swingset, Slide, Outhouse, Hot Dog Stand, Drinking Fountain, Bench and Picnic Table entered from it and a Trash Can at its east end; then a Bench a week for 12 weeks, off the paths. Watched to Feb '05 (step 245). | 10 saves; bursts of 20 s after the benches and in Nov '02 |
| **I** | **Insect eaters on bare land** (added to settle a question from A), Continental Warm: a Bluebird, 2 Swans and 3 Tree Frogs on empty land in May '00. | 4 saves, 2, 5, 9 and 13 weeks after placing |

## Results

### P: plants

| Item | Reference | Port (20 seeds) | Verdict |
|---|---|---|---|
| Placement, prices, sprites | 42 plants, $1,350; the winter images of every species | the same frame, pixel for pixel apart from the snow speckles | same |
| Cold die-back | Ice Plants all dead at step 43 (Nov '00), Palms all dead and Ferns down to 1 at steps 48–50 (Dec '00–Jan '01); good plants unharmed | median 0 live Ice Plants, Ferns and Palms from step 43–50; good plants unharmed | same |
| Rainfall losses on dry land | Cottonwood saplings 3 → 2 → 1 → 0 at steps 52, 56, 57; Willows down to 0 at step 55 | median 2, 1, 1 at the same steps; Willows 0 by 55 | same |
| Revival and the next winter | dead poor plants revive (Palm at step 51, one week after dying; Willows, Ferns, Ice Plants repeatedly) and die again each winter; revived plants have age 0 and health ⌊*h*<sub>max</sub>/2⌋ (Fern 5, Willow 10, Palm sapling) | the same pattern; at step 193 the reference had 0 live Palms against a median of 2 [0–3] | same (randomness) |
| Fate of a dead plant between saves (all saves) | saplings: 76 % still dead, 6 % replaced, 18 % revived (34 cases); flowers: 30 % dead, 20 % gone, 10 % replaced, 40 % revived (10) | saplings 76 / 7 / 17 % (578); flowers 29 % dead, 11 % gone, 25 % replaced, 35 % revived (206) | same |
| Dead saplings never rot | no dead sapling ever vanished (26 sapling-intervals) | none | same |
| Elm growth to poles | all six poles at ages 97–101 (steps 134–138): waits past age 96 of 0, 0, 1, 2, 2, 4 weeks (sum 9) | first poles at step 134; sum of the six waits 7–55, median 26 (1-in-6 predicts 30) | same; see below for O4's question |
| Seeding | in the breeding months only: Daisy (May, Dec) 6 → 9 → 16 → 21 → … → 61, Bluebell (Apr, Sep) 6 → 10 → 22 → 34 → 66 → 84 → 120, Blueberry (Dec) 6 → 8 → 19 → 41, Rhododendron (Nov) 3 → 8 → 19 → 32; no sapling seeded before the poles | the same months and steps; medians 69.5, 124.5, 66 and 25 at the end, the reference inside the range every week (Blueberry once below the 10 % line, steps 97–113: +2 seedlings in Dec '01 against a median of +10.5) | same (randomness) |
| Attracted arrivals | Paintbrush (via Hummingbird), Tree Squirrel, Black Bear, Bobcat, Cougar, Wolf, Weasel, Bluebird, Eagle, Grouse, Sparrow, Salamander, Snapping Turtle, Hummingbird, Cottontail | the same species, a week or so apart | same |
| Hummingbirds | 1 → 3 (Feb '02) → 5 (Feb '03) | median 1 throughout, 10–90 % band up to 3–4, maximum 6–10 | randomness (2) |
| Year-ends | +$5,000 each (no visitors) | the same | same |

### A: animals

| Item | Reference | Port (20 seeds) | Verdict |
|---|---|---|---|
| Placement | $1,555; the Cottontail on shallow water refused | the same money and the same refusal (`Refused(Terrain)`) | same |
| Pond, sprites | identical frame at placement (pond edges, water plants, animals) | | same |
| Walking speed | the wolf walked 8 frames per tile (−5, +2.6 px a frame down-left; −5, −2.6 up-left), as `Speed 3` gives | the same per-frame steps | same |
| Meadow eaten down | flowers and shrubs mostly dead by Jan '01 (step 48); the meadow comes back from revivals and seeds (Daisy 54, Bluebell 36, Dandelion 35, Blueberry 35 by step 191) | the same collapse and recovery; the reference inside the range every week (Daisy above the median, Blueberry near it) | same |
| Deer | 2 → 1 at step 47 → 0 at 59 | median 2 → 1 at 47 → 0 at 59 | same |
| Mallard Ducks | both water forms gone by step 35; a land-form duck at 54–60 | median 1 at 35, 0 by 47 | same |
| Wolf, Cottontails | wolf present to step ~65, then comes and goes; cottontails 0–1 after the first winter | the same | same |
| Hawk | 1 → 2 (Mar '01), both gone at step 93 | median 1; 0 in under 10 % of runs at steps 95–119 | randomness |
| Water plants | Cattails and Water Lilies grazed down from Jan '01 (health 30 → 11–15 by May '01), all dead by step 77; one Cattail revived at 87 and died again | median unchanged (3 Cattails, 2 Lilies); all dead by step 90 in 1 run of 20 | explained (1) |
| Arrivals | Elk, Fox, Bobcat, Cougar, Black Bear, Heron, Loon, Swan, jumping fish (the map had lakes) | the same land species; no fish (flat map, no view) | same |
| Year-ends | +$5,000 | the same | same |

### V: visitors and facilities

| Item | Reference | Port (20 seeds) | Verdict |
|---|---|---|---|
| Placement | $1,850 for the cross and facilities, $1,200 for the benches; identical frame | the same | same |
| Walking visitors | 11 at every save (13 weeks with a placement) | median 10–10.5, range 7–13 | same |
| Where they walk | 0–1 of 11 within 8 tiles of the cross at any save, none in a facility; spread over the map (e.g. (102, 71), (46, 3)) | median 0 within 8 tiles; in use 0 (at most 1–2) | same |
| Year-end Park Revenue | $110 every year (Jan '01–Jan '05): 10 × 11; money 11,950 → 17,060 → 22,170 → 27,280 → 32,390 → 37,500 | 10 × the walking visitors (70–130); seed 1's `park-game` run had 11 too and the same money at every year-end | same |
| Litter | Garbage 3, 6, 9, 12, 19, 27, 30, 36, 40, 46 at the ten saves; 2.1 % per visitor-week; none within 8 tiles of the Trash Can (nearest *d*² = 100) | median 4 … 36, range up to 51; 1.3–2.1 % per visitor-week (mean 1.7); none within 8 tiles | same (randomness and map) (3) |
| Garbage objects | health 15, age 0 | health 15, age 0 | same |

### I: insect eaters on bare land

| Individual | Reference (health at weeks 0, 2, 5, 9) | Port (same weeks) | Verdict |
|---|---|---|---|
| Swan (land form: a flyer) | 20, 12, 2, gone | 20, 12, 2, gone | same |
| Bluebird (flyer) | 10, 6, gone | 10, 6, gone | same |
| Tree Frog ×3 (non-flyer) | 10, 10, 7–10, 7–10 (and 7–10 at week 13) | 10, 10, 9–10, 9–10 | same |

Flyers that eat only insects starve on bare land (the park-wide insect total counts marked
tiles, none here), while ground insect eaters live off the cell pools' minimum of 2 per cell
(`animals.md` §10). Both games agree to the health point for the flyers.

## Differences

### Explained

1. **Water plants grazed out in the reference's animal park.** The pond's Cattails and Water
   Lilies are prey for the Swan, whose land form is a flyer (`objects.md` flies bit; experiment
   I): its prey table holds only the water plants (diet groups 12 and 15), wherever the swan
   is. The reference's single arrived Swan bred in Feb '01 (step 53), and three swans eating 5
   health each a week outran the plants' regrowth (+4 a week each) from then until all were
   dead; the swans then starved (3 → 1 → 0 by step 79). In the port the swan bred into three
   in 2 runs of 20, and in those runs the water plants died too (all of them by step 90 in one,
   half in the other). A matter of one breeding roll, not of the rules.
2. **Hummingbirds.** The reference's lone Hummingbird bred twice (1 → 3 → 5); in the port it
   breeds in fewer runs. Over 100 port runs a healthy lone adult in Feb '02 bred in 24 of 54
   (0.44). The spec's chance is 7/8 × 4/5 = 0.70 for at least one young, less the young placed
   off the map (a flyer's radius is 64, so a parent near an edge loses half its young or more):
   about 0.57, so the port is about 2 SE low, and the one reference run is near the port's 10–90 %
   band's top. Not enough to call a bug; worth a second look if a later comparison sees it again.
3. **Litter rate.** The reference's 2.1 % per visitor-week (46 Garbage objects, Poisson error
   ±0.3 %) is above the port's mean 1.7 % and at its maximum. Trash Can protection reaches 32
   tiles (`visitors.md` §8), and the reference's visitors were farther from the can (17 of 46
   Garbage within 32 tiles, 37 %, against the port's 45 %): its map had lakes that kept them
   away, the port's map is all land. Consistent with the spec.

### Unexplained

None.

### Port bugs

None found: every rule exercised by the three scenarios (cold, rainfall, death, revival and
rotting, growth, seeding, grazing, flyers' prey and insects, cell pools, breeding, arrivals,
walking speed, visitor arrivals, litter and trash cans, the year-end count) gives the same
behaviour within the spread of 20 seeds.

## Also seen

- **Elm growth without squirrels.** In P the six elms became poles within 0–4 weeks of age 96
  (sum of waits 9, against 30 for a 1-in-6 chance), while no Tree Squirrel lived in the park
  from step 73 to 145. O4's elms waited twice as long as expected with squirrels multiplying
  among them; together the two runs support grazing as the cause of the long waits (`plants.md`
  question 3, where the evidence has been added).
- **The population history's second ring is a 5-week average.** In the saves, ring *B* of each
  species record (`prk.md` "ring 1") holds integer averages of five weeks dropping out of ring
  *A*, as `pda.md` §9 says, not a sample every 5 weeks as `prk.md`'s table suggests: Daisy in
  P4 (110 weeks) reads 3, 6, 6, 6, 6, 7, 9, 9, 9, where 3 = (0 + 0 + 6 + 6 + 6) / 5 spans the
  planting week and 7 the week the count went from 6 to 9. Ring *C* was still all 0, as it
  should be while *B*'s oldest entries are the initial zeros.
- **`NSPC` +0x10 and +0x14 look like cause tallies** (`prk.md` open question): single-precision
  values that halve week by week without new losses. +0x14 is non-zero on plants that were eaten
  (Blueberry, Rhododendron, Daisy, the grazed water plants, decaying to 10⁻¹⁰ months later) and
  +0x10 on animals that starved or fought (a starving Hawk 19.4, Bobcat, Cougar, Wolf). Probably
  the predation and starvation running values of `animals.md` §13; not checked further.
- **A wolf stuck at the shore.** In the port's burst the wolf stood at the pond's edge for 30
  frames, turning between down-left and up-left (both blocked by water) in a fixed six-frame
  cycle: its foraging target was a duck's tile in the pond, and the 90 % steering keeps
  choosing the blocked side (`animals.md` §4: targets aren't checked for reachability). The
  reference's wolf also stood still for 15 frames in its burst, behind shrubs, too hidden to
  tell why. Spec-conformant.
- **Visitors don't stay near paths.** Visitors arrive within three tiles of a random facility
  and wander; in 4½ years the reference's 11 visitors were almost never near the path cross,
  and the facilities were hardly ever in use (none at any save). Both games agree; with
  `visitors.md` §4 visitors only follow a path they happen to stand on.
- **Cards.** Card order, prices and the refused click on water matched in every
  category used (Trees, Shrubs, Flowers pages 1–3, Mammals, Birds, Reptiles, People Stuff).
- A message (the envelope) arrived in the plants park in its first year; mail is 3D's.

## Tooling

- **`sim-harness --dump species`** (new): one line per date change with every type's live
  count, dead plants, walking visitors and structures in use, nothing else (`sim.md`,
  sim-harness). It lines up week by week with the population histories of the original's
  saves, which is how every series above was compared.
- **Saves as the reference's ground truth** worked better than reading screens: a save every
  half year gives exact populations, ages and health. A save costs about 10 s (two weeks of
  game time). `ref-driver` could wrap the five clicks as one `save NAME` command.
- **Bursts** only gave walking speeds where a sprite has a colour of its own (the wolf's greys);
  tracking brown animals over brown ground by colour did not work.
- The two-instance limit was reached by another task during this run; the experiment I waited
  for a free slot (`pactl list short sinks | grep -c simpark_ref_`).

# Hazards and mail side-by-side comparison (O3c)

> Task O3c (wave 3), implementation side: the port compared with the running original only,
> nothing from the original's code. **Status (2026-11-30): port side done, reference side not
> run.** The reference game could not be started: from 14:53 the machine's NVIDIA driver
> refused to create any Vulkan device (`vkCreateDevice` → `VK_ERROR_INITIALIZATION_FAILED`
> for gamescope and `vulkaninfo` alike; the kernel log says `NV_ERR_RESET_REQUIRED`), and
> gamescope's headless backend needs one. The coordinator stopped the task there (no
> software-renderer workarounds). Install root prepared: `SIMPARK_REF=~/simpark-reference-o3c`
> (`ref-driver setup` done, `font.txt` copied from `o3b`). Port at `74359d8` (3D, 3E merged).

Compares the disasters (3E, `hazards.md`) and the mail and promotions (3D, `events.md`) with
the original, by the method of [`ecology-comparison.md`](ecology-comparison.md) (O3b): the
reference's saved parks as ground truth, the port as a spread over seeds of `sim-harness`. It
doesn't repeat O4's mail odds, gifts, Skink → Duck or Rizzo cycles ([`long-runs.md`](long-runs.md))
or 3E's one reference fire on a 10 × 4 grove ([`sim.md`](../../design/sim.md), "Hazards
(3E)").

This page holds the port's side, measured, and the reference protocol that remains. The
comparison and the classification of differences (port bug, spec question, explained,
unexplained) are to be added when the reference runs.

## Method

- **Scenarios** are `sim-harness` scripts in [`o3c/`](o3c/), on the port's flat all-land
  map (no `newmap`), an Easy Continental Warm park, WARBUCKS, No Disasters on (menu disasters
  work regardless). Each was run with seeds 1–100: `--dump species` for weekly counts and
  `--dump events` for the `removed … (Fire)` events (what each fire took). Tile positions
  are the `place` coordinates, the same as clicks on tile centres in the reference.
- **The reference side** builds the same layouts by clicks (as O3b did, tile centres of the
  start view), starts each disaster with `ref-driver menu`, and saves with `ref-driver save`
  (both new, see Tooling); `park-tool prk` reads individuals, health, ages, the mailbox and
  the ranger class from the saves. Fire durations come from `ref-driver record` (the 2005
  ambience loop plays exactly while a fire exists) or a 1 s `sample` with a region on the
  grove.
- Throwaway Python in the scratch directory parsed the outputs; not in the repository.

## Port results (100 seeds each)

### Fire

| Scenario ([`o3c/`](o3c/)) | Layout | Port |
|---|---|---|
| `fire-grove.sim` | 3E's solid 10 × 4 block of elm saplings, one menu fire | plants burned: median 40, 10–90 % 35–40; **≤ 2 burned in 8 of 100** (3E: 3 of 20); fire lasted median 102.5 s, 10–90 % 80–155 s, max 190 s (weekly resolution, 5 s) |
| `fire-blocks.sim` | four 4 × 4 elm blocks 2 tiles apart, four menu fires 30 weeks apart | per fire: median 16 (the whole block), mean 14.0, **≤ 2 burned in 41 of 400** (10 %); never crossed a 2-tile gap |
| `fire-scatter.sim` | 115 plants on 16 × 16 tiles (45 %, fixed pattern; elm, blueberry, daisy in turn) | plants burned: median 14, 10–90 % 1–33, max 69; ≤ 2 in 26 of 100; elms 500, blueberries 534, daisies 504 burned in all (equal shares: the types burn alike) |
| `fire-mixed.sim` | 16 × 6 elm grove (x 30–45, y 30–35) with a Gazebo, a Swingset, a Trash Can, two Dirt Path tiles, Packed Earth, 3 Deer, 3 Cottontails; Fire Hydrant at (52, 32) | elms burned median 43.5 of 89; Swingset burned in 96 runs, Gazebo in 93 (whole footprints); Trash Can, path, Packed Earth, hydrant never; **no elm at x ≥ 41 ever burned** (within 12 tiles), x = 40 only off the hydrant's row (d² 145–153: 1, 4, 4 times), x = 39 about 40 times per tile; creatures removed by fire: 57 of 300 Deer, 26 of 300 Cottontails, 2 visitors (they walk away from fires, 3B) |

- **Fire mail.** One evaluation followed each fire within the run (at 120 s): a fire note
  arrived in 71 of 100 grove runs, entries 59/61/62 at 23/23/25. That is what `events.md`
  §3.3 predicts here: fires still burning at 120 s (38 of 100 runs) force the general
  mail, the others get the ½ coin: 0.38 + 0.62 × ½ = 0.69.
- **Early burn-out.** The spec gives a lone fire 1/18 of burning out at its first action and
  a 1/9 chance per spread draw of picking its own tile; edge and corner starts lose more draws
  to empty tiles. 8 % on the 10 × 4 block, 10 % on 4 × 4 blocks (more edge starts), 26 % on
  the 45 % scatter. The reference figure to compare is the same ≤ 2 count.

### Garbage Dump (`dump.sim`: ten menu dumps while paused, then 30 weeks)

| Item | Port (1000 dumps) |
|---|---|
| Placement | all 1000 placed; corners x₀, y₀ over 0–123 |
| Rats per dump | 20–39, mean 29.33 (spec 29.5) |
| Rat positions | Δx −5…6, Δy −1…10 from the heap's top-left (spec's 12 × 12 square); none on the heap; 60 % on the high-*y* side, 30 % level with it, 10 % on the low-*y* side |
| After 30 weeks | 293 rats placed → median 191 alive (152–226) |
| Dump health at week 30 | 200 (full) in 450 of 1000; the rest 112–144 (eaten by rats, regained weekly) |

### Kudzu (`kudzu.sim`: 12 × 12 checkerboard of 72 Blueberry and 72 Daisy, menu start)

| Weeks after start | 0 | 2 | 5 | 8 | 11 | 14 | 17 | 20 | 23 | 26 | 29 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Kudzu, median | 1 | 1 | 2 | 3 | 6 | 9 | 15 | 23.5 | 33.5 | 44 | 59 |
| 10–90 % | 1 | 1 | 1–4 | 1–8 | 1–14 | 2–23 | 3–34 | 7–46 | 12–66 | 17–79 | 29–95 |

Daisies become Kudzo (ground) (type 194, the data's spelling) and blueberries Kudzu (shrub)
(195), about equally. The meadow's own December seeding shows from week 26.

### Aliens and cheats (`aliens-cheats.sim`, paused)

| Item | Port |
|---|---|
| Menu invasion | ten distinct tile counts, one per picture 0–9: 577, 600, 602, 623, 639, 653, 707, 746, 794, 1088 (each drawn 9–12 times in 100) |
| HIALIENS | sixteen distinct counts, pictures 10–25: 437 … 1190 |
| SDI | every Alien Tile gone |
| PAVEME | each live daisy became Packed Earth (daisies under an alien picture were already gone) |
| CATSNDOGS | 2328–2383 new individuals from 2500 tries on all-land, 165 types, no Snapping Turtle |

Measured on all-land; `hazards.md` §5 says Alien Tiles take every level, so a map with
water should give the same counts.

### Promotion Skink → Duck → Owl (`promotion.sim`)

`scripts/mail.sim`'s route on flat land: 3 good species per category, the first evaluation,
four weeks, 2–4 more per category, 10 identifications, three paused minutes, one week.
Duck at the first evaluation in 100 of 100; **Owl at the evaluation after the identifications
in 36 of 100**. The others missed "each category ≥ 5" by a flower or reptile species whose
young individuals had died or been eaten (census at that evaluation: flowers 4–7, reptiles
4–5). The reference run needs spare species (seven per category) to reach Owl reliably.

## Reference protocol (remaining)

All on root `o3c`, at most two instances (`pactl list short sinks | grep -c simpark_ref_` < 2
before `start`). Start a new Easy Continental Warm park on a generated map with a dry area
in view, type WARBUCKS, `ref-driver menu no-disasters`, pause where noted
(`ref-driver menu pause`). Save with `ref-driver save NAME --copy-to …` before and after
each disaster; delete screenshots once read.

1. **Fire, blocks** (`fire-blocks.sim`'s layout at the view's tiles): four 4 × 4 elm blocks,
   `menu fire`, `record --background` for the 2005 loop, wait until it stops, save; repeat
   four times; two parks if time allows (8 trials). Compare: burned per fire (≤ 2 count),
   duration, gaps never crossed. Expect about 1 in 10 to die at once.
2. **Fire, scatter** (`fire-scatter.sim`'s pattern), one or two trials: burned count
   against the port's 1–33 band.
3. **Fire, mixed** (`fire-mixed.sim`): structures burn whole, Trash Can/path/Packed
   Earth/hydrant survive, nothing within 12 tiles of the hydrant burns, Deer/Cottontails
   on burnt tiles vanish (count in the saves). **Water tool** on a burning tile: the fire
   goes, no Charred Ground; **bulldozer** on a fire: nothing.
4. **Fire mail**: read the mailbox (save) at the evaluation after each fire: 59/61/62.
5. **Garbage Dump**: paused, `menu dump` ten times with a save after each (rats per dump,
   positions relative to the heap from `park-tool prk`); bulldozer on the heap refused;
   unpause, save every ~10 weeks for 30 weeks (rat count, heap health); Water tool on one
   heap tile removes all 25.
6. **Kudzu**: the 12 × 12 checkerboard, `menu kudzu`, save every ~5 weeks for 30 weeks;
   the kudzu count against the table above; the kudzu mail (65/66) at the next evaluation.
7. **Aliens**: `menu aliens`, shot of the view and the map, save: the Alien Tile set should
   equal one of pictures 0–9 tile for tile (from (0, 0), on water too), `menu` item checked;
   SDI (save: none left), HIALIENS (one of 10–25); a second `menu aliens` while tiles exist
   does nothing.
8. **Cheats**: PAVEME over a few plants (save), CATSNDOGS (save: about 2,350 new
   individuals on a mostly-land map, fewer with water; no Snapping Turtle; sound 4003).
9. **Duck → Owl**: `promotion.sim`'s species with seven per category, all green-framed;
   identify ten species on the Identa-Species page (or five, save, then Park > Open the
   save twice: `events.md` §2 says each load adds the identified species to *I* again;
   checking that quirk is worth it on its own); force an evaluation with a terrain hint
   (O4's method); entry 29, Park Information "Owl Class", the save's `STAT` +0x2b = 2
   (`prk.md` has no save above Skink yet).
10. **Gazebo rental accepted**: many Gazebos (rental odds (min(⌊*g*/4⌋ + 1, 10) + 1)/12 per
    evaluation), forced evaluations until a rental (0–8) arrives, Yes, save: visitors (or 40
    Deer for entry 4) around a Gazebo, fee in Eco Awards, the Gazebo's state byte 2.
11. **No Disasters**: a park with many visitors (rentals) and many Campfires, No Disasters
    on for 20+ minutes: no random disaster; off: a fire within about 20 minutes. Save with
    the option on and off and diff the files: `prk.md` doesn't list where the option is
    stored (`hazards.md` §1 says it is saved).

## Also seen (port)

- A fire started by the menu before the first tick (as in a script) is noted in time for the
  first evaluation: its mail (here entry 62) is dated the start month.
- After 120 weeks the blocks' elms became poles (16 pole fires in `fire-blocks.sim`) and
  Tree Squirrels living in the grove were removed by the fire (3 in 400 fires).
- The 10 × 4 grove's fire never reached past the block (no other plants), so the burned
  count and the Charred Ground count agree; in the scatter, daisies' May seeding replaces
  Charred Ground within weeks, so the removal events, not the final Charred Ground, count
  what burned.

## Tooling

- **`ref-driver save NAME`** (new; O3b's suggestion): Computer, Park > Save…, the name,
  Return, close; waits until `C:\SIMPARK\NAME.prk` is written and prints its path;
  `--copy-to DIR`, `--in-computer`, `--stay`. Refuses an existing name (the game would ask).
- **`ref-driver menu ITEM`** (new): the Disasters and Options items by name (`fire`,
  `kudzu`, `dump`, `aliens`, `no-disasters`, `pause`, `sound-off`, `background-off`,
  `rizzo-off`), with the same `--in-computer` and `--stay`.
- Both are click plans (`ref_driver::menu`) with unit tests; they were not yet run against
  the game (coordinates from `screen-tour.md` §6.3 and §8).
- Scenario scripts in [`o3c/`](o3c/) for the port side; rerun with
  `sim-harness run docs/research/observations/o3c/NAME.sim --seed N --dump species|events`.

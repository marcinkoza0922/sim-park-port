# Hazards and mail side-by-side comparison (O3c)

> Task O3c (wave 3 port side at `74359d8`, wave 4 reference side 2026-12-01), implementation
> side: the port compared with the running original only, nothing from the original's code.
> Reference install: `SIMPARK_REF=~/simpark-reference-o3c` (patched `SIMPARK.EXE` 1.0,
> windowed, Wine in headless gamescope). All temporary screenshots, audio recordings and `.prk`
> saves were deleted once inspected.

Compares the disasters (3E, [`hazards.md`](../behaviour/hazards.md)) and the mail and
promotions (3D, [`events.md`](../behaviour/events.md)) with the original, by the method of
[`ecology-comparison.md`](ecology-comparison.md) (O3b): the reference's saved parks as ground
truth, the port as a spread over 100 seeds of `sim-harness`. It doesn't repeat O4's mail odds,
gifts, Skink → Duck or Rizzo cycles ([`long-runs.md`](long-runs.md)) or 3E's one reference
fire on a 10 × 4 grove ([`sim.md`](../../design/sim.md), "Hazards (3E)").

## Summary

- **Fire (blocks, scatter, mixed, hydrant, tools, fire mail):** matches the port and spec on
  every check: early burn-outs (1 of 8 on 4 × 4 blocks; port 10 %), durations (4–167 s),
  2-tile gaps never crossed, equal burn across trees/shrubs/flowers, whole-footprint burns on
  Gazebo and Swingset, firebreak survival (Packed Earth, Trash Can, Dirt Path, Fire Hydrant),
  zero tiles burned within 12 tiles of the hydrant (`d² ≤ 144`), animals and visitors on
  burning tiles vanishing, bulldozer refused on live fire, Water tool extinguishing without
  Charred Ground, and fire emails 59/61/62 (never 60).
- **Garbage Dump:** placement, rat counts (23–39, mean 30.3), rat offset box (`Δx −5…6`,
  `Δy −1…10`, none on the heap), bulldozer refusal, Water tool removing all 25 footprint tiles
  and dump email 67 all match. **One major spec contradiction found:** in two independent runs
  from the same 10-dump save, **4 of 10 Garbage Dumps vanished by week 3** (clearing all 25
  occupied/developed terrain bits), specifically the four dumps that lost the most health to
  rats in week 1 (`76–96`), and rat survival fell far below the port (`302 → 19` over 36 weeks
  vs port median `191` at 30 weeks). This contradicts `hazards.md` §3 ("reaching health 0 does
  not remove it") and raises a second question about when the dump regains its health; flagged
  under [Spec questions](#spec-questions).
- **Kudzu:** spreads to both ground (194) and shrub (195) equally (19 vs 20 at week 38),
  triggers kudzu email 65; slower initial ramp than the port median is explained by the initial
  kudzu landing on the exact corner tile of the 12 × 12 meadow.
- **Aliens and cheats:** exact tile-for-tile match to `COMPUTER.SPD` sprite group 14000 entry 6
  ("TAKE ME TO YOUR LEADER", 602 tiles across land, shallow and deep water) on `menu aliens`
  and entry 17 ("NO CHEATING", 640 tiles) on `HIALIENS`; menu item checked; second
  `menu aliens` no-op; `SDI` clears all; `PAVEME`, `CATSNDOGS` (sound 4003, 1,837 new
  individuals on a 72.3 % land map, 170 species, 0 Snapping Turtles), and `EMAIL` (repeatable
  rental acceptance) all match.
- **Duck → Owl promotion and double-load *I* quirk:** confirmed from a clean process start
  (*I* = 0): loading a Duck-class park with 5 saved identified shrubs once stayed Duck
  (`STAT +0x2b = 1`), and loading it a second time raised *I* to 10 and immediately promoted
  to **Owl Class** (entry 29 "Great job!", Park Information "Owl Class", `STAT +0x2b = 2`).
- **Gazebo rental accepted:** entry 1 (wedding) added +$500 to Eco Awards and money, spawned
  16 visitors around Gazebo `(51, 40)`, set that Gazebo's `CRET` state byte to `2`, and marked
  the email read and accepted.
- **No Disasters:** 21 minutes (250 weeks) with 177 visitors, 50 Campfires and 810 litter
  produced **0** random disasters with No Disasters on; toggling it off produced a large random
  fire within **14.8 minutes** (30 active fires, 295 charred tiles, 9 visitors removed, entry
  59).
- **`.PRK` format findings:** `STAT +0x29` stores **No Disasters** (`0x02` on, `0x00` off),
  splitting `prk.md`'s `u16` at `+0x28` into `u8` week phase (`+0x28`) and `u8` No Disasters
  flag (`+0x29`). `STAT +0x2b` is confirmed as ranger class (`0` Skink, `1` Duck, `2` Owl).
  Identifying a sapling-only tree sets no `NSPC` identified bit in `.PRK` because no mature
  tree `NSPC` record exists yet.

## Method

- **Port (`sim-harness`, 100 seeds each):** scripts in [`o3c/`](o3c/), on the port's flat
  all-land map (no `newmap`), Easy Continental Warm, `WARBUCKS`, No Disasters on (menu
  disasters work regardless). Seeds 1–100 with `--dump species` and `--dump events`.
- **Reference (`ref-driver`, `park-tool prk`):** Easy Continental Warm on one saved base park
  (`TEST1.prk`, 128 × 128 generated map: 11,851 land [72.3 %], 1,049 shallow [6.4 %], 3,484
  deep [21.3 %], with a continuous 45 × 35 dry plain around the start view), `WARBUCKS`,
  `ref-driver menu no-disasters`, paused during setup (`ref-driver menu pause`). Reloading the
  base park gave reproducible dry layouts across steps; for step 9's double-load *I* test, the
  game was cleanly restarted (`ref-driver stop` / `start`) so session counter *I* started at 0.
- **Fire durations:** measured from 1 s RMS windows of `ref-driver record --background` WAVs
  (fire ambience loop 2005 maintains a steady ~12,000 RMS plateau that drops abruptly below
  ~4,000 RMS the second the last fire burns out).
- Throwaway Python in the scratch directory drove `ref-driver`, parsed `.PRK` files and WAVs,
  and compared Alien Tile coordinates against `COMPUTER.SPD` group 14000 PNGs extracted via
  `park-tool extract`. All scratch captures and saves were deleted afterwards.

## Side-by-side results

### 1–4. Fire and fire mail

| Scenario / Check | Reference | Port (100 seeds) | Verdict |
|---|---|---|---|
| **1. Four 4 × 4 elm blocks** (`fire-blocks.sim`, 2-tile gaps) | 2 parks × 4 menu fires (**8 independent trials**): burned `16, 16, 16, 16, 16, 16, 1, 15` (the `15` burned all 15 remaining trees in the block where trial 7 burned 1); **≤ 2 burned in 1 of 8** (12.5 %); durations `84, 167, 90, 61, 102, 83, 4, 65` s (median 83.5 s); **0 of 8** crossed a 2-tile gap | per fire: median 16, mean 14.0, **≤ 2 burned in 41 of 400** (10.25 %); never crossed a 2-tile gap (10 × 4 grove duration: median 102.5 s, 10–90 % 80–155 s, max 190 s) | same |
| **2. Scatter** (`fire-scatter.sim`, 115 plants on 16 × 16, 45 %) | 6 independent trials (`FS_1`–`FS_3` on 115 plants, `FS_5`–`FS_7` sequential): burned `1, 2, 1, 1, 1, 26` (durations `4, 13, 19, 2, 36, 116` s). The spreading fire (`FS_7`) burned 9 American Elms, 10 Blueberries, 7 Daisies (26 total, equal shares across types). *(Note: reloading the pre-fire save with identical timing replayed the exact same 2-tile burn from the saved RNG state; that duplicate was excluded.)* | plants burned: median 14, 10–90 % **1–33**, max 69; ≤ 2 in 26 of 100; equal shares across elm (500), blueberry (534), daisy (504) | same |
| **3a. Mixed grove & hydrant** (`fire-mixed.sim`, hydrant at `(71, 31)`) | 16 × 6 elm grove (80 elms) + Gazebo `(55, 32)` + Swingset `(51, 34)` + Packed Earth `(53, 30)` + Trash Can `(60, 30)` + Fire Hydrant `(71, 31)`: 38 elms burned + all 4 tiles of Gazebo + all 4 tiles of Swingset = **46 Charred Ground** (131 s). Packed Earth survived while surrounded on all 8 neighbours by Charred Ground; Trash Can and Hydrant survived. **0 of 30 elms within 12 tiles (`d² ≤ 144`) burned**; closest burned tile was `d² = 173` (`x = 58`). Separately, a lone elm at `d² = 1` from a hydrant could not be lit by `menu fire` at all | elms burned median 43.5 of 89; Swingset burned in 96/100, Gazebo in 93/100 (whole footprints); Trash Can, path, Packed Earth, hydrant never; **0 burned at `d² ≤ 144`**, rare at `d² = 145–153`, ~40 % at `x = 39` | same |
| **3b. Creatures on burning tiles** | Paused single-elm ignition with Armadillo (101) + Cottontail (120) on the elm tile: **both animals vanished immediately** on ignition (Dirt Path adjacent survived). In the Step 11 random fire, **9 of 177 visitors vanished** (`177 → 168`) | creatures removed on burnt tiles (57/300 Deer, 26/300 Cottontails, 2 visitors) | same |
| **3c. Tools on live fire** | Paused live Fire (tree) 192 at `(65, 33)`: **Bulldozer** did nothing (192 remained); **Water tool** removed 192 immediately, turned `(65, 33)` to shallow water (`0xfa`), left **0 Charred Ground** | bulldozer refused; Water tool removes fire with no Charred Ground | same |
| **4. Fire mail** | Across all fire runs (blocks, scatter, mixed, Step 11 random fire): entries **59** ("Fire help") ×4, **61** ("Recent fire") ×4, **62** ("Post-fire study") ×1; **entry 60 ("Firestorm") never seen** | 71 of 100 grove runs at 120 s evaluation: entries 59/61/62 at 23/23/25, never 60 | same |

### 5. Garbage Dump

| Item | Reference (10 menu dumps paused, then 2 runs unpaused) | Port (`dump.sim`, 1000 dumps) | Verdict |
|---|---|---|---|
| Placement | all 10 placed on land; top-left corners `x₀` 7–86, `y₀` 15–123 (`anchor = (x₀, y₀ + 4)`) | all 1000 placed; `x₀, y₀` over 0–123 | same |
| Rats per dump | `26, 24, 39, 23, 32, 34, 23, 39, 28, 35`: range **23–39**, mean **30.30** (total 303 placed; 302 in `GD_10` after overlap/boundary) | 20–39, mean 29.33 (spec 29.5) | same |
| Rat positions | `Δx ∈ [−5, 6]`, `Δy ∈ [−1, 10]`, **0 on any heap**; 8 unclamped/unblocked dumps follow the 12 × 12 box (overall 46.9 % high-*y*, 41.6 % level, 11.6 % low-*y*; Dump 10 at `y₀ = 123` clamped high-*y* to 127 and Dump 4 sat directly above Dump 3's heap) | `Δx −5…6`, `Δy −1…10`, none on heap; 60 % high-*y*, 30 % level, 10 % low-*y* on all-land | same (explained: boundary clamp + adjacent dump) |
| Bulldozer on heap | clicked center `(88, 30)` of surviving dump `(86, 32)`: **refused** (dump remained) | refused | same |
| Water tool on heap | clicked center `(88, 30)` of dump `(86, 32)`: **removed entire heap**, all 25 tiles cleared from `0x31/0x39` to `0x01/0x09` (0 occupied/developed) plus 1 shallow water (`0xfa`) | removes all 25 tiles | same |
| Dump mail | entry **67** ("Garbage dump") arrived at the evaluation | 67 or 68 | same |
| **Dump survival & health over 30–36 weeks** | **Run 1 (`GD_W10..30`):** 10 dumps → **6 dumps** by +12w (step 30, healths `100, 160, 160, 164, 164, 176`), 6 at +24w (step 42, **all 200**), 6 at +36w (step 54, `172, 172, 192, 196, 200, 200`). **Run 2 (`GDT_1..6`, reloaded `GD_10`):** step 19 (+1w): 10 dumps at healths `76, 84, 92, 96, 96, 120, 120, 120, 124, 132`; step 21 (+3w): **6 dumps** (`100–152`) — the **4 lowest-health dumps (`76, 84, 96, 96`) vanished** and all 25 of their footprint tiles cleared (`occ/dev = 0/25`); step 27 (+9w): **all 6 at 200**; step 29 (+11w): `148–184` | all 10 dumps persist for all 30 weeks; health at week 30 is 200 in 450/1000, rest 112–144 | **spec question (1)** |
| **Rat count over 30–36 weeks** | **Run 1:** `302` → `112` (+12w) → `43` (+24w) → **`19`** (+36w). **Run 2:** `302` → `302` (+3w) → `264` (+4w) → `133` (+6w) → `95` (+9w) → `77` (+11w) | `293` → median **`191`** alive at +30w (range `152–226`) | **spec question (1)** |

### 6. Kudzu (`kudzu.sim`: 12 × 12 checkerboard of 72 Blueberry + 72 Daisy)

| Weeks after start | 0 | 2 | 5 | 8 | 11 | 14 | 17 | 20 | 23 | 26 | 29 | 32 | 35 | 38 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Port median | 1 | 1 | 2 | 3 | 6 | 9 | 15 | 23.5 | 33.5 | 44 | 59 | — | — | — |
| Port 10–90 % | 1 | 1 | 1–4 | 1–8 | 1–14 | 2–23 | 3–34 | 7–46 | 12–66 | 17–79 | 29–95 | — | — | — |
| **Reference** (from `KZ_W30` ring 0; live at +38w = 39) | **1** | **1** | **1** | **1** | **1** | **3** | **3** | **3** | **8** | **11** | **15** | **19** | **27** | **35** (live 39) |

- **Type split:** at +38w (`KZ_W30`, step 59), **19** Kudzo (ground, 194) and **20** Kudzu
  (shrub, 195) — equal conversion of Daisies and Blueberries, matching the port.
- **December seeding:** visible at step 46 (`KZ_W20`, +25w): Daisies jumped `70 → 96`,
  Blueberries `71 → 111`, matching the port's week-26 seeding.
- **Kudzu mail:** entry **65** ("Kudzu gone crazy!") arrived at step 46 (`Nov. '00`).
- **Slower early ramp (explained):** the initial kudzu (`KZ_W0`) landed on the exact top-left
  corner tile `(49, 29)` of the `49..60 × 29..40` meadow, so only 8 of the 25 tiles in its
  5 × 5 spread box held plants (16 bare ground + itself). It waited 14 weeks for its first
  spread (`1 → 3`), after which its doubling slope (`3 → 8 → 15 → 27 → 39` over 24 weeks)
  matches the port's growth rate shifted by ~9 weeks.

### 7–8. Aliens and cheats

| Item | Reference | Port (`aliens-cheats.sim`, all-land) | Verdict |
|---|---|---|---|
| `menu aliens` | **602** Alien Tiles (428 land, 38 shallow, 136 deep water); **exact tile-for-tile match** (`0` differing pixels) to `COMPUTER.SPD` sprite group 14000 **entry 6** ("TAKE ME TO YOUR LEADER") from `(0, 0)`. Overview map displays the text clearly over land and water; Disasters > **Alien Invasion** menu item is **checked** | 10 distinct counts for pictures 0–9 including `602` | same |
| Second `menu aliens` while active | `602` tiles, **tile-for-tile identical** (no-op) | no-op | same |
| `SDI` | **0** Alien Tiles remaining | 0 remaining | same |
| `HIALIENS` | **640** Alien Tiles (496 land, 144 water); **exact tile-for-tile match** to group 14000 **entry 17** ("NO CHEATING") | 16 distinct counts for pictures 10–25 (437–1190) | same |
| `PAVEME` | 6 Daisies + 2 American Elms + 2 Blueberries → **10 Packed Earth (174)**; Gazebo (178) and Armadillo (101) untouched | all live daisies → Packed Earth; Gazebo untouched | same |
| `CATSNDOGS` | Audio spike at ~11,089 RMS (sound 4003); **1,837** new individuals placed across **170** distinct types (every type in 1–171 except Sedge 95 on rare shallow water); **0** Snapping Turtles (172 or 200) | 2,328–2,383 new individuals on all-land (100 % land vs reference's 72.3 % land → expected ~1,750–1,900), 165 types (no water plants), 0 Snapping Turtles | same (explained by water tiles) |
| `EMAIL` *(bonus, used for Step 11)* | Typed 10× with Gazebo rental entry 1 already accepted in mailbox: spawned `+160` visitors (`17 → 177`) cleanly | repeatable acceptance of all Yes/No messages | same |

### 9–10. Promotions (Duck → Owl) and Gazebo rental

| Item | Reference | Port (`promotion.sim`) | Verdict |
|---|---|---|---|
| **9a. Skink → Duck** | 7 good species × 2 individuals in all 6 categories (84 placed, 42 distinct types), 1 week elapsed, forced evaluation via Cattail terrain hint: delivered entry **26** ("Way to go!") + boss reminder 21; **`STAT +0x2b = 1`** | Duck at first evaluation in 100/100 | same |
| **9b. Double-load *I* quirk & Duck → Owl** | Identified 5 shrubs (`58, 61, 62, 63, 65` saved with `NSPC` bit 0 set in `OWL_SHRUB5C.prk`), then **restarted the game** (`I = 0`). **Load #1** (`I = 5`) + forced evaluation: stayed **Duck (`STAT +0x2b = 1`)** (entries 23, 20 arrived). **Load #2** (`I = 5 + 5 = 10`) + forced evaluation: promoted immediately to **Owl Class** — entry **29** ("Great job!"), Park Information screen shows **"Level: Owl Class"**, **`STAT +0x2b = 2`** | Owl at evaluation after 10 identifications when all 6 categories retain ≥ 5 species (36/100 with minimal species; 100 % with spares) | same (**double-load *I* quirk confirmed**) |
| **10. Gazebo rental accepted** | 16 Gazebos (`odds = 6/12`), forced evaluation #1 delivered entry **1** ("Outdoor weddings", $500). Pressing **Yes**: money `98,400 → 98,900` (**+$500**), Eco Awards `0 → 500` (**+$500**), visitors `1 → 17` (**+16** visitors around Gazebo `(51, 40)`), Gazebo `(51, 40)` `CRET` **state = `2`** (all other 15 Gazebos `0`), email marked `read = 1, accepted = 1` | matches `clock-and-money.md` ($500, 16 visitors), `events.md` §4.5, `visitors.md` §5 | same |

### 11. No Disasters (and trash/hydrant reminder check)

| Mode | Setup & duration | Reference result | Verdict |
|---|---|---|---|
| **No Disasters ON** (`STAT +0x29 = 0x02`) | `V = 177` visitors, `50` Campfires, `30` American Elms, `16` Gazebos, Rizzo off; ran **21 minutes** (250 game weeks, `step 21 → 271`, litter grew `0 → 810`) | **0** fires, **0** charred ground, **0** dumps, **0** kudzu, **0** aliens, **0** disaster emails | matches `hazards.md` §1 |
| **No Disasters OFF** (`STAT +0x29 = 0x00`) | Toggled off on the same park (`step 273`, `V = 177`, `50` Campfires, `810 → 1,223` litter); polled every 2 min | **Random fire within 14.8 min** (`+888 s`, `step 447`): **30** active fires, **295** Charred Ground tiles, **9** visitors vanished (`177 → 168`), litter burned (`1,223 → 1,179`), fire email **59** arrived | matches `hazards.md` §1 (capped fire pressure mean wait ~17 min) |
| **Trash / Hydrant reminders** *(bonus)* | Same 35+ minute run (~18 evaluations) with `V = 177`, `0` Trash Cans, `0` Fire Hydrants, `1,223` litter | **0** messages from entries **9–15** (while visitor-conditioned general emails `53` Overcrowding and `55` Trampling did arrive) | confirms `events.md` "facility total is always 0" quirk |

## Differences

### Spec questions

1. **Garbage Dump vanishes when eaten down to 0 health, and dump health recovery timing / rat survival (`hazards.md` §3, `animals.md` §9).**
   - `hazards.md` §3 states: *"Each week it regains its vigor in health, and garbage-eating
     animals that forage locally eat its health; reaching health 0 does not remove it."*
   - **Observed in two independent reference runs from `GD_10.prk` (10 dumps, 302 rats, No
     Disasters ON, no player actions):**
     - At step 19 (+1 week, `week_phase = 7`): all 10 dumps had dropped from `200` to
       `76–132` (exact multiples of 4: `-68` to `-124`, consistent with 17–31 rats eating
       4 health each).
     - Between step 19 and step 21 (+3 weeks): **4 of the 10 dumps completely vanished**,
       and all 25 of each vanished dump's footprint tiles had their occupied and developed
       terrain bits cleared (`0x31/0x39 → 0x01/0x09`). In run 2 (`GDT_1..6`), the four that
       vanished were the exact four dumps with the lowest health at step 19: `(26, 80)` at 76,
       `(41, 25)` at 84, `(39, 19)` at 96, and isolated `(72, 76)` at 96 (which had only 34
       rats nearby, so a single week's feeding is at most `34 × 4 = 136 < 200`!). In run 1
       (`GD_W10`), 3 of the same 4 vanished plus `(31, 27)` instead of `(39, 19)`.
     - All five dumps with health `≥ 120` at step 19 survived, and yet at steps 27 (`GDT_5`)
       and 42 (`GD_W20`) **all 6 surviving dumps suddenly read health `200`**, whereas at
       steps 19, 21, 22, 24, 29, 30 and 54 (all with `week_phase = 7`) they read `< 200`
       (`100–196`).
     - **Rat survival was correspondingly much lower than the port:** `302 → 112` (+12w) →
       `43` (+24w) → `19` (+36w) in run 1 (and `302 → 264` at +4w → `133` at +6w → `95` at
       +9w → `77` at +11w in run 2, with all 34 rats near vanished `(72, 76)` dead by +6w),
       far below the port's `293 → median 191 (range 152–226)` at 30 weeks.
   - **Questions for research:**
     1. Does bringing a Garbage Dump (type 189) to health 0 via local foraging actually remove
        the dump (and clear its 5 × 5 footprint), contradicting `hazards.md` §3?
     2. Why did an isolated dump with 34 rats (`-104`/week) drop from `200 → 96 → removed`
        between steps 18 and 21 (which is impossible if it regained `+200` every week before
        rats ate), and why did all surviving dumps read `< 200` at most `phase = 7` saves yet
        suddenly read `200` at steps 27 and 42? (Does Garbage Dump regain health in a
        different pass or less frequently than weekly, or does Rat foraging run after the
        dump's heal — and if so, how did 34 rats kill a 200-health dump?)

### Explained

1. **Kudzu slower early spread (15 at week 29 vs port 10–90 % band 29–95):** the initial kudzu
   in the reference run happened to land on the exact corner tile `(49, 29)` of the 12 × 12
   meadow, leaving 16 of the 25 tiles in its 5 × 5 spread box bare ground. After its 14-week
   corner wait, its spread rate (`3 → 39` over 24 weeks) matches the port.
2. **Garbage Dump rat high-*y* share (46.9 % vs port 60 %):** Dump 10 landed at `y₀ = 123`
   (clamping its entire high-*y* band `y₀ + 5…10` onto `y = 127`, level with the heap), and
   Dump 4 at `y₀ = 15` sat directly above Dump 3's 5 × 5 heap at `y₀ = 21` (blocking 25
   high-*y* tiles). Across unclamped/unblocked dumps, the `Δx ∈ [−5, 6]`, `Δy ∈ [−1, 10]`
   histogram matches the spec's 12 × 12 square.
3. **`CATSNDOGS` individual count (1,837 vs port 2,328–2,383) and species count (170 vs 165):**
   the reference park's map was 72.3 % land / 27.7 % water (port was 100 % all-land), so
   land-only species failed ~28 % more random tiles while water-only plants succeeded (adding
   5 water plant species to the 165 land species).

### Unexplained

None.

### Port bugs

None confirmed yet; if research confirms the Garbage Dump health-0 removal and/or healing
schedule in [Spec question 1](#spec-questions), the port's Garbage Dump handling will need a
matching fix.

## `.PRK` format findings (`docs/formats/prk.md`)

1. **`STAT +0x29` stores the "No Disasters" option (`u8`: `0x00` off, `0x02` on).**
   - Controlled diff of three saves made seconds apart while paused (`TEST1` on, `TEST2` off,
     `TEST3` on) changed **only** `STAT +0x20..+0x23` (RNG state), uninitialised bytes in
     `INFO`/`MAP `, and **`STAT +0x29`** (`0x02 → 0x00 → 0x02`).
   - Loading `TEST1.prk` restored the checkmark on Disasters > No Disasters.
   - Toggling `Options > Sound Off`, `Background Sounds Off`, and `Rizzo Off` changed **no**
     byte in `STAT` (all three stayed `STAT +0x28..0x29 = [0x07, 0x02]`).
   - `prk.md` currently reads `STAT +0x28` as a `u16` week phase (`7` between weeks, which
     printed as `519 = 0x0207` with No Disasters on). It is actually two `u8` fields:
     `+0x28` week phase (`0x07` between weeks; `0x00`, `0x01`, `0x04` mid-week) and `+0x29`
     No Disasters flag (`0x02` on, `0x00` off).
2. **`STAT +0x2b` confirmed as ranger class (`0` Skink, `1` Duck, `2` Owl).**
   - Previously unverified above `0` in `prk.md`. Controlled progression saves verified:
     `TEST1` (Skink) = `0`, `OWL_DUCK3` / `OWL_LOAD1` (Duck) = `1`, `OWL_LOAD2` (Owl) = `2`.
3. **Sapling-only tree identifications are not persisted in `NSPC`.**
   - Identifying Joshua Tree (present only as saplings, type 25) showed "Correct! Ranger O3C,
     your species list has been updated.", but saving immediately (`ID_JOSH.prk`) had **no**
     `NSPC` record with bit 0 set: only sapling `NSPC` type 25 (`flags = 0x10`) was written,
     with no mature type 27 record. Identifying single-stage shrubs (`58, 61, 62, 63, 65`)
     immediately persisted bit 0 (`0xd1`, `0xc1`) in `NSPC`.

## Also seen

- **Card strip remembers its last page and toggles closed on re-click:** clicking an already
  open category button closes its card strip; reopening a category remembers the last viewed
  page rather than resetting to page 0.
- **Map/computer edge scrolling on close:** `ref-driver`'s `CLOSE_POINT = (10, 400)` sits in
  the left-edge scroll zone during its 1 s post-close wait, nudging the view 1–2 tiles west
  when the computer closes. Harmless for `save` and `menu` (both ran ~110 times with zero
  failures), but scripted tile placement should re-read `origin` after `save`/`menu`.
- **Save RNG replay:** reloading the exact same `.PRK` save and triggering `menu fire` with
  identical timing reproduced the exact same 2-tile burn (`[(60, 39), (60, 40)]`) from the
  restored `STAT +0x20` RNG state.

## Tooling

- **`ref-driver save` and `ref-driver menu`** were verified live against the original game
  (~70 saves and ~40 menu invocations across `fire`, `kudzu`, `dump`, `aliens`, `no-disasters`,
  `pause`, `sound-off`, `background-off`, `rizzo-off`, `--in-computer`, `--stay`) with zero
  coordinate or timing failures.
- Scenario scripts in [`o3c/`](o3c/) for the port side; rerun with
  `sim-harness run docs/research/observations/o3c/NAME.sim --seed N --dump species|events`.

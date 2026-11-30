# Long observation runs (O4)

> Observed 2026-11-30 by task O4 (wave 3), on the implementation side: only the running
> original was observed, nothing here comes from its code. Reference installs
> `SIMPARK_REF=~/simpark-reference-o4` (run A) and `~/simpark-reference-o4b` (runs B1, B2):
> patched `SIMPARK.EXE` 1.0, windowed, Wine in headless gamescope. Screenshots and bursts
> were kept under those roots and deleted once inspected. Object-table facts quoted below
> (growth ages, attractions, prices) were read from the player's data with
> `park-tool objects`.

Measures the items that wave 2 left for long runs
([`parallel-work.md`](../../design/parallel-work.md), "Follow-ups carried into wave 3"): O2's
unreachable items in
[`verify-wave1.md`](verify-wave1.md) (gift units, promotions, the squirrel arrival, elm
growth), the mail odds of [`events.md`](../behaviour/events.md) §3, and open question 4 of
[`rizzo.md`](../behaviour/rizzo.md). Everything else seen on the way is recorded too.

## Summary

| Item | Verdict | Numbers |
|---|---|---|
| Mail odds, empty park (`events.md` §3) | **confirmed** | 52 messages in 136 evaluations, 0.38 ± 0.04 (spec 0.328); fully confirmed subset 30 in 83, 0.36 ± 0.05. Every entry seen is one the spec allows in an empty park. |
| Mail only at evaluations, first one at once (`events.md` How to verify 1) | **confirmed** | A message dated May '00 in all three program runs; in run A all 11 messages carry the date of one of the 2-minute evaluations. |
| Terrain hint forces an evaluation (`rizzo.md` §1, `events.md` §1) | **confirmed** | 109 of 109 watched hints were followed at once by a peek (the evaluation's appearance start). |
| Free-unit quirk (R1 How to verify 11, `objects.md` 12) | **confirmed exactly** | 40 free maples − 10 builds of the card page − 5 refused clicks = **25** free placements, then $50 each. |
| Late Yes (`events.md` How to verify 5) | **confirmed** | No, Back, reopen: Yes and No shown again; Yes then gave the gift. |
| Promotion Skink → Duck (`events.md` §3.1) and bonus timing (R1 How to verify 12) | **confirmed** | Delivered by the first evaluation after the criteria held ("Super job!", entry 27); Park Information said Duck Class and the Rizzo Award card ($0) was offered before the message was read; +$2,500 only when the message was left, once. |
| Squirrel arrival (`objects.md` How to verify 9) | **confirmed**, more precisely | 7 of 7 trials: a Tree Squirrel 3.5–4.9 s after planting one elm (the next weekly step), then one more species of the attraction chain each week. |
| Elm growth (`plants.md` How to verify 1, `objects.md` 10) | **confirmed** (ages); waits **longer** than 1-in-6 for poles (question) | Poles at ages 96–115 weeks (8 elms, none before 96); mature at 240–244 (5 elms). |
| No sapling seeds (`plants.md` How to verify 7) | **confirmed** | No new saplings in Dec '00 or Dec '01 (saplings only); the first ones in the first week of Dec '02, after the first poles. |
| Rizzo open question 4 | **answered: cycles are not rarer** | 7 ignored cycles starting at 240.6, 720.6, 1320.7, 1920.7, 2520.6, 3120.6 and 3720.6 s: evaluations 3, 7, 12, 17, 22, 27 and 32, as §1 predicts; six peeks each, except the one cut short by a fire. |
| Year-end with no visitors (R1) | **confirmed** | +$5,000 at each of 15 Januaries in run A. |
| Natural mail (run A) | **consistent** | 11 messages in 32 evaluations (0.34); every message dated at an evaluation. |
| Fire note and fire silencing Rizzo (`events.md` §3.3, `rizzo.md` §1) | **confirmed** | A random fire 3 s into cycle 6 stopped the peeks; "Fire help" came at the next evaluation. |

No spec was contradicted outright. One question was opened in `plants.md` (pole waits).

## Method

- **Three sessions.** At most two reference instances ran at once.
  - **Run A** (root `o4`): Easy, Mediterranean, a mostly-land generated map, ~63 minutes
    unpaused on the park view, with no input after the first 2½ minutes. Nine American Elms
    were planted at the start; Rizzo was left on and his peeks ignored.
  - **Run B1** (root `o4b`): Easy, Subtropical, an empty park, used for forced
    evaluations. It ended after about 20 minutes when gamescope's Xwayland crashed (see
    Tooling).
  - **Run B2** (root `o4b`, a new program run): the same set-up, then the free-unit test, the
    promotion and six squirrel trials, each in a new park.
- **Sampling.** `ref-driver sample` with the new watched regions (see Tooling): run A every
  1 s with a region on each elm, on the left-edge peek area (`0,146,80,200`), the bottom peek
  (`288,396,64,84`) and the mail flag (`0,436,40,40`); runs B every 0.5 s with the last three.
  A peek shows as a change of 10,000–11,700 pixels in the left region or 4,500–5,400 in the
  bottom one; nothing else in an empty park changes those regions that much.
- **Forced evaluations.** `rizzo.md` §1 says that three refused placements in a row on land
  with the same tile state raise a terrain hint, and that a pending hint makes the game
  evaluate at once (with the mail step, Rizzo being idle) and start an appearance. With the
  Cattail card (shallow water only) selected, one cycle was: three clicks on the same land
  tile, 3.6 s for the peek to play, then Options › Rizzo Off and Options › Rizzo On (which puts
  the try back to idle). One cycle took 7.2 s of real time. Every evaluation resets the
  two-minute clock, so no natural evaluation fell between cycles. Each cycle was checked
  against the sampler: a peek within the cycle means an evaluation was made.
- **Counting mail.** The PDA Email page was photographed after each batch of 20 cycles. New
  messages are the rows above the previous batch's top row (the list is newest first; no batch
  brought 19 or more). Subjects were matched to entry numbers with `park-tool text pda 7
  16000`.
- **Weeks.** Week numbers count from the first week of May '00. Within a month the week is
  taken from the time since the month's first sample, in quarters of that month's measured
  length (which absorbs Rizzo's stalls). Planting weeks have ±1 week of uncertainty, because
  the month boundaries before sampling began were inferred from the start time.
- **Arrivals.** After planting, the park map was opened at once and burst at 4 frames a second
  for 30 s; a new mammal dot (map colour (119, 47, 95)) marks an arrival. The Park Census
  named the species afterwards.

## 1. Mail odds (`events.md` §3)

**Census.** An empty park (no individuals, no visitors, no structures): *N* = 0, *V* = 0,
*g* = *h* = *t* = *p* = 0, and *D* = *I* = 0 (new program run). Rizzo's evaluations don't need
the park view, but all cycles were run on it. By the spec, the promotion and gazebo sources
can't send, the boss reminders can't (*D* ≤ 3, *N* ≤ 10), and general mail sends with
probability ½ · (½ · 18/23 + ½ · 18/34) = **0.328** per evaluation: group A 0.196 (entries
36–52 and 56), group B 0.132 (71, 72, 84, 87–99, 101, 102).

| Batch | Evaluations | Confirmed by a peek | Messages | Group A | Group B |
|---|---|---|---|---|---|
| B1: start, first hint, hint at Rizzo On | 3 | 2 (the start one by rule) | 2 | 2 | 0 |
| B1 batch 1 | 20 | 20 | 6 | 0 | 6 |
| B1 batch 2 (tool lost: natural evaluations only) | 2 | by timing | 2 | 2 | 0 |
| B1 batch 3 (sampler stopped after 12) | 30 | 12 | 13 | 8 | 5 |
| B2: start and c1 (sampler stopped after 7) | 21 | 7 | 7 | 5 | 2 |
| B2 c2 | 20 | 20 | 9 | 6 | 3 |
| B2 c3 | 20 | 20 | 6 | 4 | 2 |
| B2 c4 | 20 | 20 | 7 | 4 | 3 |
| **All** | **136** | 101 | **52** | **31** | **21** |
| **Fully confirmed** (B1 first row and batch 1, B2 c2–c4) | **83** | 82 | **30** | **16** | **14** |

- **Rate.** All: 52/136 = 0.382 ± 0.042 (one standard error), 1.3 SE above 0.328. Fully
  confirmed: 30/83 = 0.361 ± 0.053, 0.6 SE above. Group A: 31/136 = 0.228 (spec 0.196);
  group B: 21/136 = 0.154 (spec 0.132).
- **The "no redraw" rule.** If a failed entry condition were redrawn instead of sending
  nothing, each group would send every time it is picked (0.25 each, 0.5 in all): 68 messages
  would be expected, not 52 (2.7 SE off), and 34 from group B, not 21 (2.6 SE off). The data
  favour the spec.
- **Entries.** Group A seen: 37 ×2, 40, 41 ×5, 42 ×2, 43 ×3, 44 ×2, 45 ×2, 46 ×2, 47 ×2, 49,
  50 ×2, 51 ×3, 52 ×2, 56 ×2. Group B: 71 ×3, 72, 84, 87, 89, 90 ×2, 91 ×2, 93 ×2, 95, 96,
  98 ×3, 99, 101, 102. Every one is in the spec's always-sent lists; none of the conditioned
  entries (53–55, 57, 58, 69, 70, 73–83, 85, 86, 100) and nothing from the other sources came.
  41 "Lots of maples" five times is the largest count (expected 1.7 per entry); with 18
  entries in play the largest count reaching 5 is not unusual.
- **Gifts.** 7 of 136 evaluations brought a gift (41 ×5, 44 ×2): 0.051, spec 5/92 = 0.054.
  40 "Bighorn sheep" came once, with no Yes/No buttons, as the spec says.
- **First evaluation.** Both program runs got a message dated May '00 from the start
  evaluation ("Dinner plans?", "Possum problems").
- **Mailbox order and flag.** New mail was always on top; a gift or a camping message showed
  the needs-an-answer envelope (sprite 312) until read. The new-mail flag can't be counted by
  sampling: it toggles every 500 ms, and a 1 s or 0.5 s sampler aliases with it.

Natural evaluations in run A: see [§7](#7-run-a-natural-evaluations).

## 2. Free units (R1 How to verify 11 and 12; `objects.md` How to verify 12)

Run B2, after accepting "Lots of maples" (40 Red Maple). Red Maple is on the second tree page.

1. Trees opened (page 1, no Red Maple), page down (page 2 built: Red Maple shows "Red Maple
   ($0)", Ponderosa Pine "$50"), then up and down nine more times: **10 builds** of page 2.
2. Red Maple placed on free land: 5 placements, then **5 clicks on an occupied tile** (a
   maple; silent, nothing placed), then placements on 37 more free tiles, reading the money
   after each click.

Result: placements 1–25 cost nothing, placement 26 cost $50, and so did every later one (money
100,000 → 99,150 after 42 maples). The census then listed Red Maple (42), so every placement
succeeded. 40 − 10 − 5 = 25: each build of the page holding the card used one unit, and so did
each refused click. Both halves of the quirk are confirmed; building page 1 (ten times) used
none.

**Late Yes** (`events.md` How to verify 5): on a gift, No hid the buttons; Back put the red
check in the Read column and removed the envelope; reopening showed Yes and No again, and Yes
then set the gift.

## 3. Promotion and bonus (`events.md` §3.1, R1 How to verify 12)

Run B2, Subtropical, after the free-unit test (WARBUCKS for money).

- **First try.** Three or more green-framed species per category bought one individual each.
  The census a minute later had lost several of them (eaten or starved: a Bobcat, Bison and
  others had arrived). Two natural evaluations in that time sent no promotion: flowers were
  down to two counted species.
- **Second try.** On fresh land: 3 tree species × 2, 4 shrubs × 3, 4 flowers × 3, 4 reptiles
  × 2 (mammals and birds were already plentiful), then at once a forced evaluation.
- **That evaluation** (Apr '03) delivered two messages: 27 "Super job!" (Skink → Duck,
  "promoting you to a Duck level ranger and awarding you a $2,500 bonus") and 23
  "Identification check" (boss reminder: *N* > 10 and *I* = 0).
- **Class at delivery.** Before the message was opened, Park Information read "Level: Duck
  Class", and People Stuff page 2 ended with **Rizzo Award ($0)** (price 0 in the object
  table).
- **Bonus.** Money 101,805 after delivery and with the message open; 104,305 after closing
  the PDA from the message (+$2,500); reopening and leaving it again changed nothing.

The Duck → Owl step needs ten identifications and was not attempted.

## 4. Arrivals after planting one elm (`objects.md` "Attraction and arrivals", How to verify 9)

American Elm attracts Tree Squirrel, which attracts Weasel, then Bobcat, Cougar, Wolf and
Black Bear (object table). Seven trials, each a fresh park with no animals: run A (map opened
0.4 s after planting) and six new Mediterranean parks in run B2 (map opened at once).

| Trial | Squirrel | Weasel | Bobcat | Cougar | Wolf | Census 25–30 s later |
|---|---|---|---|---|---|---|
| A | 4.9 s | 10.2 s | — (burst ended at 15 s) | | | Tree Squirrel only, 98 s later |
| B2-1 | 4.0 | 9.0 | 14.3 | 19.3 | 24.5 | Black Bear, Bobcat, Cougar, Tree Squirrel, Wolf |
| B2-2 | 4.5 | 9.8 | 15.0 | 20.0 | 25.0 | the same |
| B2-3 | 3.8 | 8.8 | 14.0 | 19.0 | 24.3 | the same |
| B2-4 | 4.0 | 9.0 | lost | | | Tree Squirrel |
| B2-5 | 4.0 | 9.0 | 14.3 | lost | | Bobcat, Tree Squirrel |
| B2-6 | 4.0 | 9.0 | lost | | | Tree Squirrel |

(Seconds after the planting click; the burst's first frame was 0.25 s after it.)

- The squirrel came at the **first weekly step after planting** every time, on a random tile
  (scattered positions on the park map). The trials were scripted, so the planting fell at
  about the same point of the week each time; the spread of 3.8–4.9 s is not the full 0–5 s
  range a random planting time would give.
- Each arrival queued the next type, which arrived **one week later** (5.0–5.3 s apart), as
  the stack queue of `objects.md` says. A chain stopped when an arrival was lost (three of the
  six B2 trials; a land animal drawn onto water is lost). Trial 4's map was about 29 % water,
  the others 5–12 %, so with four more arrivals to land, three broken chains are not unusual.
- The Weasel was gone from every census 25–30 s after its arrival (starved or eaten); the
  bigger predators were still there, the Bobcat marked starving.

## 5. Elm growth and seeding (run A)

Mediterranean (low 30 °F, high 87 °F, moderate rain) never takes an elm below its cold limit
(0 °F), and the elm card was green, so the only health losses could come from animals. Nine
elms on a lattice three tiles apart (no two within each other's 5 × 5 spacing square): e4
planted in week 8, the other eight in week 25 (±1). A growth shows as one tree's region
changing by 3,000–11,000 pixels in one sample while the others don't; season changes move
all of them at once.

| Elm | Planted (week) | Pole (week, age) | Mature (week, age) |
|---|---|---|---|
| e4 | 8 | 119, **111** | 252, **244** |
| e6 | 25 | 121, **96** | 269, **244** (largest change at that step) |
| e9 | 25 | 122, **97** | — |
| e5 | 25 | 125, **100** | 266, **241** |
| e3 | 25 | 131, **106** | 265, **240** |
| e7, e8 | 25 | 136, **111** (both in the same week) | one of them at 267, **242** |
| e2 | 25 | 140, **115** | — |
| e1 | 25 | hidden behind e4's pole | — |

The mature attributions for weeks 265–269 come from screenshots and are less certain than the
poles (the crowns overlap); the ages are certain: four elms planted in week 25 turned mature
in weeks 265, 266, 267 and 269.

- **Growth ages: confirmed.** No pole before age 96 (the first came at exactly 96), no mature
  tree before 240 (the first at exactly 240). The data's growth ages are 96 and 240 for the
  elm stages.
- **Pole waits are long.** Past the first eligible week the eight poles waited 0, 1, 4, 10, 15,
  15, 15 and 19 weeks: 79 in all. At full health with a 1-in-6 chance per week the expected
  total is 40 (standard deviation 15.5), so 79 is 2.5 SD high (about 1 % chance). Tree
  Squirrels arrived in week 9 and multiplied (a dozen or more on screen by year 5, 136 in the
  census at the end); the squirrel's diet and the elm's food groups share a group in the
  object table, and a grazed sapling at 30 of its 40 health or less can't grow. That would explain the waits but was not
  measured (Question 3 in `plants.md`). The mature waits (4, 0, 1, 2 and 4 weeks) are normal
  for 1 in 6.
- **No sapling seeds: confirmed.** Elm poles and mature trees breed in December (breeding
  months 0x800). No new saplings appeared in Dec '00 or Dec '01, when all nine were saplings;
  the first seedlings appeared in the first week of Dec '02, when three poles existed, around
  them. By year 6 the view was a forest of mature elms and seedlings.

## 6. Rizzo's peek cycles (`rizzo.md` §1, open question 4)

Run A, park view throughout, no click on any peek. Times after the click on Start Game:

| Cycle | First peek | Predicted (evaluation × 120 s) | Peeks | Sides (B bottom, L left) |
|---|---|---|---|---|
| 1 | 240.6 s (Apr '01) | 3rd: 240 | 6, 6 s apart | B L L L L L |
| 2 | 720.6 s (Mar '03) | 7th: 720 | 6 | L L B B L B |
| 3 | 1320.7 s (Aug '05) | 12th: 1320 | 6 | L L L L B L |
| 4 | 1920.7 s (Jan '08) | 17th: 1920 | 6 | L L B B L B |
| 5 | 2520.6 s (Jun '10) | 22nd: 2520 | 6 | B B L L L L |
| 6 | 3120.6 s (Oct '12) | 27th: 3120 | **1**, then a fire | L |
| 7 | 3720.6 s (Apr '15) | 32nd: 3720 | 6 | B L L B L L |

- The intervals are 3, 4, 5, 5, 5, … evaluations, as §1 says for ignored tries (*k* from 3 up
  to 5). The evaluation clock shows no drift over an hour: every cycle started 0.6–0.7 s after
  a multiple of 120 s.
- **Fire.** A random fire appeared on screen at 3123.6 s, 3 s after cycle 6's first peek; no
  further peek came (§1: any fire forces the try back to idle). It burnt out by 3185 s. Cycle
  7 still came at evaluation 32, five after 27: an abandoned try leaves *k* unchanged, unlike
  six ignored peeks.
- In "six years" of game time (about 24 minutes) there are three cycles, 18 peeks. O2's "twice
  in about six years" counted only some left-edge peeks; the cycles are not rarer than §1
  predicts. **Open question 4 is answered.**
- **Stalls.** Years without a cycle took 244–245 s (eight measured); the years holding
  cycles 2–5 took 257, 258, 257 and 258 s, so six peeks cost 12–13 s, about 2.1 s each, within
  §12's 1.2–2.75 s. Cycle 1 (nine saplings, an almost empty park) lengthened Apr '01 to 25 s
  and May '01 to 29 s, +14 s in all. Ordinary months took 20–21 s.
- Peek sides were drawn per peek (both sides within one cycle), as R10 observed.
- With forced evaluations (runs B) every hint gave a peek within 0.5 s of the third click,
  bottom or left with no pattern: 109 peeks for 109 watched hints.

## 7. Run A natural evaluations

Run A's mailbox was read at the end (3,804 s after Start; 32 evaluations, at 0.6 s and every
120 s after). It held 11 messages, each dated with the game date of one evaluation:

| Evaluation | Date | Entry |
|---|---|---|
| 1 (0.6 s) | May '00 | 44 "Free shooting stars" (a gift) |
| 4 | Oct '01 | 39 "Aspen bumper crop" (a gift) |
| 9 | Feb '04 | 97 "Josette" |
| 14 | Jul '06 | 89 "Vitamins" |
| 17 | Jan '08 | 91 "Possum problems" |
| 18 | Jun '08 | 36 "Ponderosa pines" (a gift) |
| 19 | Dec '08 | 43 "The slave driver" |
| 28 | Apr '13 | 59 "Fire help" |
| 29 | Oct '13 | 101 "Don't worry" |
| 31 | Oct '14 | 49 "Graffiti alert" |
| 32 | Apr '15 | 54 "Non-native plants" |

- 11 of 32 = 0.34 ± 0.08. The park was not empty (at the end: American Elm stages, Tree
  Squirrel, Weasel, Black Bear; *N* ≤ 10, no visitors), so the spec's rate is a little above
  the empty park's 0.328 (entry 54 also qualifies once a well-suited species is present).
- **Only at evaluations.** No message carries a date between two evaluations; the 2-minute
  clock held over the hour (`events.md` How to verify 1).
- **Disaster note.** The fire started 3 s after evaluation 27 and was out before evaluation
  28, which still sent 59 "Fire help" (the pending note, sent with the general-mail coin flip
  once the fire is over; `events.md` §3.3; `hazards.md` How to verify 10).
- **54 "Non-native plants"** came in a park whose only plants were well-suited elms, as the
  "backwards" quirk of `events.md` says.
- Run A never got a promotion (one counted plant species), as expected.

## 8. Also seen

- **Year-end.** Run A had no visitors (no structures): money rose by exactly $5,000 at every
  January (15 of 15).
- **Year length.** 244–245 s for a year without peeks, from a park of nine saplings to one of
  hundreds of plants and over a hundred animals (240 s would be 5 s weeks exactly).
- **Rizzo Off.** The Options menu item stays "Rizzo Off" with no check mark when he is off.
  Switching him back on with a terrain hint still pending (refusals made while he was off)
  gave a peek 2.75 s later, i.e. the pending hint is acted on when he returns.
- **Drop-down menus seem to hold the clock.** Twenty forced cycles (144 s real, 28 s of it in
  menus and 40 s in peeks) moved the date only four to five months. Not measured on its own.
- **Crashes.** Run B1 ended when gamescope's Xwayland broke ("failed to write to Xwayland fd:
  Broken pipe", then "X11 I/O error … Aborting"), after about 19 minutes, most of them with a
  click every 0.35 s; run A, with no input, ran an hour without trouble.

## Questions opened

| Spec | Question | Subject |
|---|---|---|
| `plants.md` | 2 | Elm poles waited 2.5 SD longer than 1 in 6 predicts; is grazing by Tree Squirrels enough to explain it? |

## Tooling

- **`sample --region name=x,y,w,h`** (repeatable) adds a column per region with the number of
  pixels changed since the previous sample, and **`--changed-shots`** keeps only the
  screenshots where a region changed. The region columns alone found peeks, season changes
  and tree growth. In run A the saving was small (0.66 GB for 3,629 samples) because once
  squirrels multiplied some elm box changed nearly every second; regions over quiet ground
  (mail flag, peeks) keep runs small.
- **Capture robustness.** A drop-down menu closing between `QueryTree` and the following
  requests made `GetWindowAttributes` or `TranslateCoordinates` fail with a Window error, which
  ended two sample runs. The overlay compositing and the game-window search now skip a window
  that vanished, and `sample` skips (and notes with a `#` line on stdout) a sample whose
  capture fails while the game is still alive.
- **Forced evaluations** (three refused Cattails, then Rizzo Off and On) give an evaluation
  every 7 s instead of every 120 s. Opening the PDA drops the selected card, so it must be
  reselected after each mailbox check (B1 batch 2 lost its forced evaluations that way).
- Not solved: the new-mail flag aliases with any sampling interval that is a multiple of
  500 ms; sample at an odd interval (e.g. 0.3 s) to see its flashes.

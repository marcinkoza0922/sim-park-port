# Clock and money: behaviour spec

> Provenance: research task R1; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes, English
> retail); 2026-11-29.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: spec review (wave 1), 2026-11-29.

## Summary

The park runs on a calendar of **48 steps per year**: 12 months of 4 quarter-month steps
("weeks" below). A new week can start at most once every **5 seconds** of real time, so a game
month takes about 20 s and a year about 4 minutes. There is no speed setting, only pause. Money is a
single whole-dollar balance. It goes down only when the player buys plants, animals or "people
stuff", and up through a yearly grant, a yearly visitor income, and email events (ranger
promotion bonuses, gazebo rentals). A purchase that costs more than the balance is refused, so
money never goes below zero and there is no debt or bankruptcy.

## Data it reads

| What | Where | Interpretation |
|---|---|---|
| Purchase price of each plant, animal and people-stuff item | object table, `SIMPARK.SPD` type 3 group 1 (the price field; R4 / `objects.md` defines the record) | whole dollars; the card shows it as `Name ($price)` |
| Email texts that mention money | `COMPUTER.SPD` type 7 group 16000, entries 0–102 (resource ID = 16000 + entry index) | display text only. The money each email moves is **hard-coded** (table in [Email money](#email-money)) and doesn't always match the text |
| Season indicator icons | `SIMPARK.SPD` type 0 group 50, entries 10–13 (resource IDs 60–63) | entry 10 leaf and bud (spring), 11 sun (summer), 12 maple leaf (autumn), 13 snowflake (winter) |
| Month names, budget panel labels | hard-coded strings (also the game's visible text) | "January"…"December", short forms "Jan"…"Dec" |
| Starting money, yearly grant, climate temperatures | hard-coded (tables below) | |

No INI key affects time or money. The keys read under `[Options]` are `NoBackgroundMusic`,
`NoSound`, `RunInWindow`, `WindowWidth` and `WindowHeight` (confidence: medium-high, from the
executable's strings).

## Behaviour

### Calendar

The game keeps one counter, the **step** *s* (a non-negative integer). It never resets, and
everything else is derived from it:

- step within the year: *t* = *s* mod 48 (0…47)
- month index: *m* = ⌊*t* / 4⌋ (0 = January … 11 = December)
- week within the month: *w* = *t* mod 4 (0…3)
- year number: *y* = ⌊*s* / 48⌋. The first year is **year 0**.

**New game:** *s* = 17, i.e. year 0, May (*m* = 4), week 1, the second quarter of May.
(confidence: high)

**Date display:** the park view shows the short month name and a two-digit year:
`May '00`, `Jan '01`, … (`'%02d` of *y*). Email dates use the form `May. '00` (short name, a
full stop, the two-digit year). (confidence: high)

**Budget panel year:** the title "Budget For Year %d" shows *y*, so the first panel reads
"Budget For Year 0". (confidence: high)

**Seasons.** There are two independent season notions:

1. **Season indicator** (the icon in the park view), a pure function of *t*:

   | *t* range | Calendar position | Icon |
   |---|---|---|
   | 10–21 | 3rd week of March to 2nd week of June | spring (leaf and bud) |
   | 22–33 | 3rd week of June to 2nd week of September | summer (sun) |
   | 34–45 | 3rd week of September to 2nd week of December | autumn (maple leaf) |
   | 46–47 and 0–9 | 3rd week of December to 2nd week of March | winter (snowflake) |

   Formula: icon = winter if *t* < 10, otherwise icon index ⌊(*t* − 10) / 12⌋ with
   0 = spring, 1 = summer, 2 = autumn, 3 = winter. The icon is refreshed when *t* changes.
   (confidence: high for the thresholds, medium for the icon names, read from the icon shapes)

2. **Temperature and vegetation state**, recomputed at the start of every week from the
   park's climate (see [Climate temperature](#climate-temperature)). These drive how the park
   looks and sounds. They are described here because the calendar drives them; how they are
   drawn belongs to R2.

### Climate temperature

Each climate has a yearly low *L* and high *H*, stored as °F + 50 (table under
[Constants](#constants)). At the start of each week the current temperature *T* (same units)
is:

- for *t* < 24 (January to June): *T* = *L* + ⌊(*H* − *L*) · *t* / 24⌋
- for *t* ≥ 24 (July to December): *T* = *L* + ⌊(*H* − *L*) · (48 − *t*) / 24⌋

So the coldest point is the first week of January (*T* = *L*), the warmest is the first week of
July (*T* = *H*), and the curve is a symmetric triangle. Displayed °F = *T* − 50.
(confidence: high)

**Vegetation state** has three values, computed at each climate update by the rules below.

**Before a park's first climate update** (0–5 s after the park view opens), the vegetation
state, the temperature *T* and the cold level are whatever the session's single park record
holds. Neither Park > New nor starting a park resets them:
- The first park after launch holds green, *T* = 0 (as stored, i.e. −50 °F) and cold level 0.
- Any later new park shows the previous park's values, for example winter vegetation, bare
  trees and snow in May after a December park.
- A loaded park gets its saved vegetation state and *T*, but keeps the previous cold level.

(corrected 2026-11-30, cross-check with R12: was "a new park starts as green until the first
climate update")

The rules:

- January to June (*t* < 24): **green** if *T* > 90 (above 40 °F), otherwise **winter**.
- July to December (*t* ≥ 24): **winter** if *T* < 80 (below 30 °F); **autumn** if
  80 ≤ *T* < 100 (30–49 °F); **green** if *T* ≥ 100 (50 °F or more).

So in the first half of the year a park goes straight from winter to green, with no autumn
colours. Warm climates whose temperature never drops below the thresholds stay green all year.
When the state changes, the whole park view is redrawn and the background ambience is
re-evaluated. There is only one music track, the file `BACKGND.DWD`, looping whatever the
season. Winter is a separate mode internally with no audible difference. Only fire adds
anything: sound 2005 loops on top of the music while any fire exists. See `interface.md`,
Questions 26. (corrected 2026-11-30, cross-check with R12: was "one track for winter, another
otherwise, a third while certain disasters are active")
(confidence: high for the thresholds; medium for the meaning "green / autumn / winter", inferred
from the thresholds and from how it is used by the drawing code)

**Cold level** (0–3), also recomputed every week:
level = clamp(trunc((82 − *T*) / 12), 0, 3). Here 82 is 32 °F, so level 0 means above 20 °F,
1 means 9–20 °F, 2 means −3 to 8 °F, and 3 means −4 °F or below. A change triggers a redraw.
It selects one of four sets of terrain graphics, probably frozen water or snow cover; R2 should
confirm. (confidence: high for the formula, low for the meaning)

### Real-time pacing

- **Frames.** The game redraws on a fixed 125 ms frame (8 frames/s). Once a frame's 125 ms are
  up, it runs a batch of simulation work and starts the next frame. (confidence: high)
- **Week length.** A week's simulation work runs in a fixed order (below). The next week may not
  *start* until **5000 ms** after the current week started. The work itself is spread over
  frames at a limited rate (next bullet), so it takes about 4–5 s of real time on *any*
  machine, or a little less (about 3.9 s) in a very full park outside a month's first week. A week therefore lasts max(5 s, time to finish its work), which
  is 5 s in practice. The first week of a month has the most work and can run to about 5.1 s in
  a park holding nearly every species. So **one week ≈ 5 s, one month ≈ 20 s, one year ≈
  240 s**. (confidence: high for the 5000 ms floor, medium for the work-time estimates)
- **Work batching (original only).** The work for one week is split into small units:
  - 1 unit for the climate update and 1 for each of the two park-wide updates;
  - for passes A–D, 1 unit per species present in the park, plus about 1 extra unit per pass.
    Species with no individuals are skipped at no cost, except possibly the first one drawn;
  - for the final pass, 1 unit for **every** object-table record (207 in the retail data),
    whether or not it is present.

  That is roughly *U* = 213 + 2*P* + *P*<sub>B</sub> units per week, plus *P* + 1 in the first
  week of each month, where *P* is the number of species present and *P*<sub>B</sub> the number
  of those in pass B's category (trees; corrected 2026-11-30, cross-check with R5).
  - **Units per frame.** Each 125 ms frame runs min(*r* · *k*, *W* + 208) units, where
    *r* = ⌊(*W* + 247) / 40⌋ and *W* = Σ over species present of 4 (trees, pass B's category;
    corrected 2026-11-30, cross-check with R5) or 3 (all others). *k* is the catch-up factor: *k* = ⌈*d* / 125⌉, where *d* is
    the whole number of milliseconds past the frame's 125 ms deadline at the moment the work
    runs. Work only runs once the deadline has passed, so *d* ≥ 1 and *k* ≥ 1. *k* is 1
    normally (*d* ≤ 125) and larger after a slow frame or a stall. (corrected 2026-11-30,
    cross-check with R10: *k* > 1 only when the frame's own work and redraw run past its
    deadline. A stall elsewhere in the main loop, after the frame's work was done (Rizzo's
    peeks and appearances; probably other blocking loops too), is followed by a pass that only
    re-arms the deadline at now + 125 ms, so the stalled time is lost, not caught up;
    `rizzo.md` §12.)
  - **Rate updates.** *W* and *r* are recomputed on a free-running 5-second cycle that starts
    when the program starts. At a recompute when the clock is **not** running (paused, or no park
    open), *r* is set to 0. See [Starting and resuming the clock](#starting-and-resuming-the-clock).
  - **Examples.** Empty park: *r* = 6, *U* ≈ 213, work ≈ 4.5 s. Very full park (*P* ≈ 200):
    *r* ≈ 22, *U* ≈ 680 (≈ 880 in a month's first week), work ≈ 3.9 s (≈ 5.1 s).
  - **A port need not reproduce the batching:** run each week's work at once, increment the
    step about 4.5 s after the week starts (or at once, if exact date-change timing doesn't
    matter), and start the next week 5 s after the previous start.

  (confidence: medium for the constants and unit counts)

**Order of events in one week** (the step counter *s* is incremented at the end; saved-park
`STAT` weekly pass phase numbering 0–7 added 2026-11-30, R15; confidence: high):

| Phase | What runs |
|---|---|
| 0 | Wait until at least 5000 ms after the previous week started, then run the **climate update** (recompute *T*, vegetation state and cold level for the current *t*). Also the initial state of a new park and the idle state between weeks. |
| 1 | **Pass A** (health & feeding) over every present species in random order. |
| 2 | **Pass B** (tree growth; [`plants.md`](plants.md)) over present tree species only, in random order. |
| 3 | **Pass C** (monthly reproduction) over present species in random order — runs **only in the first week of each month** (*w* = 0, i.e. (*s* mod 48) mod 4 = 0), otherwise skipped straight to phase 4. |
| 4 | **Pass D** (aging & old-age death) over every present species in random order. |
| 5 | **First park-wide update**: ages every visitor by 1 week with a 2% chance each to drop Garbage, then updates every Garbage item (cleared near trash cans, or 1% chance to spawn a Rat). |
| 6 | **Second park-wide update**: places one queued arrival from the deferred-spawn queue (if non-empty), spawns 0–2 jumping fish (types 206–207) on visible water tiles, and rebuilds the 4×4-tile regional density tables and food-web supply/demand totals. |
| 7 | **Final per-species pass** over all 207 object-table types in random order (population history sample & cause-tally fold). When all 207 types finish, the phase wraps from 7 back to 0, *s* ← *s* + 1, if the new *s* is a multiple of 48 (first week of January) the **year-end budget** (below) runs immediately, and the 5000 ms floor is armed. (Because phase 7 holds 207 work units vs only a handful for phases 0–6 in a small park, saves made during a week's ~4.5 s work window almost always record phase 7.) |

Because of the batching, the step increment at the end of phase 7 (when the date display changes)
comes about 4–5 s *after* phase 0 of the same week, close to the end of the 5 s window, not at
its start.

The contents of the passes belong to other subsystems (growth, animals, visitors). For this
spec, what matters is that monthly logic runs on week 0 of each month, and that the year-end
runs after the last week of December and before the first January climate update.
(confidence: high for the order and the monthly gating, and for pass B covering trees only;
corrected 2026-11-30, cross-check with R5)

**Display refresh:** the money and date shown in the park view are polled every frame and
redrawn when the balance or *t* changes. (confidence: high)

### Game speed and pause

- **No speed control.** No speed menu item, INI key or command was found. The clock always runs
  at the pacing above. (confidence: medium-high)
- **Pause** toggles the clock. While paused, no simulation work runs. The week timer keeps
  measuring wall-clock time from the week's start, so the pause counts toward the 5 s floor.
  On resume, work may wait up to 5 s before restarting; see
  [Starting and resuming the clock](#starting-and-resuming-the-clock). The random disaster rolls, made every 5 s of real time, are also suspended.
  Animation updates tied to the simulation stop: creature movement (animals, visitors) and
  facility animations stop from the very next frame, and restart together with simulation work
  after resuming (at once, or 0–5 s later; see below). They do not wait for a week's 5 s
  floor: they keep running after a week's work is done. (corrected 2026-11-30, cross-check
  with R7; confidence: high) The park view stays interactive. (confidence:
  medium-high for the toggle; medium for which menu item issues it, assumed to be "Pause" on the
  top menu)
- The clock is stopped while a park is being created or loaded, and starts running when the
  park view opens (new game) or after a successful load. (confidence: medium-high)
- Opening the PDA (or the About box) does not pause the clock: the weekly work is driven by the
  program's timer whatever screen is up (answered 2026-11-30, R11; `pda.md` §2; O2 measured it
  running with the PDA open). Modal dialogs and losing window focus do stop it: see the next
  bullet (corrected 2026-11-30, cross-check with R12: was "not established here").
- **Background and modal dialogs** (answered 2026-11-30, R12): the game only runs its frames
  while its window is the active application. Losing activation (another program in front,
  or the window minimised) suspends everything the frames drive: weekly work, the date,
  creature and facility animation, the disaster rolls, the email check, ambient calls, Rizzo's
  timers and the compass. Only window messages are still handled. Regaining activation resumes
  on the next frame. As with Rizzo's stalls (Q9), the time spent in the background is **not**
  caught up, but it counts toward the current week's 5 s floor. A modal dialog (file dialogs,
  message boxes such as the Exit question) blocks the same loop, with the same effect. A port
  should pause the clock and all game-time effects while it is in the background, and while
  its own modal dialogs are open. (confidence: high for the mechanism; matches the observation
  of task 2G (`docs/research/observations/verify-wave1.md`, R1 item 13): May '00 held for 33 s
  after `ref-driver focus-out`. Also matches O2's on dialogs.)

#### Starting and resuming the clock

When the clock starts (park view opened for a new or loaded park) or is unpaused, simulation
work resumes at the next tick of the free-running 5-second rate cycle. That is **0–5 s later**,
depending on where the cycle happens to be. The exception is unpausing before any tick has
passed during the pause: the rate was never zeroed, so work resumes on the next frame. The
first week of a new or loaded park begins with that first unit of work; there is no extra 5 s
wait, because the week timer is already in the past. (confidence: medium-high)

A port can start the first week as soon as the park view opens. The 0–5 s jitter is an artefact
and is not worth reproducing.

### Money

The balance *M* is a signed 32-bit whole-dollar value. The budget panel also keeps seven
per-year amounts:

| Panel line | Meaning |
|---|---|
| Balance from last year | *M* at the moment of the last year-end, before that year's income |
| Tax Revenue | yearly grant |
| Park Revenue | yearly visitor income (and, in year 0, the starting money) |
| Eco Awards | money received through email events this year |
| Plants | spent on plants this year |
| Animals | spent on animals this year |
| People Stuff | spent on people stuff this year |

Panel totals: **Total Earned** = Tax Revenue + Park Revenue + Eco Awards; **Total Spent** =
Plants + Animals + People Stuff; **Current Money Available** = *M*. Amounts are shown with
thousands separators (`15,000`). (confidence: high)

#### Starting money (new game)

| Difficulty (setup screen) | Starting *M* | Yearly Tax Revenue |
|---|---|---|
| Easy | 15,000 | 5,000 |
| Medium | 10,000 | 4,000 |
| Hard | 5,000 | 3,000 |

All hard-coded. Easy is the preselected default on the difficulty screen. At a new game:
Balance from last year = 0, Tax Revenue = 0, **Park Revenue = the starting money**, and all
other lines are 0. So the year-0 panel shows the starting money as earned park revenue.
(confidence: high)

#### Year-end (each time *s* becomes a multiple of 48)

In this order:

1. Balance from last year ← *M*.
2. Tax Revenue ← *G*, the yearly grant for the difficulty (table above).
3. Park Revenue ← 10 · *V* mod 65,536, where *V* is the number of visitors walking the park
   at that moment; visitors inside facilities aren't counted (corrected 2026-11-30,
   cross-check with R7). The product is kept to 16 bits, which only matters above 6,553 visitors.
4. Eco Awards, Plants, Animals, People Stuff ← 0.
5. *M* ← min(*M* + *G* + Park Revenue, 999,999).

The 999,999 cap is applied only here. Other income can push *M* above it until the next
year-end clamps it. (confidence: high for the formula and for *V* being the walking
visitors, those inside facilities not counted; corrected 2026-11-30, cross-check with R7)

#### Spending: buying from the card strip

Placing an item from one of the six species categories (Trees, Shrubs, Grasses and Flowers,
Mammals, Birds, Reptiles and Amphibians) or from People Stuff:

- Cost *c* = the item's price from the object table, unless the item has **free units** pending
  (see gifts below). In that case *c* = 0 and one free unit is used.
- **Species items (plants and animals):** if *M* < *c*, the purchase is refused with the error
  sound and nothing is placed. Otherwise, if the placement is valid (terrain and occupancy
  rules, R4), the item is placed, *M* ← *M* − *c*, and *c* is added to **Plants** for plant
  species or **Animals** for animal species. An invalid placement costs nothing.
- **People Stuff:** if *M* < *c*, nothing happens, silently. Otherwise the placement is
  attempted (paths are laid tile by tile; other items need their whole footprint free and
  valid). If it succeeds, *M* ← *M* − *c* and *c* is added to **People Stuff**. (A People
  Stuff item with free units would follow a different rule, see the quirks; no gift ever
  gives People Stuff free units.) (corrected 2026-11-29, cross-check with R4)
- Money is checked against the price only (*M* ≥ *c*), so *M* can reach exactly 0 but never
  goes negative through purchases in normal play. The one path that could skip the check is
  the People Stuff free-unit case, which nothing in the game reaches (`objects.md`).
  (corrected 2026-11-29, cross-check with R4)
- **No refunds.** Removing things with the bulldozer or catching animals with the net changes
  no money.

(confidence: high)

#### Gifts (free units)

Some "?" emails offer free plants or animals. Accepting one **sets** that item's free-unit count
to a fixed number (it doesn't add). While the count is above zero, placing that item costs $0
and decreases the count (see the quirks for exactly when it decreases). Gifts don't touch any
budget line.

Free-unit counts are **not saved** with the park (corrected 2026-11-30, cross-check with R12;
confirms task 2D). They live in the session's object table: Park > New and Open leave them as
they are, so a pending gift carries over into any later park of the same session. They are 0
again only after the program restarts.

| Email (entry) | Subject | Object-table ID | Free units |
|---|---|---|---|
| 36 | Ponderosa pines | 48 | 40 |
| 38 | Want a moose? | 115 | 40 |
| 39 | Aspen bumper crop | 6 | 40 |
| 41 | Lots of maples | 39 | 40 |
| 44 | Free shooting stars | 96 | 40 |
| 63 | Rebuilding marshes | 95 | 0 (see quirks) |

Object-table IDs are type numbers in `objects.md`: 48 Ponderosa Pine, 115 Moose, 6 Quaking
Aspen, 39 Red Maple, 96 Shooting Star, 95 Sedge. All are natural species, so gifts never
apply to People Stuff. (corrected 2026-11-29, cross-check with R4)
(confidence: high for the values)

#### Email money

All money from emails goes to **Eco Awards** and is added to *M* with no cap. The amounts are
hard-coded; the email text is in `COMPUTER.SPD` type 7 group 16000. (corrected 2026-11-30,
cross-check with R8: all except entry 72, whose $80 goes to **Park Revenue**; rows for 72 and
85–87 added below.)

| Entries | Kind | When applied | Amount |
|---|---|---|---|
| 26 or 27 | promotion from Skink to Duck Class ("*" message) | when the player opens the message and then closes it, once | $2,500 |
| 29 | promotion from Duck to Owl Class | same | $5,000 |
| 30 or 31 | promotion from Owl to Wolf Class | same | $10,000 |
| 32 or 33 | promotion from Wolf to Elk Class | same | $25,000 |
| 24, 25, 28 | never sent in normal play (see below) | same, if they were sent | $1,000, $1,000, $5,000 |
| 0 | gazebo rental, "Little boo-hoo Bobby" ("?" message) | when the player accepts (Yes) | $200; 8 visitors |
| 1 | gazebo rental, wedding | accept | $500; 16 visitors |
| 2 | gazebo rental, pond-scum club | accept | $300; 13 visitors |
| 3 | gazebo rental, Bridge Club | accept | $300; 4 visitors |
| 4 | gazebo rental, Deer Hunter's club | accept | $400; 40 **Deer** (type 111), not visitors (corrected 2026-11-30, cross-check with R7) |
| 5 | gazebo rental, graduation party | accept | $800; 40 visitors |
| 6 | gazebo rental, Maxis picnic | accept | $500; 32 visitors |
| 7 | gazebo rental, Maxis office space | accept | $2,000; 100 visitors |
| 8 | gazebo rental, Harmonic Convergence | accept | $200; 8 visitors |
| 72 | "Overnight camping" permit (Yes/No, although its text is marked "*") | accept | $80, into **Park Revenue** (corrected 2026-11-30, cross-check with R8) |
| 85 | "Your park" (herons, a "$2,500 donation") | when the player opens the message and then closes it, once | $2,500 (corrected 2026-11-30, cross-check with R8) |
| 86 | "Congratulations!" (Biddies for Birds) | same | $500 (corrected 2026-11-30, cross-check with R8) |
| 87 | "Inheritance" | same | $1,000 (corrected 2026-11-30, cross-check with R8) |

**One promotion email per promotion.** Each promotion sends exactly one email. Where a pair
is listed, the game picks one of the two at random with equal odds; each pays only when it is
the one sent. The Skink→Duck, Owl→Wolf and Wolf→Elk promotions use these pairs. The Duck→Owl
promotion always sends entry 29. Entries 24 and 25 ("Chipmunk level", $1,000) and 28 (the
second Owl text) are never chosen, so their bonuses are never paid in normal play. Chipmunk
isn't one of the game's five ranger classes (Skink, Duck, Owl, Wolf, Elk), so 24 and 25 look
like leftovers. (confidence: high for which entries each promotion uses; medium that nothing
else ever sends 24, 25 or 28)

The ranger class (0 Skink … 4 Elk) is a counter that rises by one when each promotion email is
sent. It is the same counter that makes the Rizzo Award (Duck), Ranger Award (Owl) and
Merry-Go-Round (Wolf) cards available in `objects.md`. (corrected 2026-11-29, cross-check with
R4)

On accepting a gazebo rental, the stated number of visitors (Deer for entry 4) is spawned at random valid tiles
within about ±5 tiles of the gazebo (it fails if no valid tile is found), then the money is
added. (corrected 2026-11-30, cross-check with R7: the gazebo is a random one; each tile is
anchor + 5 − rand(10) per axis, i.e. −4 … +5, clamped to 1 … 126 and redrawn until it is
land and not occupied; after 500 failed draws for one individual the rental stops with an
error and no money is paid. The gazebo then plays its in-use animation. Details in
[`visitors.md`](visitors.md#1-where-visitors-come-from).) Gazebo requests only arrive while the park has at least one gazebo. (confidence: high for
amounts and the budget line; medium for "on accept" and "on closing a read message")

**Emails that mention money but move none:** entries 85 ("$2,500 donation"), 86 ("$500"),
87 ("$1,000" inheritance), 48 and 53 move no money; their text is flavour only. (confidence:
high) (corrected 2026-11-30, cross-check with R8: only 48 and 53 move no money. Entries 85, 86
and 87 pay like the promotions, when first opened and closed: $2,500, $500 and $1,000 into Eco
Awards. Entry 72 "Overnight camping" offers Yes/No and pays **$80** into Park Revenue on Yes.
See [`events.md`](events.md#44-message-types).)

What triggers each email (promotion criteria, how often gazebo requests come) belongs to the
email and ranger-level subsystem and isn't specified here. (answered 2026-11-30, R8: see
[`events.md`](events.md); entry 63 "Rebuilding marshes" is never sent in normal play.)

#### Cheat

Typing the letters **WARBUCKS** in the park view sets *M* to exactly 100,000 (it doesn't add or
change any budget line). The text "Wow! So much money!" in the executable goes only to a
disabled debug channel: nothing is shown on screen and no sound plays. (corrected 2026-11-30,
cross-check with R9) (confidence: high)

#### Low money

There is no game-over, loan or debt. When *M* < 100, Rizzo becomes eligible to give one of two
hint lines (`RIZZO.SPD`, script group 2400, entries 6 and 8; R10 to describe; answered
2026-11-30, R10: `rizzo.md` §5.6; each at most twice per park, never the first time the
source is asked in a park, then every second time, section 4 there). Beyond that,
low money only blocks purchases. (confidence: high for no game-over; medium for the Rizzo
lines)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Steps per year / per month | 48 / 4 | hard-coded | high |
| Starting step | 17 (year 0, May, week 1) | hard-coded | high |
| Minimum real time between week starts | 5000 ms | hard-coded | high |
| Frame period | 125 ms | hard-coded | high |
| Work units per frame | min(⌊(*W* + 247)/40⌋ · *k*, *W* + 208), rate recomputed every 5000 ms on a free-running cycle, 0 while the clock is stopped | hard-coded | medium |
| Starting money Easy / Medium / Hard | 15,000 / 10,000 / 5,000 | hard-coded | high |
| Yearly Tax Revenue Easy / Medium / Hard | 5,000 / 4,000 / 3,000 | hard-coded | high |
| Park Revenue per visitor per year | $10 | hard-coded | high |
| Money cap at year-end | 999,999 | hard-coded | high |
| Cheat money | 100,000 | hard-coded | high |
| Low-money hint threshold | *M* < 100 | hard-coded | medium |
| Season indicator boundaries (*t*) | 10, 22, 34, 46 | hard-coded | high |
| Vegetation thresholds (°F) | rising half: green above 40; falling half: winter below 30, autumn 30–49, green at 50 and above | hard-coded (as °F + 50: 90, 80, 100) | high |
| Cold-level formula | clamp(trunc((82 − *T*)/12), 0, 3) | hard-coded | high |
| Gazebo visitor scatter | −4 … +5 tiles from the gazebo's anchor per axis, clamped 1 … 126 (corrected 2026-11-30, cross-check with R7) | hard-coded | high |

Climate table (hard-coded). Temperatures in °F, as stored values minus 50. The setup screen
shows these as "Lo", "Hi" and "Rain in/yr":

| # | Climate | Low °F | High °F | Rain (in/yr) |
|---|---|---|---|---|
| 0 | Tropical | 65 | 93 | 60 |
| 1 | Subtropical | 30 | 90 | 45 |
| 2 | Maritime | 30 | 75 | 60 |
| 3 | Continental Warm | −10 | 80 | 35 |
| 4 | Continental Cool | −20 | 70 | 30 |
| 5 | Semi-Arid | −20 | 84 | 25 |
| 6 | Arid | 10 | 95 | 10 |
| 7 | Mountain | −30 | 70 | 20 |
| 8 | Mediterranean | 30 | 87 | 20 |

Before a climate is chosen, the park defaults to climate 5 (Semi-Arid). (confidence: high for
the values, medium that "Hi" is displayed with the same −50 offset as "Lo")

## Edge cases and quirks

- **Year 0.** Years count from 0: the first budget panel is "Budget For Year 0" and dates show
  `'00`.
- **Starting money counted as Park Revenue** on the year-0 budget panel.
- **Partial first year.** The game starts in May, so the first year-end comes after 31 weeks
  (about 2 min 35 s at full speed, plus the 0–5 s start delay).
- **Years past 99.** The year is printed with a minimum of two digits and no maximum, so year
  100 shows as `Jan '100` in the park view, `Jan. '100` in email dates, and "Budget For Year
  100" on the budget panel. There is no wrap or upper limit. Whether `'100` fits in the date
  field on screen is unverified.
- **Email bonuses all land in Eco Awards**, including gazebo rental fees, which the player might
  expect under Park Revenue. (The original routes exactly one email ID, entry 72 "Overnight
  camping", to Park Revenue, but that email carries no money, so in practice nothing ever does.)
  (corrected 2026-11-30, cross-check with R8: entry 72 does carry money, $80 on Yes, and it is
  sent in normal play, so accepting it puts $80 under Park Revenue.)
- **Free units are used up early.** (a) For plants and animals, a free unit is used as soon as
  the player clicks to place, *before* the placement is validated, so an invalid click wastes
  it. People Stuff would also use its unit before validation, and a second one on success
  (with only one unit the full price is charged, unchecked); this is unreachable because no
  gift targets People Stuff, see `objects.md` (corrected 2026-11-29, cross-check with R4). (b) Each time a card page is built in
  the card strip (switching category, "Show More Cards"), every card on that page with free
  units pending loses one, and that card's label shows `($0)`. A pending gift can therefore run
  out just from browsing cards. (confidence: medium. Worth an observation check before
  reproducing it.)
- **"Rebuilding marshes"** (entry 63) sets the sedge item's free-unit count to 0. Accepting it
  gives nothing, and it cancels any sedge free units still pending.
- **Gifts overwrite.** Accepting a second gift of the same item resets its count to 40 rather
  than adding.
- **People Stuff with too little money** fails silently (no error sound), unlike plants and
  animals.
- **Money above 999,999** is possible through bonuses or the cheat. It is clamped only at the
  next year-end.
- **Park Revenue wraps** at 65,536 (more than 6,553 visitors).
- **Vegetation season asymmetry:** spring has no separate look. Parks switch from winter
  straight to green once the rising temperature passes 40 °F, while in autumn they pass through
  autumn colours between 50 °F and 30 °F.

## How to verify

Checks for O1/O3 in the patched original:

1. **Week length:** from a new game, time 12 consecutive month changes on the date display.
   Expect 20 s per month (240 s per year). Months in a park holding nearly every species may
   run a fraction of a second longer.
2. **Start date and year format:** a new game shows `May '00`. Timing from the moment the park
   view opens: the first step change comes after the 0–5 s start delay plus ≈4.5 s of work, so
   at ≈4.5–9.5 s. `Jun` appears ≈10 s after that, at ≈14.5–19.5 s, and `Jan '01` at ≈155–160 s.
   Repeat a few times: the spread of the first change should cover about 5 s.
3. **Starting money:** new games on Easy, Medium and Hard start with 15,000, 10,000 and 5,000.
   The PDA budget shows "Budget For Year 0", Park Revenue equal to the starting money, and
   everything else 0.
4. **Year-end:** on Easy with *n* visitors in the park on 31 December, note *M*. At `Jan '01`,
   *M* should rise by 5,000 + 10·*n*. The panel then shows Balance from last year = the old *M*,
   Tax Revenue 5,000, Park Revenue 10·*n*, and the spending lines reset to 0.
5. **Spending lines:** buy one tree, one mammal and one bench and check that the price is
   deducted and lands in Plants, Animals and People Stuff respectively. Bulldoze them: no
   refund.
6. **Insufficient money:** with less money than a species price, clicking plays the error
   sound and places nothing. With a People Stuff item, nothing happens and there is no sound.
7. **Cheat:** typing WARBUCKS sets money to 100,000 exactly (try it from both below and above
   100,000).
8. **Pause:** while paused the date never advances. After a pause longer than 5 s, the next
   step change comes 0–5 s (restart delay) plus the rest of that week's work after unpausing,
   so within about 10 s.
9. **Season icon:** it changes in the 3rd week of March, June, September and December
   (≈10 s into those months).
10. **Vegetation:** by the formula, a Continental Cool park (low −20 °F, high 70 °F) turns
    autumn-coloured at *t* = 30 (3rd week of August), enters the winter state at *t* = 35
    (4th week of September), and turns green again at *t* = 17 (2nd week of May). Check these switch points in the
    running game.
11. **Free-unit quirk:** accept a 40-tree gift, then flip the card pages back and forth a few
    times without placing anything. If the gift is used up or the card goes back to the full
    price sooner than 40 placements, the quirk is confirmed.
12. **Bonus timing:** a promotion bonus should appear in *M* only after its message is opened and
    closed, not on arrival.
13. Does the date advance with the PDA open, with a file dialog open, and with the window in
    the background? (open question; the PDA case is answered: it advances, answered
    2026-11-30, R11) (answered 2026-11-30, R12: with a file dialog or message box open, and
    with the window in the background, the date holds; see "Background and modal dialogs".
    Observed by O2 (Save dialog, Exit box) and task 2G (background;
    `docs/research/observations/verify-wave1.md`, R1 item 13).)

## Confidence and open questions

Overall confidence: **high** for the calendar, the 5 s week, starting money, the year-end
formula, purchase deductions and email amounts; **medium** for the meaning of the vegetation
and cold states, the exact work-batching constants, and when exactly email money is applied.

Open questions:

- ~~Is *V* (year-end visitor count) the number of visitors physically in the park at that moment?~~
  Answered by R7 (2026-11-30): yes, the visitors walking the park at that moment; visitors
  inside a facility (on a swing, at a table) are not counted. See
  [`visitors.md`](visitors.md#10-what-the-number-of-visitors-affects).
- Does the clock keep running while the PDA is open, during modal dialogs, or when the window
  loses focus? Modal Windows dialogs almost certainly freeze it, since they block the game's
  idle loop; the PDA case is unknown.
  *PDA answered (answered 2026-11-30, R11; `pda.md` §2):* the PDA pauses nothing. The weekly
  work is driven by the program's timer whatever screen is up, so dates, money, emails and
  disasters advance with the PDA open (O1 saw the date move there); the PDA only watches the
  week change to refresh its Population Graphs page. Pause from the menu bar works as
  elsewhere. Confidence: high. The dialog and focus cases remain open.
  *Dialogs and focus answered (answered 2026-11-30, R12):* the frame step, which does all the
  timed work, runs only while the program is the active application and no modal dialog is
  being shown. In the background, minimised, or behind a file dialog or message box, nothing
  advances: no weekly work, date change, animation, disaster roll, email check or ambient
  call. Window messages are still handled (the screen repaints). On return, work continues on
  the next frame and the missed time is not caught up. Task 2G
  (`docs/research/observations/verify-wave1.md`, R1 item 13) saw May '00 held for 33 s after
  `ref-driver focus-out`, then resume after focus came back. Body updated ("Background and modal
  dialogs"). Confidence: high.
- Which menu item maps to the pause toggle? The top menu text includes "Pause"; assumed to be
  the one.
- Exact meaning of the cold level (ice, snow?). Hand it to R2.
- What triggers promotions, gazebo requests and gift offers (email/ranger subsystem, not covered
  here). (answered 2026-11-30, R8: [`events.md`](events.md) sections 3 and 4.)
- Saved parks: the save records which pass of the week is in progress and the random generator
  state, but not which species that pass has already visited (see answer 3 below). The byte
  layout is 2D / `.PRK` work.

## Questions from implementation

From the wave 1 spec review (2026-11-29):

1. **First week.** When a new game starts or a park is loaded, does the first week begin as soon
   as the park view opens, or 5 s later? This changes the ≈15 s and ≈155 s figures in
   "How to verify" item 2.

   **Answer:** Neither exactly. The week timer is already in the past when a park opens,
   so the first week isn't held back by 5 s. But simulation work only flows at a nonzero rate
   after the next tick of a free-running 5-second cycle, and the rate is zeroed at every tick
   while no park is running. So the first week's climate update happens **0–5 s** after the
   park view opens (uniformly, depending on timing). Its step change follows about 4.5 s later
   in a fresh park. Loading a saved park behaves the same: the clock starts after a successful
   load, with the same 0–5 s delay. Expected figures are now ≈14.5–19.5 s to `Jun` and
   ≈155–160 s to `Jan '01`. The body ("Starting and resuming the clock", "Real-time pacing",
   and "How to verify" items 2 and 8) has been updated. A port may start the first week
   immediately; the jitter is an artefact. (confidence: medium-high)

2. **Work-batching cap.** "Never more than W + 208 units" can never bind, since
   ⌊(W+247)/40⌋ ≤ W+208 for all W ≥ 0. Does it mean something else (per week?), or is it
   redundant?

   **Answer:** The spec left out a factor. Units per frame are *r* · *k*, where
   *k* = ⌈*d* / 125⌉ and *d* ≥ 1 is the number of milliseconds past the frame's deadline when
   the work runs. *k* is 1 on a frame that ran on time and larger after a slow frame (a full
   redraw, scrolling) or a stall (window drag, a blocking dialog; corrected 2026-11-30,
   cross-check with R10: a stall after the frame's own work is not caught up, see the body and
   item 9). Since 40 · *r* ≈ *W* + 247,
   the cap *W* + 208 limits a catch-up burst to about 40 frames' worth of work, roughly one
   5-second cycle. It binds only when *k* exceeds about 40 (a stall of about 5 s or more). It
   never binds on frames that run on time, so on modern hardware it is effectively
   redundant. The body now gives the formula min(*r* · *k*, *W* + 208). (confidence: high for
   the formula)

3. **Pause in the middle of a week.** In the original's batched scheme, does pausing partway
   through a week have any observable effect?

   **Answer:** Only on timing. The week's work stops where it is and continues from the same
   point. Nothing is redone or skipped. Observable effects:
   - The climate update for that week has already happened, but the date doesn't change until
     the remaining work finishes after resuming.
   - If one of the 5-second rate ticks falls inside the pause, work resumes only at the next
     tick (0–5 s after unpausing). Otherwise it resumes at once.
   - The paused week lasts roughly its work time + the pause + that restart delay. The 5 s
     floor counts wall-clock time from the week's start, pause included, so the next week
     starts as soon as the work finishes. The calendar is not shifted beyond that.
   - While paused, some species have had their current pass for the week and others haven't;
     the difference shows only in figures inspected mid-pause.

   A related effect comes from **saving partway through a week**. The save records which pass
   is in progress and the random generator state, but not which species that pass has already
   visited. After loading, the pass restarts over every species, so species already visited
   before the save get that pass twice in that week. (confidence: medium-high for the timing,
   medium for the save behaviour)

4. **Random order of species passes.** Which random generator and seeding decide that order? It
   may belong to another subsystem's spec, but a deterministic simulation needs it.

   **Answer:** The game has a single random generator shared by everything that needs
   randomness: pass order, email choices, gazebo visitor placement, disasters, Rizzo and more.
   - **Algorithm.** It is the classic linear congruential generator from the C standard's
     example: state ← (state · 1,103,515,245 + 12,345) mod 2³², and each draw yields
     ⌊state / 65,536⌋ mod 32,768 (a 15-bit value). A value in 0…*n*−1 is taken as draw
     mod *n*. Some callers use only the lowest one or two bits of the draw for a coin flip or a
     1-in-4 choice.
   - **Seeding.** Once, during program start-up, the state is set to the system's
     millisecond uptime clock (milliseconds since Windows started, as a 32-bit value). It is
     never reseeded after that. The state is saved with a park and restored on load. A new
     game doesn't reset it, so a new park's sequence depends on the launch time and on
     everything drawn earlier in the session. (corrected 2026-11-29, cross-check with R2: an
     earlier version said the state starts at 0 and is never clock-seeded. That missed the
     start-up step, which sits in code the first search didn't cover.)
   - **Pass order.** For each pass the game takes the list of all object-table entries in
     ascending ID order. It repeatedly picks a position at random among the entries still
     unvisited (draw mod number remaining), visits that species, and moves the last unvisited
     entry into the vacated position. Species skipped for having no individuals are removed
     the same way.

   Exact reproduction would require matching every random draw in the game, in the same
   order, including draws triggered by the player's actions. That isn't practical. The port
   should use its own seeded generator and aim for the same distributions, not the same
   sequences. (confidence: high for the generator and seeding, medium-high for the
   pass-order procedure)

5. **Promotion emails.** Each level lists two entries (e.g. 24 and 25). Are they variants, and
   do both pay?

   **Answer:** They are alternative texts, and only one is sent per promotion, so only one
   pays.
   - **Pairs.** Skink→Duck sends 26 or 27, Owl→Wolf sends 30 or 31, and Wolf→Elk sends 32
     or 33, each picked 50/50.
   - **Duck→Owl** always sends 29.
   - **Never sent:** 24 and 25 ("Chipmunk level", $1,000) and 28 (an Owl variant). "Chipmunk"
     isn't one of the game's ranger classes.

   The four promotions are worth $2,500, $5,000, $10,000 and $25,000. The Email money table has
   been corrected; it previously listed every entry as paying. (confidence: high for the
   choices, medium that no other path ever sends 24, 25 or 28)

6. **Emails 48 and 53** are listed as moving no money. What are they?

   **Answer:** Flavour messages that mention money:
   - **48**, from Ranger Pat, subject "$$$$$$$?", is a complaint about the ranger's own budget
     ("Where oh where has our funding gone?").
   - **53**, from Ranger Sue, subject "Overcrowding", mentions "increased outhouse costs" from
     too many visitors.

   Neither has any money effect; there is no outhouse or upkeep cost in the budget. They were
   listed only so nobody implements a charge from their text. (confidence: high)

7. **Years past 99.** What does the date display show when the year reaches 100?

   **Answer:** The year is formatted with at least two digits and no maximum, so year 100
   appears as `Jan '100` in the park view and `Jan. '100` in email dates, and the budget panel
   reads "Budget For Year 100". The step counter has no practical limit, so nothing wraps.
   Whether the three-digit year fits the on-screen date field (clipped or overflowing) wasn't
   checked, and would take about 6⅔ hours of play to observe. Added to "Edge cases and quirks".
   (confidence: high for the text, unknown for its on-screen fit)

8. **Wording.** "How to verify" item 10 says "bare", while the state is called "winter". Are they
   the same state?

   **Answer:** Yes. "Bare" meant the **winter** vegetation state; there is no fourth state.
   Item 10 now says "winter state". (confidence: high)

From the wave 2 observation run O2 (2026-11-30, details in
[`verify-wave1.md`](../observations/verify-wave1.md)):

9. **Long months with Rizzo on screen.** In a timed Easy / Continental Cool run, 11 months
   took 19.9–21.0 s (mean 20.4 s), but Apr '01 took 22.7 s and May '01 took 33.2 s, with no
   player input and no gaps in the screenshot sampling. Rizzo slid in at the left edge twice
   during May '01, on screen for about 10 s in all (252–262 s after start). The greening of the
   park at *t* = 17 also came about 2 s later than the 5 s rhythm predicts. Does the clock (or the
   simulation work rate) stop while Rizzo plays? If so, for how long per appearance, and does
   anything else that plays a video or a voice report stop it too? Related findings for item
   13: the clock keeps running with the PDA open (45 s open, two months passed on schedule),
   and stops while the Save dialog or the first-week Exit box is open.

   **Answer** (answered 2026-11-30, R10; details in `rizzo.md` §2 and §12): yes. What O2 saw
   were Rizzo's **peeks**: a hand or his head at the screen edge, shown before he appears and
   repeated up to six times about 6 s apart while not clicked. Each peek, and each full
   appearance, runs inside one pass of the main loop: no frames, no simulation work, no
   evaluations. The time is **not caught up** afterwards. The first pass after the stall finds
   the frame's work done and only re-arms the deadline (*k* > 1 only covers a frame whose own
   work and redraw overran). The 5 s week floor counts from the week's actual start, so a
   stall during a week's work lengthens that week by the stall minus its slack (5 s less the
   work time, about 0.5–1 s in a small park). Per event: a peek ≈ 2.2 s (2.75 s for the
   left-edge hand); an appearance its whole length (entry, three 250 ms pauses, the greeting,
   two to four lines, the exit; typically 10–30 s). Checked against O2: one peek in Apr '01
   predicts about +1.2–2.75 s, observed +2.3 s; five in May '01 predict about +6–13.8 s, observed
   +12.8 s. An R10 run (2026-11-30, 0.5 s sampling) saw six peeks 6 s apart: one in Apr '01
   (+2.0 s), five in May '01 (+8.5 s); O3a saw +10.7 s for May '01. The microphone report,
   visitor remarks and other voice clips do **not** stop the
   clock: they play through the sound service while the game runs. Only Rizzo's own videos
   (peeks, entry, snack scene, speech, exit) block. (confidence: high for what blocks and
   that it is not caught up; medium for the per-week slack)

From implementation wave 2 (tasks 2A, sim core, and 2D, saved parks), answered by R12 on
2026-11-30:

10. **(from 2A) A new park's temperature and vegetation before its first weekly update.** Task
    2D found from real saves that Park > New does **not** reset the vegetation or temperature:
    a new park started after a December park saved winter vegetation and bare trees in May. R1
    says it starts green. What does the park hold before its first weekly update?

    **Answer** (answered 2026-11-30, R12): whatever the previous park of the session left. The
    game has one park record per session, created at the first park. It is not rebuilt
    afterwards, and starting a park (Park > New, then the setup screens) sets the climate's low,
    high and rainfall, the name, money and budget, but not *T*, the vegetation state or the
    cold level. So:
    - the first park after launch holds green, *T* = 0 as stored (−50 °F) and cold level 0;
    - any later new park holds the previous park's *T*, vegetation state and cold level;
    - a loaded park gets its saved vegetation state and *T*, and keeps the previous cold level.

    In each case the values hold until the first climate update, 0–5 s after the park view
    opens, which recomputes all three for the new park's climate and date and redraws if
    anything changed. Nothing reads *T* before that. The only visible effects are the inherited
    look (bare trees and snow in a May park, as 2D saw) for those few seconds and its being
    saved if the player saves at once. The music is started from the inherited state, but it
    sounds the same in every state. Body corrected ("Vegetation state"). A port may simply
    start each park with that week's computed values. Confidence: high.

# Rizzo: behaviour spec

> Provenance: research task R10; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); data
> `RIZZO.SPD` (voice clips, mouth and gesture scripts) and `DATA/*.SMK` (Rizzo videos) from the
> player's copy; 2026-11-30. Voice clip contents were checked by listening (machine
> transcription, spot-checked).
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: pending.

## Summary

Rizzo is the frog ranger who advises the player. Every few two-minute **evaluations** (shared
with the mail system, [`events.md`](events.md) §1) he tries to appear: he first **peeks** in
from a screen edge with a call ("Yoo-hoo!"), and only if the player **clicks the peek** does he
jump in, greet, say up to three or four **lines** chosen from eleven advice sources by
priority, and jump out. A click while he talks dismisses him. Each line is a voice clip with a
mouth script and a gesture script that drive two small videos (head and body) at 8 ticks per
second. Separately, the **microphone** tool makes Rizzo speak a short chained report on a plant
or animal, without showing him. This spec covers both, plus the RIZME cheat.

Related specs: evaluation clock, census and mail ([`events.md`](events.md), R8); low money
([`clock-and-money.md`](clock-and-money.md), R1); microphone tool, Options menu, cheats
([`interface.md`](interface.md), R3); refused placements ([`objects.md`](objects.md), R4);
plant and animal cause tallies and the report's animal rules ([`plants.md`](plants.md) §11,
[`animals.md`](animals.md) §13 and §15); visitor remarks ([`visitors.md`](visitors.md) §9);
fires ([`hazards.md`](hazards.md)).

Terms: `rand(k)` is a uniform integer 0…*k*−1 from the game's shared generator (R1); a **coin**
is one draw with even odds; a **tick** is 125 ms of real time. "Clip *n*" is `RIZZO.SPD` type 10
(voice), flat ID *n*; "script *n*" is the type 8 (mouth) and type 9 (gesture) entries with the
same flat ID ([`text-resources.md`](../../formats/text-resources.md)). Census quantities (*N*,
*n*<sub>T</sub>, *n*<sub>S</sub>, *n*<sub>F</sub>, *n*<sub>M</sub>, *n*<sub>B</sub>,
*n*<sub>R</sub>, *G*, *F*, *Y*, *D*, *I*, *V*, *g*, *p*, the facility total *X*) are as defined
in [`events.md`](events.md) §2; *P* is the number of counted species rated **poor** for the
climate, *M* the money, and "years" means ⌊*s* / 48⌋ with *s* R1's week-step counter. An
object **type ID** is its object-table number (`objects.md`); *h*<sub>max</sub> is a type's
maximum health (`objects.md`), and *f* is an animal type's number of food types present
(`animals.md` §15).

## Data it reads

### Voice clips (`RIZZO.SPD` type 10)

| Clips | What they say (in short) | Used for |
|---|---|---|
| 1000–1004 | "Yoo-hoo!", "Yo!", "Hey You!", "Yo buddy!", "Psst! Over here!" | the peek call |
| 1100–1103 | "Thanks! Here's what I gotta tell you!", "Okay, here's the deal.", "I've got some late breaking news for you!", "Thanks, I was getting bored off-screen." | greeting |
| 1800–1802 | "Here I go!", "Okay, bye!", "See you later, alligator!" | exit sound (1803 "Sayonara…" is never used) |
| 2200–2203 | "Hmph!", "Alright, but beware!", a mumble, "Okay, but if you snooze, you lose." | farewell when dismissed |
| 6000–6013 | "I just remembered.", "You know what else?", "Oh, and…", "By the way!" … | fillers between lines (6014 is never used) |
| 2703 | "Mmm, tastes like chicken." | the rare snack scene |
| 1200–1208, 1300–1308, 1400–1406, 2000–2004, 2100–2116, 2400–2408, 2500, 2605–2607, 2700–2705, 5000–5004, 7000–7003, 7005, 8000–8034 | advice, facts and jokes | the lines of an appearance (section 5) |
| 28000 + type ID, 2900–2916, 3000–3037 | species names, report lines | microphone report (section 10) |

Never played by this executable (probably meant for the separate tutorial program named in
`SIMPARK.INI`): groups 0, 1500, 1600, 1700, 2300, 2800, and clips 1005, 1006, 1008–1013 (there
is no clip 1007), 1403, 1803,
2111 (unreachable), 2501, 2906–2908, 2917–2921, 3008, 6014. (confidence: high for "not
referenced", the tutorial guess is low)

### Scripts (`RIZZO.SPD` types 8 and 9)

Every line of section 5 has a mouth script and a gesture script with its own flat ID. Only the
first text line of the entry is read. A missing entry is replaced by `R1,W99,E` (none of the
lines the game can choose lacks one). Greeting, fillers, farewell and the snack line use
scripts built into the executable (embedded strings; gesture: the default below). The data
does hold type 8 and 9 entries 2202 and 2703 (the 2202 one differs from the built-in script),
but the game never reads them: it always uses the built-in scripts for these clips.

| Clip | Built-in mouth script |
|---|---|
| 1100 | `R10,R14,W2,R4,W1,R3,W1,R1,R3,R4,R0,R3,R1,R0,R3,R0,R4,E` |
| 1101 | `R1,R0,W2,R4,W2,R3,R4,R3,R4,R3,R0,R4,E` |
| 1102 | `R0,W2,R2,R4,W1,R1,R4,W1,R0,W1,R3,R4,R0,R3,R4,R0,R2,R1,R0,R4,E` |
| 1103 | `R10,R13,R14,W4,R3,R0,R3,W1,R4,R1,W1,R3,R4,R1,R2,W1,R3,W1,R0,R4,W1,E` |
| 2200 | `R9,R7,W1,R9,W2,E` |
| 2201 | `R5,R6,R5,R9,W2,R5,R9,W1,R8,W2,R5,W2,R9,W1,E` |
| 2202 | `R5,R8,W1,R9,W3,R5,R8,W3,R9,W1,E` |
| 2203 | `R6,R5,R9,W1,R5,R8,W1,R5,R6,R8,R9,W2,R5,W3,R8,R9,W1,E` |
| 2703 | `R14,W4,R3,R4,R3,R4,R3,R4,R3,R4,W1,R1,R0,R3,R0,R3,W1,R4,W1,R3,R0,R3,W1,R4,W2,E` |
| 6000 | `R0,R3,R4,R0,W1,R4,R1,R3,R4,R3,R4,R3,R1,R4,E` |
| 6001 | `R3,R0,R4,R1,R4,R0,R4,R3,R4,E` |
| 6002 | `R0,R1,R4,R0,W2,R4,E` |
| 6003 | `R4,R0,R3,R4,R1,R3,R4,R0,R3,W1,R4,E` |
| 6004 | `R0,W1,R4,R0,W1,R3,R4,R3,R0,W1,R4,E` |
| 6005 | `R1,W1,R0,R4,R3,W3,R0,W1,R4,W2,R0,W1,R1,R4,E` |
| 6006 | `R0,W1,R4,R3,R4,R3,W2,R4,E` |
| 6007 | `R1,R0,R4,W1,R1,R4,R3,R0,R4,E` |
| 6008 | `R0,R3,W4,R0,R1,R4,E` |
| 6009 | `R0,W1,R4,R3,R0,R1,R4,R1,R0,R4,R3,R4,R1,W1,R4,E` |
| 6010 | `R1,W1,R4,R0,R4,W1,R1,W1,R4,R1,R4,R3,W1,R4,E` |
| 6011 | `R6,W2,R9,W1,R0,R3,R4,R0,R4,R1,R4,R1,R4,R1,R0,R4,E` |
| 6012 | `R0,R4,W1,R0,R4,R1,R4,R1,R4,R3,R4,W1,R1,W1,R4,E` |
| 6013 | `R1,W3,R4,W1,R0,R4,W1,R3,R4,R0,R4,R1,R4,W1,R3,R4,R3,W1,R4,E` |

**Default gesture script**: `R1,W99,R1,W99,R1,W99,R1,W99,E` (rest pose throughout).
(confidence: high)

### Videos (`DATA/*.SMK`)

| File | Size | Frames, rate | Use | Top-left on the 640 × 480 screen |
|---|---|---|---|---|
| `WAVESI01` | 80 × 156 | 24, 8 fps | peek: a hand waving in from the left edge | (0, 162) |
| `WAVBOT1` | 64 × 84 | 24, 10 fps | peek: a hand waving up from the bottom edge | (288, 396) |
| `HEDAPS01` | 60 × 188 | 24, 10 fps | peek: Rizzo's head peering in from the left edge | (0, 146) |
| `BHEAVE01` | 196 × 84 | 5, 10 fps | bottom entry: he heaves himself up from the bottom edge | (222, 396) |
| `JUMPDIS1` | 364 × 380 | 8, 10 fps | bottom exit: he jumps up and away | (138, 100) |
| `JIN` | 192 × 312 | 3, 10 fps | left entry: he jumps in from the left | (0, 168) |
| `JOUT` | 192 × 312 | 3, 10 fps | left exit: he jumps out to the left | (0, 168) |
| `RIZBOD` | 192 × 312 | 16 | body, driven by the gesture script | bottom: (222, 168); left: (0, 168) |
| `RIZHEAD` | 96 × 64 | 15 | head, driven by the mouth script | body origin + (62, 42) |
| `PICTEE` | 160 × 168 | 49, 8 fps | snack scene: Rizzo sits and eats | (232, 326) |
| `CATFLY01` | 244 × 228 | 49, 10 fps | snack scene: Rizzo sits and catches a fly | (212, 276) |

Positions of the peek, entry, exit, body and head videos are hard-coded alignments (left edge,
centred, bottom edge) of each picture's size within the 640 × 480 window. The two snack scenes
are not aligned: they are placed at fixed offsets from the bottom entry video's top-left
corner (222, 396), (+10, −70) for `PICTEE` and (−10, −120) for `CATFLY01`, so they reach 14
and 24 rows below the window's bottom edge; those bottom rows are not seen (clipped). Rizzo's
area is 196 × 312 (four columns wider than `RIZBOD`).
Every video's colours are mapped onto the game's palette; pixels that land on palette entry
**253** (the magenta key, the background of every one of these clips) are transparent, so the
park shows through. (confidence: high for sizes and positions; medium for the colour mapping,
which is done by the Smacker library)

**Frames of `RIZHEAD`** (counting from 0 in the file): three rows of five. Frames 0–4 have the
eyes open, 5–9 half closed (grumpy), 10–14 wide open; within each row the mouth is: open with
tongue, small "o", teeth showing, wide open smile, closed.

**Frames of `RIZBOD`**: 0 rest (hands on hips); 1 arm across the chest; 2 waving; 3 arm across
the chest; 4–5 one arm hanging down; 6–7 both arms raised; 8 rest; 9–11 shrug; 12 rest; 13 arm
down; 14 pointing; 15 pointing up.

### Saved state

Each line's usage record (section 4) is saved with the park: per line, its clip ID, times
used, period, period counter and maximum uses. Starting a new park or loading one clears all
records first. The byte layout of this part of the saved park (a chunk tagged `ZZIR`) belongs
in `docs/formats/` with the rest of the park file format. (confidence: high)

## Behaviour

### 1. The appearance scheduler

The scheduler runs on every running pass of the park (not while paused, R1), from the first
time the park view opens. It shares the evaluation clock of [`events.md`](events.md) §1.

**State kept for the whole program run** (not reset by a new or loaded park, not saved):
- the **interval** *k* (in evaluations), starting at **3**;
- an **evaluation counter** *c*, starting at 0;
- the **try state**: idle, peeking, waiting, or appearing; and a **try count**;
- the **on/off** setting (Options › Rizzo Off; on at start).

**At each evaluation** (in the order of events.md §1): the sources are rated (section 5), then
*c* ← *c* + 1, and if *c* is a multiple of *k* (or a terrain hint is pending, below), Rizzo is
on, and the try state is idle, an appearance **starts**: *c* ← 0, try state ← peeking, try
count ← 0, and the **idle timer** (section 5.1) is restarted. Then the mail step runs if the try
state was idle before this evaluation or an appearance has just started; otherwise it is
skipped.

**Terrain hint.** When three refused placements in a row set the hint flag (`objects.md`
"Invalid terrain"; the refusal counter is zeroed when the flag is acted on) and Rizzo is on, an
evaluation is made at once, without waiting for the clock, on that pass and on every following
running pass until an appearance can start (the flag is cleared when the scheduler starts an
appearance and when that appearance ends; also whenever the Advice source's pick runs in
terrain mode, §5.2, in any appearance including RIZME's; a RIZME appearance does not clear it
otherwise. Corrected 2026-11-30, cross-check with R13). Each such evaluation resets the clock
to now + 120 s and counts in *c*.

**On every pass**, after the above: if any fire exists (Fire 190–192) or Rizzo is off, the try
state is forced back to idle (a try in progress is abandoned, and an appearance that just
started is cancelled). Then, by state:

| State | On a pass |
|---|---|
| idle | nothing |
| peeking | if the current screen is not the park view (PDA, park map or any other), the try fails at once. Otherwise a **peek** is played (section 2). If the player clicked it: try count ← 0, state ← appearing. Otherwise: try count + 1, state ← waiting, retry time ← the time this pass started (before the peek played) + 6,000 ms. |
| waiting | once now > retry time: if try count < 6, state ← peeking; else give up: *k* ← min(*k* + 1, 5), state ← idle. |
| appearing | *k* ← **2**; the appearance is built and played (sections 5–8); then the idle timer is restarted and state ← idle. |

So the first appearance is due at the third evaluation of the program run (about 4 minutes in),
then every second evaluation (4 minutes) while the player keeps clicking the peeks, and every
third, fourth or fifth when six peeks in a row are ignored. A full ignored try is six peeks
starting about 6 s apart (≈ 33 s from the first peek to the end of the sixth); off the park
view it is six instant failures 6 s apart (≈ 30 s). Both are much shorter than the 120 s
evaluation interval, so in practice the mail step is skipped only by the terrain-hint
evaluations above. (confidence: high)

**What silences him** (confidence: high):
- **Rizzo Off** (Options): no peeks, no appearances; the mail step always runs. The microphone
  still speaks. The setting lasts for the program run.
- **Fire**: while any fire burns nothing happens; an appearance falling due during a fire is
  lost (the counter was reset) and the interval is unchanged.
- **Other screens**: tries made while the PDA, map or another screen is shown fail (the
  simulation keeps running there, `pda.md` §2).
- **Pause**: the scheduler doesn't run.
- **Sound Off**: he still peeks and appears and moves his mouth with the same timing, silently.

### 2. The peek

1. Draw *j* = `rand(3)`, then *v* = `rand(5)`. Peek video: *j* = 0 `WAVESI01` (left edge),
   1 `WAVBOT1` (bottom edge), 2 `HEDAPS01` (left edge). Call: clip 1000 + *v*, started with the
   video on the voice channel (section 9).
2. The video plays once at its own frame rate over the park view, transparent on index 253. It
   shows file frames 0 to *n* − 2 (*n* = frame count); the last frame of the file is never
   shown, and the picture is removed right after frame *n* − 2 is drawn (about 2.2 s for the
   24-frame clips at 10 fps, 2.75 s for `WAVESI01`). The simulation does not advance during the
   peek, and the time is not made up afterwards (section 12); window messages are processed.
3. A left mouse press in the park view whose point lies inside the peek's rectangle, edges
   included (*x* from left to left + width, *y* from top to top + height), is taken by the
   peek: it stops at once and counts as **clicked**. A press elsewhere goes to the park view as
   usual (a tool works normally during the peek).
4. The appearance **side** follows the peek: the bottom peek (*j* = 1) gives the **bottom**
   appearance, the two left-edge peeks the **left** appearance.

(confidence: high; the frame count shown is medium)

### 3. Building an appearance

When the peek was clicked (or at once for RIZME, section 11):

1. The **line limit** *L* = 3, or 4 when `rand(5)` = 0.
2. The sources are **sorted** by their Rizzo rating from the latest evaluation, highest first.
   The sort is stable and is applied to the game's single list of sources, which keeps the new
   order: ties keep the order the list had after the previous appearance. Before the first
   appearance the order is: Jokes, Advice, Promotion, Nature facts, Boss reminders, Getting
   started, Trampling, General mail, Gazebo requests, Fire-hydrant reminders, Trash reminders.
   (The mail step walks the same list, so its order changes too; see `events.md` §3.)
3. Walk the sorted list. For each source with a rating above 0, ask it for a line (its pick
   list, section 5). "None" skips the source. Each line found is added; stop when *L* lines
   are found or the list ends. One source gives at most one line per appearance.
4. With the first line found, the appearance draws one value *r* = `rand(32768)` (after three
   discarded draws) and sets *a* = *r* mod 4 and *e* = *r* mod 3: greeting clip 1100 + *a*,
   farewell clip 2200 + *a*, exit sound 1800 + *e*.
5. If no source gives a line, nothing appears (the clicked peek just ends).

(confidence: high)

### 4. Line usage records

Every line chosen through a pick list has a **record**, created the first time the line is
considered, with a **maximum uses** *u*<sub>max</sub> and a **period** *q* (both fixed per line,
below; most lines are *u*<sub>max</sub> = 1, *q* = 1), a use count of 0 and a **period
counter** of 0. Each time a pick list reaches the line:

- if it has been used *u*<sub>max</sub> times, it is skipped;
- otherwise its period counter is advanced, modulo *q*; unless the counter wrapped to 0, the
  line is skipped;
- otherwise it is chosen if its condition holds (and its use count goes up), else skipped.

So with *q* = 2 a line is only eligible on the 2nd, 4th, 6th … time its list reaches it, and
with *q* = 3 on the 3rd, 6th …, whether or not its condition held the other times; it is never
eligible the first time it is reached. The condition (and any random draw in it) is
evaluated even when the record makes the line ineligible. Records belong to the park (cleared
by New and Open, saved with it). A record keeps the limits it was created with: a line listed
twice with different limits uses the first. (confidence: high)

"Once" below means *u*<sub>max</sub> = 1, *q* = 1.

### 5. The sources

Each source has a **Rizzo rating** (an integer; above 0 means it may speak), set when the
sources are rated at an evaluation (or by RIZME). All ratings start at **1** when the program
starts. Ratings that a source does not set on some evaluation keep their old value.

#### 5.1 Time values

- **Idle time**: real time since the last of: any mouse press (or drag step) in the park view
  with any tool or none, the start of an appearance (section 1), the end of an appearance, or
  the park being created or loaded.
- **Park age**: real time since the park was created or loaded.

Both use the system's millisecond counter. Ratings read the idle time at the evaluation, before
a starting appearance restarts it; pick lists read it when the appearance is built, at most
about 33 s after that restart (a click on a peek does not count as a press in the park view).
So in a normal appearance the idle time seen by a pick list is under a minute, and the
conditions "idle time > 300 s" (2106) and "> 180 s" (2000, 2003) can only hold through
RIZME. (confidence: high)

#### 5.2 Advice (Rizzo only)

Rating: **1,000,000** while a terrain hint is pending ("terrain mode", noted for the pick).
Otherwise **0** when all of these hold, else **500,000**:
- idle time ≤ 300 s;
- *N* = 0, or (*G* / *N* ≤ 0.7 and (*F* + *P*) / *N* ≤ 0.4);
- park age ≤ 600 s, or *N* > 5;
- *X* < 11 (always true: *X* is always 0).

Pick, first eligible wins:
1. In terrain mode only, about the species last refused (`objects.md`), all with
   *u*<sub>max</sub> 255, *q* 1: an animal (mammal, bird or reptile) whose terrain mask has
   shallow water: **2103** ("This animal needs to be in the marsh"); an animal with deep water:
   **2101** ("…needs to be in the water"); any other type with shallow water: **2102** ("This
   plant needs to be in the marsh!"); with deep water: **2100** ("This plant needs to be in the
   water"). Whenever this step runs in terrain mode, it clears the pending terrain hint and
   zeroes the refusal counter, whether or not one of 2100–2103 is chosen. This holds in any
   appearance whose build reaches Advice, RIZME's included (§1; corrected 2026-11-30,
   cross-check with R13).
2. **2115** once if *I* > 19 (print the species checklist).
3. **2116** once if `rand(5)` = 0 (go play the bird-song game).
4. **2106** once if idle time > 300 s and *N* ≤ 5 (more species, biodiversity); only reachable
   through RIZME (section 5.1).
5. **2107** once if *X* > 10 (people bring trouble): never.
6. **2105** once if *N* ≥ 11 and *G* / *N* > 0.7 (good job, adaptable species).
7. **2104** once if *N* ≥ 11 and *G* / *N* < 0.6 (plant more adaptable species).
8. **2109**, then **2110**, each once, if ⌊(*n*<sub>M</sub> + *n*<sub>B</sub> +
   *n*<sub>R</sub>) / 4⌋ < *H* ("Your animals are very hungry", "…are starving"), where *H*
   is a running total that each census computation increases by the number of natural types
   with at least one individual whose starvation tally (`animals.md` §13) is above 0. *H* is
   never reset during the program run and not saved.
9. None.

(confidence: high)

#### 5.3 Getting started (Rizzo only)

Rating: **0** when idle time ≤ 180 s, and *n*<sub>M</sub> + *n*<sub>B</sub> +
*n*<sub>R</sub> > 2, and (park age ≤ 300 s or *n*<sub>M</sub> + *n*<sub>B</sub> +
*n*<sub>R</sub> > 3); otherwise **500,000**.

Pick: a coin chooses between **2000** ("a good way to start is by planting trees and shrubs")
and **2003** ("animals will come if you put in plants they can eat"), each once, condition:
*n*<sub>T</sub> + *n*<sub>S</sub> + *n*<sub>F</sub> < 5 and idle time > 180 s (so only through
RIZME, section 5.1). If that gave
nothing, a coin chooses between **2001** and **2002** (animals will come), each once, condition:
*n*<sub>T</sub> + *n*<sub>S</sub> + *n*<sub>F</sub> ≥ 1 and *N* ≤ 3. If still nothing, a coin
chooses between **2004** (field guide, computer button) and **2114** (the field guide is
useful), each once, no condition. Else none. (confidence: high)

#### 5.4 Nature facts (Rizzo only)

Rating: **1,000,000** until clip 7005 has been used in this park, then **600,000**. So it is
nearly always a candidate, and 7005 is normally among the lines of the first appearance in
each park (usage records are per park). It is not always first: Advice in terrain mode,
Promotion and Trampling can also rate 1,000,000, and ties follow the list order left by the
previous appearance, which carries over into a new park in the same program run.

Pick, all once, first eligible wins. "Coin" is a fresh draw (heads = eligible); "≥ *k* of *X*"
means the species' population; "*X* is hungry" means *X* has at least one individual and its
starvation tally is above 0.

| # | Clip | Condition | Says (in short) |
|---|---|---|---|
| 1 | 7005 | always | build a food web: plants first, then animals |
| 2 | 7000 | coin | the pond is teeming with fish |
| 3 | 8000 | coin and ≥ 6 Saguaro (71) | saguaro expansion folds |
| 4 | 8001 | coin and *n*<sub>F</sub> ≥ 6 | flowers as landing pads |
| 5 | 8002 | coin and *n*<sub>T</sub> ≥ 6 | trees are 80–90% water |
| 6 | 8003 | coin and ≥ 6 Bat (102) | only females suck blood |
| 7 | 8004 | coin and *n*<sub>B</sub> ≥ 11 | colourful male birds |
| 8 | 8005 | coin and ≥ 6 Owl (146) | owls turn their heads |
| 9 | 8006 | coin and ≥ 4 Cougar (109) | the cougar's many names |
| 10 | 8007 | coin and ≥ 6 Poison Oak (66) | poison oak cures warts |
| 11 | 8008 | coin and ≥ 6 Skunk (125) | skunks in August |
| 12 | 8009 | coin and ≥ 6 Beaver (105) | tail slaps |
| 13 | 8010 | coin and ≥ 6 Fox (113) | foxes' tails |
| 14 | 8011 | (coin and ≥ 6 Tree Frog (160)) or ≥ 6 Horned Toad (165) | frogs versus toads |
| 15 | 8012 | coin and ≥ 6 Tree Frog | the longest frog jump |
| 16 | 8013 | coin and *n*<sub>R</sub> ≥ 4 | reptiles are cold-blooded |
| 17 | 8014 | coin and ≥ 6 Alligator (157) | alligators versus crocodiles |
| 18 | 8016 | coin and Roadrunner (149) hungry | roadrunners love snakes |
| 19 | 8017 | coin and ≥ 1 Porcupine (119) | what porcupines eat |
| 20 | 8018 | coin and Black Bear (103) hungry | bears eat berries |
| 21 | 7001 | coin and ≥ 6 Black Bear | bears like fish |
| 22 | 8019 | coin and Mouse (116) hungry | mice eat seeds and nuts |
| 23 | 8020 | coin and Bobcat (106) hungry | bobcats like mice or chipmunks |
| 24 | 8021 | coin and ≥ 1 Coyote (110) and no Jackrabbit (114) | coyotes like rabbits |
| 25 | 8022 | coin and Fox hungry | what foxes eat |
| 26 | 8023 | coin and ≥ 51 Mouse and ≥ 51 Rat (122) and ≤ 1 Skunk | skunks eat mice and rats |
| 27 | 8024 | coin and Weasel (128) hungry | weasels need small mammals |
| 28 | 8025 | coin and Blue Jay (130) hungry | nuts and seeds |
| 29 | 8026 | coin and Eagle (135) hungry | eagles hunt small mammals or birds |
| 30 | 8027 | coin and Falcon (137) hungry | falcons hunt small mammals or birds |
| 31 | 8028 | coin and ≥ 11 Egret (136) | egrets like frogs |
| 32 | 8029 | coin and Canadian Goose (139) hungry | geese eat water plants |
| 33 | 8030 | coin and Owl hungry | what owls eat |
| 34 | 8031 | coin and Box Turtle (171) hungry | box turtles eat berries or water plants |
| 35 | 8032 | coin and any of Garter Snake (161), Copperhead (159), Kingsnake (163), Rattlesnake (167) hungry | what snakes eat |
| 36 | 7002 | coin and the same snake condition | snakes eat little rabbits |
| 37 | 7003 | coin and ≥ 6 Box Turtle | turtles eat frogs |
| 38 | 8033 | the same coin as row 37 (no new draw) | insects you can't see |
| 39 | 8034 | the same coin again | fish in the water |

Clip 8015 (the falcon and snakes) is never chosen. (confidence: high)

#### 5.5 Promotion (also mail)

Rating: **1,000,000** exactly when the criteria for the next ranger class hold (as the mail
rating, `events.md` §3.1), else 0. At *N* = 0 both the Rizzo and the mail rating are set to 0
(corrected 2026-11-30, cross-check with R13: this said "nothing is rated", which read as
keeping the old value or the starting 1). Pick by the **current** class
number when the appearance is built (the mail step of the same evaluation has normally just
raised it): class 1 (Duck) **5000**, 2 (Owl) **5001**, 3 (Wolf) **5002**, 4 (Elk) **5003**,
each once; otherwise (class 0, or that clip already used) **5004** once; else none. Each says a
promotion email from the boss is waiting; none names a class. In practice
the line plays only when the appearance starts at the evaluation that promoted the player.
(confidence: high)

#### 5.6 Boss reminders (also mail)

Rating: always **800,000**. Pick:

| # | Clip | *u*<sub>max</sub>, *q* | Condition | Says |
|---|---|---|---|---|
| 1 | 2408 | 2, 2 | *M* < 100 | "You'll get more money next year from taxes." |
| 2 | 2406 | 2, 2 | *M* < 100 | "Ah, it looks like you've run out of money." |
| 3 | 2400 | 1, 1 | years ≥ 10, *Y* ≥ 16, *I* ≥ 16 | "You're doing a swell job with this park!" |
| 4 | 2402 | 1, 1 | years ≥ 10, *Y* ≥ 26 | the best park in a long time |
| 5 | 2401 | 3, 3 | years ≥ 10, *Z* ≥ 20 | "this park is not too healthy" |
| 6 | 2404 | 1, 1 | each of *n*<sub>T</sub>, *n*<sub>S</sub>, *n*<sub>F</sub>, *n*<sub>M</sub>, *n*<sub>B</sub>, *n*<sub>R</sub> ≥ 2, and *I* ≥ 16 | "Nice park! You're a quick learner!" |
| 7 | 2405 | 3, 2 | years ≥ 2, *D* ≥ 4 | whip this park into shape |
| 8 | 2407 | 3, 3 | *N* ≥ 3 and *I* / *N* < 0.3 | identification backlog |
| 9 | none | | | |

*Z* is a running total like *D*: each census computation adds the number of counted species
whose latest 50-year graph point is 0 while the nine before it are all ≥ 2; never reset during
the program run, not saved. Clip 2403 is never used. These are the low-money hints of
`clock-and-money.md`. (confidence: high)

#### 5.7 General mail (also mail)

Rating: while a disaster is in progress (fire, kudzu, dump or alien tile present) the Rizzo
rating is left unchanged. Otherwise the mail rating is drawn (`events.md`), then with chance
2/3 the Rizzo rating is left unchanged; otherwise it becomes the mail rating (800,000 or 0)
with chance 2/3 and 0 with chance 1/3. It starts at 1, so this source is a low-priority
candidate until first changed.

Pick:
1. **2606** (*u*<sub>max</sub> 2, *q* 2): the mailbox holds ≥ 4 messages and a coin (drawn only
   then) — "check your email… only 20 messages". Messages are counted read or unread, after
   the mailbox has been trimmed to 19 (`events.md`) and without messages the player deleted.
2. **2607** (2, 2): the same with a fresh coin — "your emails are piling up".
3. **2605** (3, 2): *I* / *N* < 0.3 (false when *N* = 0) — "go work on the Identa-Species".
4. None.

(confidence: high)

#### 5.8 Gazebo requests (also mail)

Rating: with no Gazebo (*g* = 0) the Rizzo rating is left unchanged (it starts at 1). With a
Gazebo: **500,000** if clip 2500 is still unused and *V* > 0, **800,000** once 2500 has been
used, else 0. (A second value in the rule, apparently meant to count gazebo rentals, is never
set and is always 0.)

Pick: **2108** once if *g* ≥ 1 (the gazebo can be a money maker); **2111** once if the
never-set value > 2 (never); **2500** once ("now that you have some people stuff… people!").
Because of the starting rating of 1, 2500 can be said in a park without a gazebo when
higher sources have nothing to say. (confidence: high)

#### 5.9 Trampling (Rizzo only)

Rating: when *p* = 0 and *V* ≥ 1, or *p* < ⌊*V* / 20⌋: min(1,000,000, 20,000 · (*V* −
20 *p*) + 150,000); otherwise 0. (*p* counts Dirt Paths only.)

Pick: *t* = `rand(3)`, clip **1400 + *t*** once; if not eligible, **1404**, **1405**,
**1406** in order, each once. All say "put in paths so the plants don't get trampled". 1403 is
never used. (confidence: high)

#### 5.10 Jokes (Rizzo only)

Rating: **50,000** when `rand(20)` = 0, else 0. Pick, in sequence, each once and each only
after the previous one has been used: **2700** (born from an egg), **2701** (know any good
jobs?), **2702** (been in the park business a long time), **2704** (nice day, love this job),
**2705** (used to be a pond hustler). (confidence: high)

#### 5.11 Fire-hydrant and trash reminders (also mail, dead)

Both compare the Fire Hydrant and Trash Can counts with *X*, which is always 0
(`events.md` "Edge cases"), so after the first evaluation their Rizzo rating is always 0 and
their lines (1300–1308, 1200–1208, about hydrants and trash cans) are never spoken. A port
should reproduce "never". (confidence: medium-high, as R8's reading of *X*)

### 6. Playing an appearance

The appearance runs in its own loop: window messages and sound are processed, but no frames,
simulation work or evaluations happen until it ends (`events.md` §1). In order:

1. Rizzo's area (bottom: 196 × 312 at (222, 168); left: at (0, 168)) is captured from the
   screen as the background for the speaking part.
2. **Entry** video plays (bottom `BHEAVE01`, left `JIN`), as for the peek: frames 0 to
   *n* − 2 at the file's rate, no sound.
3. Pause 250 ms (the loop doesn't even process messages; clicks are handled later).
4. **Snack scene**, bottom appearances only, when `rand(30)` = 0: a coin picks `PICTEE` or
   `CATFLY01`; the screen is redrawn without the entry picture, the scene plays, then Rizzo
   speaks clip 2703 with its built-in script. Pause 250 ms.
5. **Greeting**: clip 1100 + *a* with its built-in script.
6. Pause 250 ms.
7. **Lines**, in the order found. Before every line except the first, with chance 1/3
   (`rand(3)` = 0) a **filler** clip 6000 + `rand(14)` is spoken first. Lines follow each other
   with no pause.
8. Pause 250 ms.
9. **Exit** video (bottom `JUMPDIS1`, left `JOUT`), with sound 1800 + *e* started on the voice
   channel at its start. From here on clicks no longer dismiss him.
10. The park view is redrawn.

A speaking step (5, 7 and the snack line) is section 8. At the end of each of steps 2, 4, 5,
each filler and each line in step 7, and step 7 itself, the appearance **waits until the voice
channel finishes playing** (keeping sound playback serviced, without processing window input)
before moving on to the 250 ms pause or next line. When the appearance ends and tears down
(whether normally after step 10 or after dismissal), restoring the park view as the active
screen triggers an immediate full-screen 640 × 480 redraw from the park's off-screen buffer.
(corrected 2026-11-30, cross-check with R14) A typical bottom appearance with three lines lasts
the entry (~0.3 s), three 250 ms pauses, the greeting (~2 s), the lines (each at least as long
as its mouth script and its voice clip, typically 3–10 s) and the exit (~0.6 s). (confidence:
high)

### 7. Dismissing him

A left mouse press anywhere in the game window while steps 2–8 run (or are about to: presses
made during a pause are handled at the next message check) dismisses him once:
1. the farewell clip 2200 + *a* is spoken in full with its built-in script (cutting the voice
   that was playing);
2. the current entry or line stops, the remaining steps are skipped, the exit video and
   exit sound are skipped, and the park view is redrawn at once.
Further presses are ignored. (confidence: high) Exception: the snack scene cannot be stopped;
see "Dismissed during the snack scene" in Edge cases (corrected 2026-11-30, cross-check with
R13).

### 8. Speaking: mouth and gesture scripts

A speaking step takes a voice clip, a mouth script and a gesture script.

1. The voice clip starts on the voice channel (section 9). The mouth and gesture scripts
   themselves do not wait for it: frame timing comes only from the scripts (after the script
   finishes, the appearance waits for the voice channel to finish playing; see step 3 below).
2. The step then runs in **ticks** of 125 ms measured from the start: tick *t* is computed, then
   its picture is drawn at 125 · (*t* + 1) ms. When the machine runs more than a tick late,
   drawing is skipped for that tick and the deadlines are caught up; the scripts never slow.
3. In each tick both scripts advance by these rules. The step ends after the tick in which
   the mouth script reaches `E`: `E` is read at the end of the last `R` or `W` tick, that
   tick is drawn and counted, and `E` itself adds no tick. So a mouth script lasts
   Σ (1 per `R`, *n* per `W`*n*) ticks; `R0,W2,E` lasts 3 ticks, 375 ms, its last picture drawn
   at 375 ms. The gesture script does not end the step, and if it reaches
   `E` first the body keeps its last frame. The voice is **not** stopped at the end of the
   script; instead, once the speaking step returns (for the snack line, greeting, each filler,
   and each line), the appearance **waits until the voice channel finishes playing** before
   proceeding to the 250 ms pause or the next line. Thus an over-long voice clip plays to its
   end rather than being cut off by the next line (with Sound Off or a microphone report
   holding the voice channel, the wait is 0 ms; only dismissal's farewell cuts a clip
   currently playing, and a dismissed snack scene's clip 2703 cuts any remaining farewell
   audio). (corrected 2026-11-30, cross-check with R14)

**Mouth script** (head):
- `R`*n*: show `RIZHEAD` frame *n* (0–14, counting from 0 in the file) for this tick, and read
  the next token for the next tick. So `R` lasts **one tick**.
- `W`*n*: wait **n ticks** in total (this one included), then go on with the next token.
- `E`: end.

**Gesture script** (body):
- `R`*n*: show the rest frame (file frame 0) for this tick; the number is ignored (the data
  always says `R1`).
- `W`*n*: wait *n* ticks, as above.
- `S`*n*: play gesture *n*: show frame *s*<sub>n</sub> this tick, then advance one frame per
  tick for *l*<sub>n</sub> − 1 ticks, then hold the last frame one more tick; *l*<sub>n</sub> +
  1 ticks in all. Starting frames and lengths, counting from 0 in the file:

  | *n* | frames shown | *l*<sub>n</sub> | looks like |
  |---|---|---|---|
  | 0 | 0, 1, 2, 3 | 4 | wave |
  | 1 | 6, 7 | 2 | both arms up |
  | 2 | 4, 5 | 2 | arm down |
  | 3 | 10, 11, 12, 13 | 4 | shrug, back to rest |
  | 4 | 14, 15, then 0, 1 | 4 | point; runs past the last frame and wraps to the start |
  | 5 | 14, 15 | 2 | point |
- `E`: the body holds its frame.

**Composition**, every drawn tick: restore the captured background of Rizzo's area, draw the
current `RIZBOD` frame at Rizzo's origin, then the current `RIZHEAD` frame at origin + (62, 42),
both with index 253 transparent, and show the area. Before the first `R`, a video shows the
frame it was left at (both start on file frame 0 when the appearance is built).

Checked against the data: the mouth scripts' total ticks × 125 ms match their voice clips'
lengths (median ratio 1.01 over all 135 scripts), so `W` counts 125 ms ticks. The frame
numbering is from the data: `R0`–`R14` use all 15 head frames, and each row of five mouth
shapes keeps one eye state. (confidence: high for tokens and tick; medium-high for the frame
numbering; low for the wrap in gesture 4, which depends on the Smacker library's behaviour
past the last frame)

### 9. The voice channel

Rizzo's clips, the peek calls, the exit sounds and the visitor remarks share one **voice
channel**: starting a clip there stops the one playing. While a **microphone report** is
queued or playing (section 10), every other request on the voice channel is ignored, so a
visitor remark or a Rizzo line made then is silent (Rizzo still moves his mouth). With sound
off (Options) nothing plays. (confidence: high)

### 10. The microphone report

`interface.md` describes the tool; `animals.md` §15 the animal rules. Complete rules:

- The pick plays 20010 (an effect, not the voice channel). A visitor speaks a remark
  (`visitors.md` §9), Kudzu plays 4003; a natural type not available to the player says nothing
  more (R11's answer in `interface.md`).
- Otherwise a **queue** of type 10 clips is built and handed to the voice channel. It replaces
  any queue still waiting; a clip already playing finishes first. Clips play one after another:
  the sound service checks every 50 ms (10 ms on some systems) whether the voice channel is
  idle and then starts the next clip, so the gap between chained clips is 0–50 ms plus the
  main loop's delay. When the last clip ends, the queue is gone and the channel is free again.
- *b* (0 or 1) is the individual's **voice**: line *x* + 0 is about "him", *x* + 1 about "her".
  It is fixed for the individual's life and effectively arbitrary (`animals.md` §15).
- θ = 0.2 × the type's total unhappiness (single precision); a cause **qualifies** when its
  running value (`plants.md` §11, `animals.md` §13) is strictly greater than θ. The total is
  not saved with the park, while the cause values are. After a load it is 0, so θ = 0 and
  every cause with a non-zero running value qualifies, until the next weekly final pass folds a
  week into the total. This applies to plants and animals alike. (corrected 2026-11-30,
  cross-check with R13)

**Report type.** A water form reports as its land form (`animals.md` §15). A tree sapling or
pole reports as the **mature** tree of its line (the last stage reached by following "next
stage", `objects.md`): its name, its availability and the cause tallies are the mature
type's (plants.md §11 records stage losses there too), while the content test uses the
individual's own health and maximum. So a sapling of an available tree speaks; name clips
exist only for mature trees. Every other type reports as itself.

**1. Name**: 28000 + the report type's ID.

**2. Content** (health ≥ 0.6 · *h*<sub>max</sub>):
- plants: one of **2913** + *b* ("He is thriving!"), **2915** + *b* ("He has been happy living
  in this park so far") by coin;
- animals: as `animals.md` §15 (2900 + *b* "lots of food", 2911 + *b* "plenty of food
  sources", 2909 + *b* "a nice park for him to grow in"; the extra 2902/2904 + *b* "likes your
  park" / "happy living here"), except that the extra line needs the **water** tally to be
  exactly 0 (not climate). Animals take no water losses, so for them the extra line depends
  only on *f* ≥ 6 and a good suitability rating.

**3. Unhappy, alive** (plants and animals): 3000 + *b* ("Ouch! He is not a happy camper!"),
then in this order:
- water, if it qualifies: when the type's rainfall classes, read as a number, are below the
  park's rainfall class number, **too wet**: one of 3034 + *b* ("He has too much water!"),
  3036 + *b* ("too darn much water") by coin; otherwise **too dry**: 3032 + *b* ("He is very
  thirsty");
- disturbance, if it qualifies: 3021 + *b* ("too many people around");
- climate, if its value is not 0 (any amount): one of 3002 + *b* ("too cold here"), 3006 + *b*
  ("wants to live in a warmer place"), 3013 + *b* ("begging you to do something about the cold
  weather"), 1/3 each;
- predation, if it qualifies: one of 3016 + *b* ("too many predators"), 3018 (single voice,
  "can't reproduce fast enough"), 3019 + *b* ("all his brothers and sisters are getting
  eaten"), 1/3 each;
- starvation, if it qualifies: one of 3004 + *b* ("not enough to eat"), 3009 + *b* ("might
  just be whiny"), 3011 + *b* ("make them a lot happier"), 3015 (single voice, "Please, can we
  have more food?"), 1/4 each.

**4. Dead plant** (a dead plant still on its tile; its health is 0): with chance 1/10 first
**3023** (single voice, Rizzo humming "da da da…"), then **3030** + *b* ("He is dead."), then
each cause that **qualifies** (strictly above θ, climate included), in this order:
- water: as above (3034/3036 or 3032, + *b*);
- disturbance: 3021 + *b*;
- climate: 3002, 3006 or 3013 + *b*, 1/3 each;
- predation: **3028** + *b* ("His species was over eaten");
- starvation: one of **3024** + *b* ("He starved to death"), **3026** + *b* ("He's starved!")
  by coin.

Plants have no starvation tally in practice, so their starvation lines never come. There is no
age line. (confidence: high for the rules; the clip contents were transcribed)

### 11. RIZME

Typing RIZME in the park view (interface.md "Keyboard") re-rates every source at once (as an
evaluation does, but without the census-driven clock, the mail step, the counter *c* or the
try state), then builds an appearance (section 3) and plays it at once: no peek, always the
**bottom** side. It ignores Rizzo Off and fires. If no source gives a line, nothing happens. It
does not restart the idle timer. The new ratings and the re-sorted list stay in effect.
(confidence: high) It does not clear a pending terrain hint at its start or end; only the
Advice pick in terrain mode, if the build reaches it, clears it (§1; corrected 2026-11-30,
cross-check with R13).

- **Census.** The re-rating brings the census up to date by the usual rule (`events.md` §2:
  only if simulation work has run since the last computation), so it can add to the running
  totals *D*, *H* and *Z*.
- **Try in progress.** RIZME does not touch the try state: a peek cycle in its waiting phase
  carries on afterwards. Typed while a peek is playing (keys are processed then), the RIZME
  appearance plays at once, inside the peek, and the peek resumes afterwards. (confidence:
  medium)
- **Paused.** It works while the game is paused (nothing checks the pause); the census is then
  not recomputed unless work ran since the last computation.

### 12. Effect on the game clock

Peeks (section 2) and appearances (sections 6–8) run inside one pass of the game's main loop,
after that pass has done its frame work. In R1's terms (`clock-and-money.md`, "Real-time
pacing"):
- **No catch-up.** Each 125 ms frame's work and redraw happen once, right after the frame's
  deadline passes (R1's wording). In detail: the first pass that finds the deadline passed
  re-arms it at now + 125 ms, and the work and redraw run on the pass after that. After a
  peek or an appearance, the next pass finds the current frame's work already done, so it
  only re-arms the deadline at now + 125 ms; the
  frame after that runs the normal *r* units. The catch-up factor *k* only exceeds 1 when a
  frame's own work and redraw run past its deadline, so the whole stall is lost to the
  simulation. (A stall that begins on the very pass that re-armed the deadline would be
  caught up, but the loop runs many passes per frame, so this is rare.)
- **Week floor.** The 5 s floor counts from the week's actual start and is not moved. A stall
  during a week's work delays the end of that work by the stall, so the week lasts about
  max(5 s, work time + stall): it grows by the stall minus the week's slack (5 s less its work
  time, about 0.5–1 s in a small park). A stall after the work is done delays the next week's
  start to the end of the stall if that is past the floor.
- **Per event**: a peek loses about 2.2 s (`WAVBOT1`, `HEDAPS01`) or 2.75 s (`WAVESI01`); an
  appearance loses its whole length (entry, pauses, speech, exit; typically 10–30 s).
- **Not stalling**: the microphone report, visitor remarks and Rizzo's voice queue play
  through the sound service without blocking; the clock runs on. The scheduler's 6 s waits
  between peeks do not stall either.

(confidence: high for the order of the frame work and the lost stall; medium for the slack
arithmetic, which rests on R1's work estimates)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Evaluation interval | 120,000 ms (2 × 60,000) | hard-coded (also `events.md`) | high |
| Appearance interval *k* | starts 3; 2 after an appearance; +1 after six ignored peeks, at most 5 | hard-coded | high |
| Peek retries | 6 tries, each 6,000 ms after the start of the previous one | hard-coded | high |
| Lines per appearance | 3, or 4 with chance 1/5 | hard-coded | high |
| Filler chance | 1/3 before each line after the first; 14 fillers 6000–6013 | hard-coded | high |
| Pauses | 250 ms after entry, snack scene, greeting and lines | hard-coded | high |
| Snack scene chance | 1/30, bottom side only | hard-coded | high |
| Script tick | 125 ms | hard-coded; consistent with clip lengths | high |
| Head offset | (62, 42) from the body origin | hard-coded | high |
| Rizzo's area | 196 × 312 | hard-coded | high |
| Transparent index | 253 | hard-coded | high |
| Gesture table (start, length) | S0 (0, 4), S1 (6, 2), S2 (4, 2), S3 (10, 4), S4 (14, 4), S5 (14, 2), rest frame 0 | hard-coded | high (frame numbering medium-high) |
| Source ratings | 1,000,000 / 800,000 / 600,000 / 500,000 / 50,000 and the formulas in section 5 | hard-coded | high |
| Advice thresholds | idle 300 s, park age 600 s, *G*/*N* 0.7 and 0.6, (*F*+*P*)/*N* 0.4, *N* 5 and 11, *I* > 19 | hard-coded | high |
| Getting-started thresholds | idle 180 s, park age 300 s | hard-coded | high |
| Report thresholds | content 0.6 · *h*<sub>max</sub>; θ = 0.2 · total unhappiness | hard-coded | high |
| Sound service period | 50 ms (10 ms on some systems) | hard-coded | medium |
| Peek positions, video positions | section "Videos" | hard-coded | high |

## Edge cases and quirks

- **The peek must be clicked.** An unclicked peek is the only thing most players see; six of
  them in a row lengthen the wait to the next try. While peeks play, the game stands still for
  their length (about 2.2–2.75 s each), and that time is lost (section 12). This matches the
  long months in `verify-wave1.md` (see How to verify). (confidence: high)
- **Idle-time lines.** The idle timer restarts when an appearance starts, so 2106, 2000 and 2003
  (which need more than 300 s or 180 s of idle time when the lines are picked) are never said
  in a normal appearance, only through RIZME. (confidence: high)
- **Ratings that stick.** General mail and Gazebo requests keep their Rizzo rating on some
  evaluations, and all ratings start at 1, so these two can speak with a stale or starting
  rating (for example 2500 with no gazebo). (confidence: high)
- **Re-sorting.** Each appearance re-sorts the source list in place by Rizzo rating; ties keep
  the previous order; the mail step walks the re-sorted list. (confidence: high)
- **Terrain-hint storms.** A terrain hint raised while a try is in progress makes the game
  evaluate on every running pass, without the mail step, until the try ends; each counts in
  *c*. (confidence: medium-high)
- **Fire eats the appearance.** An appearance falling due during a fire resets *c* and is
  dropped. (confidence: high)
- **Promotion line timing.** The promotion line only comes if the appearance starts at the
  promoting evaluation. (confidence: high)
- **Over-long voice clips** are **not** cut by the next line: after the snack line, greeting,
  each filler and each line finishes its mouth script, the appearance waits until the voice
  channel finishes playing before the 250 ms pause or next line (0 ms with Sound Off or while
  a microphone report holds the voice channel). (corrected 2026-11-30, cross-check with R14)
- **Dismissed during the snack scene**: the farewell plays, the scene runs to its end (it
  cannot be stopped), then clip 2703 starts with no Rizzo drawn and the appearance ends.
  Precisely: the farewell is spoken in full while the scene is held, the park view is redrawn,
  the scene then draws its remaining frames over it, clip 2703 starts on the voice channel and
  its mouth script stops immediately before tick 0 (0 ms of script, no picture drawn), the
  post-step voice wait blocks until 2703's **audio** finishes playing (~3.83 s with Sound On;
  0 ms with Sound Off or while a microphone report holds the voice channel), the 250 ms pause
  runs, and then tearing down the appearance restores the park view as the active screen,
  which immediately triggers a full 640 × 480 redraw from the park's off-screen buffer and
  erases the scene's leftover last frame. (corrected 2026-11-30, cross-check with R14;
  confidence: high)
- **Leftovers between steps**: speech repaints only Rizzo's area, so the parts of the snack
  scene's last frame outside it (only `CATFLY01` reaches outside; `PICTEE` lies inside) stay on
  screen through the snack line, greeting and lines,
  until the exit video paints over them or the final redraw. The exit video composes over the
  park as it was before the appearance, not over his last picture. (added 2026-11-30, R13;
  question 3)
- **The last frame** of entry, exit, peek and snack videos is never shown (section 2).
- **Gesture 4** runs two frames past the end of `RIZBOD` and wraps (low).
- **Timestamps** are kept as single-precision milliseconds of system uptime, so on a machine up
  for many hours (beyond about 4.6 h, 2<sup>24</sup> ms) times are rounded to 2 ms or more. Not
  worth reproducing.
- **Running totals** *H*, *Z* (and R8's *D*, *I*) belong to the program run: a new park inherits
  them.

## How to verify

1. Start a new park and let it run on the park view: around the third two-minute evaluation (≈
   4 min) a hand waves in at the left edge or bottom centre, or Rizzo's head peeks in at the
   left, with "Yoo-hoo!"-style calls, up to six times about 6 s apart. The game clock stops
   while each peek plays.
2. Click a peek: Rizzo heaves up from the bottom centre (after a bottom wave) or jumps in at the
   left (after a left peek), greets ("Okay, here's the deal." etc.), and his first line in a
   new park is normally 7005 ("Here's a hint for good park health…"). He jumps out with "Here I go!",
   "Okay, bye!" or "See you later, alligator!".
3. Click while he talks: he says "Hmph!" (or another farewell) and vanishes without the exit
   jump.
4. Place a fish-only or water plant on land three times in a row and click the next peek: the
   first line is "This plant needs to be in the water" (or marsh / animal variants).
5. With money below $100, Rizzo says "You'll get more money next year from taxes" or "looks
   like you've run out of money": at most twice each per park, never the first time the boss
   reminders are asked for a line in the park, then on every second time (section 4).
6. Start a fire: no peeks while it burns. Type RIZME during the fire: he appears anyway, from
   the bottom.
7. Open the PDA for a few minutes: no peeks appear there.
8. Record a speaking line and step through frames: the head changes at most every 125 ms; a
   `W2` holds a mouth shape for 375 ms.
9. Microphone on a dead plant: the name, sometimes humming, then "He is dead." / "She is dead."
   and the cause lines.

Observation status: observed 2026-11-30 (R10, one ignored cycle), compared with O2
(`verify-wave1.md`) and O3a (`m4-comparison.md`).
- **R10 run.** New park (Easy-level start, $15,000), untouched, sampled every 0.5 s with
  screenshots (deleted afterwards). Six peeks started at 234, 240, 246, 252, 258 and 264 s of
  sampling (the sampler started a few seconds after the park), exactly 6 s apart. Their
  sides were bottom, bottom, left (head, about 2 s), then three left-edge hands (about 2.5 s
  each, in five shots). So the side is drawn **per peek**, as §2 says; consecutive peeks of
  the same side are just chance. Months: Dec '00 to Apr '01 each took 20.5 s; Apr '01 took
  22.5 s (one peek, +2.0 s); May '01 took 29.0 s (five peeks, +8.5 s, about 1.7 s each);
  Jun '01 took 19.5 s.
- **Timing of the first try.** Evaluations fall at about 0, 120 and 240 s of running time, so
  the first peek cycle is due at about 240 s. R10 saw it at about 237 s after the park opened,
  O3a at 241 s, and O2 at 252–262 s. Fits.
- **Long months.** A cycle is six peeks starting 6 s apart, each stalling the game for about
  2.2 s (`WAVBOT1`, `HEDAPS01`) or 2.75 s (`WAVESI01`). Each stall lengthens the week it
  falls in by the stall minus that week's slack (section 12), so about 1.2–2.75 s per peek.
  Observed per-peek losses: R10 about 1.7 s (+8.5 s for five peeks in May '01); O3a about
  2.1 s (+10.7 s); O2 about 2.6 s (+12.8 s). O2's and R10's April each held one peek
  (+2.3 s and +2.0 s).
- **O3a's list** of bottom-edge peeks at 241, 247, 259 and 265 s fits a six-peek cycle with
  two unlisted peeks at about 253 and 271 s. O3a looked for the bottom-edge hand (`WAVBOT1`)
  only, so those two were most likely left-edge peeks. That accounts for the gap between 247
  and 259 s and for five peeks in its May '01 (247, 253, 259, 265, 271; +10.7 s). O2
  likewise noticed only the left-edge ones.
- **"Twice in about six years"** does not fit. If no peek is clicked, *k* goes 3 → 4 → 5, so in
  24 minutes of running on the park view the cycles start at evaluations 3, 7 and 12 (about
  4, 14 and 24 min). That is about 18 peeks, two-thirds of them at the left edge. The timed
  run covered only about 13 months, which holds just the first cycle. For the six-year remark,
  either much of the run was paused or off the park view, or later cycles went unnoticed. A
  long unpaused observation that counts peeks would settle it.
- Its "noisy, wrongly coloured background" in Rizzo's box should be the park view (index 253
  transparent). The noise is probably the screen capture under Wine.

## Confidence and open questions

Per claim: **high** for the scheduler, peeks, click-to-summon, sources, ratings, pick lists,
usage records, the appearance sequence, dismissal, token meanings and the 125 ms tick, the
microphone rules; **medium-high** for the video frame numbering (from the data, not the
library); **medium** for colour mapping, the never-shown last frame and the sound service
period; **low** for gesture 4's wrap.

Open questions:
1. What `RIZBOD` shows during gesture 4 after frame 15 (wrap to 0 and 1, or a hold on 15).
   A frame-by-frame recording of a line with `S4` settles it.
2. How the Smacker library maps the video colours onto the game palette (nearest colour is
   assumed), and so exactly which pixels are transparent.
3. The groups this executable never uses (1500, 1600, 1700, 2300, 2800, 0) were presumably for
   the missing tutorial; their scripts and timing are unknown.
4. Whether O2's "twice in about six years" means the cycles really are rarer than section 1
   predicts (see How to verify).

## Questions from implementation

1. **(3G) The promotion's Rizzo rating at *N* = 0.** §5.5 says nothing is rated when
   *N* = 0, and §5 that ratings start at 1 and keep their value when not set. Read
   literally, an empty park's first appearance of a program run can say 5004 ("a promotion
   email from the boss is waiting") when fewer than three higher sources have a line, with no
   such email. Does the Rizzo rating stay at its old value (the port's reading), or is it set
   to 0 as `events.md` question 1 has the port do for the mail rating?

   **Answer (R13, 2026-11-30):** It is set to 0. At *N* = 0 the promotion source sets both its
   Rizzo and its mail rating to 0. Otherwise it sets both every time it is rated: 1,000,000
   when the next class's criteria hold, else 0. The promotion source never keeps a stale or
   starting rating, so an empty park can't say 5004 through it. §5.5 corrected; the "Ratings
   that stick" edge case (General mail and Gazebo requests only) stands. Confidence: high.
   Port: change: set the Rizzo rating to 0 at *N* = 0.
2. **(3G) The terrain hint after a RIZME appearance.** §1 clears the hint "when an
   appearance ends"; does that include an appearance RIZME started (the port: yes), or only
   the scheduler's (whose end also restarts the idle timer)?

   **Answer (R13, 2026-11-30):** Only the scheduler's. The scheduler clears the hint flag when
   it starts an appearance and again when that appearance ends. RIZME re-rates, builds and
   plays its appearance without clearing the flag at its start or end. In practice a RIZME
   appearance usually clears it anyway. While a hint is pending, the re-rating puts Advice at
   1,000,000 in terrain mode, so Advice is near the top of the sorted list. Its pick in terrain
   mode clears the flag (and zeroes the refusal counter) whether or not a terrain line
   (2100–2103) is chosen. That holds for any appearance, scheduled or RIZME, whose build
   reaches the Advice source. A RIZME appearance whose build stops before Advice leaves the hint
   pending. That happens when three or four sources sorted ahead of Advice already gave lines:
   sources also rated 1,000,000 that come earlier in the list. §1, §5.2 and §11 corrected.
   Confidence: high. Port: change: don't clear on RIZME's end; clear when the Advice pick runs
   in terrain mode.
3. **(3G) What is on screen between the parts of an appearance.** During the 250 ms pause
   after the entry video, is its last frame still shown (the port keeps it), and when the exit
   video starts, is Rizzo's last speaking picture still under its transparent pixels (the
   port removes it first; `JUMPDIS1` is larger than his area)? The same for the snack
   scene's last frame (`CATFLY01` reaches outside his area) once the snack line starts (the
   port removes it).

   **Answer (R13, 2026-11-30):** Nothing is cleared between steps unless stated. Each step
   draws over the screen as the previous step left it, and the speaking steps repaint only
   Rizzo's area.
   - **How each part draws.** Each video composes its frames over a capture of the screen under
     its rectangle, transparent pixels showing the capture, and only the parts a frame changes
     are put on screen. For the entry and exit videos the capture is taken when the appearance
     starts, before the entry plays, so both compose over the park as it was before Rizzo
     came. Speaking (§8) repaints exactly his area: the park as
     captured at the start, plus his body and mouth.
   - **Entry pause.** The entry's last shown frame stays on screen through the 250 ms pause
     (the port is right). The greeting then repaints his area; any part of the entry's last
     frame outside his area stays until the end.
   - **Snack scene.** Just before it the park view is redrawn, which removes the entry
     picture. The scene's capture is taken at that moment, and its last shown
     frame stays. The snack line and all later speech repaint only his area. So the parts of
     `CATFLY01` outside his area **stay visible** (`PICTEE` lies entirely inside it) through
     the snack line, greeting and lines, until the exit video paints over them or the park
     view is redrawn at the end (or on a dismissal). The port's removal is a change from the original.
   - **Exit.** Nothing is redrawn before it, but the exit composes over the park captured
     before the appearance, not over the current screen. Wherever a frame paints, the
     transparent pixels show that park, not his last speaking picture. Parts of the exit
     rectangle that a frame doesn't change keep what was there. A video's first frame normally
     paints its whole rectangle (a data matter: a Smacker key frame), so in practice his
     picture is gone inside the exit rectangle from the first frame. The port's removing it
     first looks the same there. Outside the exit rectangle any leftovers (the snack's) stay
     until the park view is redrawn after the exit.

   Confidence: high for the order of redraws and captures; medium for the first exit frame
   covering its whole rectangle (check the files). Port: keep the snack's last frame outside
   his area until the exit or the end; the entry and exit handling can stay.
4. **(3G) Dismissed during the snack scene.** The edge case says the scene runs to its end,
   then 2703 starts with no Rizzo drawn (medium confidence). The port stops the scene and
   speaks the farewell at once, as for the entry. Is the scene really unstoppable?

   **Answer (R13, 2026-11-30):** Yes, it is unstoppable. Dismissal stops the entry video, the
   speech and the exit video, but the snack scene is not one of them. A click during the scene
   (the scene keeps handling window input) goes like this:
   1. Rizzo speaks the farewell in full, in his area, while the scene is held.
   2. The park view is redrawn at once.
   3. The scene carries on, drawing its remaining frames over the redrawn view, to its end.
   4. Clip 2703 then starts: its sound plays to its end, but no picture is drawn, since the
      speech stops before its first frame.
   5. The usual 250 ms pause follows, and the appearance ends without running the exit step's
      redraw; however, tearing down the appearance immediately restores the park view as the
      active screen, which triggers a full 640 × 480 redraw from the park's off-screen buffer
      and erases the scene's last frame at once (see Question 5; corrected 2026-11-30,
      cross-check with R14).

   The edge case is corrected. Confidence: high (corrected 2026-11-30, cross-check with R14).
   Port: see Question 5 below.
5. **(O3d, 2026-11-30) Dismissed snack scene: 2703 duration and automatic clearing.** In O3d's
   `CATFLY01` mid-scene dismissal burst (`docs/research/observations/rizzo-pda-comparison.md`),
   after `CATFLY01` finished at 6.125 s, its final frame stayed frozen on screen for 3.875 s
   (6.125–10.000 s, matching clip 2703's 3.625 s script / 3.83 s audio plus the 250 ms pause)
   while 2703 played with no picture, and then vanished completely by itself at 10.125 s on
   bare land with no input, scroll, overlay or date change. Does 2703 still block for its
   script/sound duration while dismissed before returning to the park view (whose next 125 ms
   frame redraws the screen), or does something else trigger the redraw at 10.125 s? (Port:
   changed to wait `2703`'s 3,625 ms + 250 ms pause and clear the residue on the next 125 ms
   park frame, matching O3d.)

   **Answer (R14, 2026-11-30):**
   - **Why 6.125–10.000 s lasted ~3.875–4.000 s (audio wait, not mouth script):** After
     `CATFLY01` finishes its remaining frames, the snack step starts clip 2703 on the voice
     channel first and then enters its mouth-script loop. Because dismissal set the speech
     stop flag, the loop exits immediately **before tick 0** — **0 frames drawn and 0 ms of
     mouth script**. Immediately upon returning from the snack step, the appearance runs its
     standard **post-step voice wait** (the same wait runs after entry, snack, greeting, each
     filler, and each line): it polls the voice channel and blocks until clip 2703's **audio**
     finishes playing (~3.83 s with Sound On; **0 ms** with Sound Off or while a microphone
     report holds the voice channel), servicing sound playback without pumping window input.
     The unconditional **250 ms** post-snack pause then runs (`~3.83 s + 0.25 s ≈ 4.08 s`
     with Sound On; `0.25 s` with Sound Off). In O3d's 8 Hz (125 ms) capture, `f=049`
     (6.125 s) to `f=081` (10.125 s) is 4.000 s, matching ~3.83 s audio + 0.25 s pause within
     one 125 ms sample interval.
   - **What clears the frozen frame automatically at 10.125 s:** Once the 250 ms pause ends,
     the remaining steps (greeting, lines, exit and the exit step's redraw) are all skipped
     because the appearance is dismissed, and the appearance immediately tears down. Teardown
     restores the park view as the active screen handler; re-activating an already-initialized
     park view automatically refreshes its controls, repaints the root view onto its
     off-screen buffer, and blits the entire 640 × 480 off-screen buffer to the window. That
     teardown redraw erases `CATFLY01`'s frozen last frame **immediately** when the 250 ms
     pause ends — without waiting for any input, scroll, overlay, date change, or even another
     125 ms park frame.
   - **Does the port's O3d fix match?** Mostly, with two minor nuances:
     1. Clearing the snack residue right after the 250 ms pause matches the observable visual
        result (the original clears immediately on teardown rather than waiting an extra 125 ms
        park frame).
     2. Waiting 2703's 3,625 ms mouth script + 250 ms pause (3,875 ms) is close to the
        original's ~3.83 s audio + 250 ms (~4.08 s) when Sound is On, though strictly the
        original waits for **2703's audio playback** (so **0 ms + 250 ms** when Sound is Off
        or while a microphone report holds the voice channel, and ~3.83 s + 250 ms when Sound
        is On). Also note the general §8 correction discovered here: after every speaking step
        (snack, greeting, filler, line), the original waits for any still-playing voice clip on
        the voice channel to finish before proceeding to the pause or next line.

   §6, §8, Edge cases and Question 4 are corrected. Confidence: high.

# Email, events and promotions: behaviour spec

> Provenance: research task R8; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); data
> `COMPUTER.SPD` (email texts), `RIZZO.SPD` (boss voice clips), `SIMPARK.SPD` (object table) and
> `DATA/SIMPARK.SMK` (certificate bitmap) from the player's copy; 2026-11-30.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: pending.

## Summary

The park's mailbox receives messages from a small set of **event sources** that the game
evaluates every two minutes of real time while the simulation runs. Each source looks at a
census of the park (species present per category, how well they suit the climate, visitors,
gazebos, paths, trash cans, identifications) and at random rolls, and may add one message. One
source is the ranger **promotion**: when the park meets the criteria of the
player's current ranger class, a promotion message arrives and the class rises by one. Messages
are read on the PDA's Email page. Some offer **Yes/No** (gazebo rentals, gifts, a camping
permit); some pay money the first time they are read and closed (promotions, donations, an
inheritance). At Elk Class the Park menu offers **Print Certificate**, which prints the
certificate bitmap with the player's name, the date and a code.

Related specs: money amounts, gift counts and the budget lines are in
[`clock-and-money.md`](clock-and-money.md) (R1); what the ranger class unlocks is in
[`objects.md`](objects.md) (R4); the new-mail flag and the PDA frame are in
[`interface.md`](interface.md) (R3); gazebo rentals' visitors in [`visitors.md`](visitors.md)
(R7); disasters that queue an email in [`hazards.md`](hazards.md) (R9, §7) and
[`plants.md`](plants.md) (R5, kudzu); the PDA's Email page layout and the population history in
[`pda.md`](pda.md) (R11, §7 and §9). Rizzo, who is driven by the same two-minute evaluation, is
not covered here (R10).

Terms: an **email entry** *n* is `COMPUTER.SPD` type 7, group 16000, entry *n* (resource ID
16000 + *n*), 0 ≤ *n* ≤ 102, quoted with its subject. `rand(k)` is a uniform integer
0…*k*−1 from the game's single shared random generator (R1, "Questions from implementation"
answer 4); a **coin flip** is one draw with even odds.

## Data it reads

| Data | Location | Use |
|---|---|---|
| Email texts | `COMPUTER.SPD` type 7 group 16000, entries 0–102 | sender, subject, body (format in `docs/formats/text-resources.md`). The first line (`*` or `?`) is **ignored** by the game: whether a message offers Yes/No comes from the hard-coded table below, not from the marker. |
| Test email | `COMPUTER.SPD` type 7 group 1, entry 0 ("Test Email" from Jacob Sisk) | never sent (see [Edge cases](#edge-cases-and-quirks)) |
| Boss voice clips | `RIZZO.SPD` sound group 16009, 27 entries, flat IDs 16009–16035 | the voice reading of boss emails 9–35, played when such a message is opened unread |
| Mail page art | PDA sprites 304 (list page background), 331 (message page background), 312 (needs-an-answer mark), 313 (read mark), 332 (Back/Delete button), 333 (Yes/No button) | Email page |
| Mail sounds | sounds 20042 (open a message), 20043 (Yes), 20044 (No), 20045 (Back), 20046 (Delete) | Email page |
| Gazebo rental sounds | sounds 20077–20083 and 21111 (see [Gazebo rentals](#45-gazebo-rentals)) | played at a gazebo after a rental |
| Object types | Gazebo (178), Fire Hydrant (185), Trash Can (176), Dirt Path (173); species Grouse (140), Mouse (116), Blueberry (59), Porcupine (119), Chipmunk (108), Jackrabbit (114), Beaver (105), Cougar (109), Robin (150), Loon (144), Heron (142) | census and email conditions |
| Certificate | `DATA/SIMPARK.SMK` (an 8-bit Windows BMP, 476 × 282, `docs/formats/bmp.md`), found through the INI `[smacker]` `path` key | printed by Print Certificate |
| UI strings | executable text: "From  Subject  Date  Read" header, "From: %s\|Subject: %s\|Date: %s", "Yes", "No", "Delete", "Back" | Email page |

## Behaviour

### 1. The evaluation clock

- **Where the test is made.** The game's idle loop runs continuously (many times per 125 ms
  frame, R1 "Frames"). Each pass first does the frame's own work when a frame is due (drawing,
  the batch of simulation work units, and, on the free-running 5 s cycle, the rate update and
  the random disaster roll), and **after that**, while the simulation is running (not paused),
  tests the evaluation clock. The test is against the system's millisecond counter, so game
  speed, weeks and months don't matter. For a port with a fixed 125 ms tick: test once per
  tick, after that tick's simulation work (including a week's final pass if it fell in this
  tick) and after the disaster roll if one was made; an evaluation therefore sees the park as
  that tick left it. The test runs on every screen (park view, map, PDA), since none of them
  pauses the simulation (`pda.md` §2). (confidence: high)
- **Interval.** An evaluation happens when now ≥ *E*, where *E* is set at each evaluation to
  that evaluation's own time **+ 120,000 ms** (so lateness is not made up: the next one is 2
  minutes after the actual one). While paused nothing is tested; after unpausing, the first
  running pass evaluates at once if *E* has passed, even if no simulation work has run since.
  (confidence: high)
  Exception: with Rizzo on, a pending **terrain hint** (three refused placements, `objects.md`)
  makes an evaluation at once, whatever *E* says, and sets *E* to that time + 120 s like any
  other evaluation. If Rizzo is idle then, that evaluation also runs the mail step, so the hint
  gives an extra chance of mail; if he is part-way through a try, it is repeated on every
  running pass until the try ends, without the mail step (`rizzo.md` §1). (added 2026-11-30,
  cross-check with R10)
- **First evaluation.** *E* starts at 0 when the program starts, so the first evaluation is
  made on the first running pass of the first park: in a new park that is before the first
  week's work (R1: that work starts 0–5 s after the park view opens), so it sees the park as
  generated. *E* is not reset by starting a new park or loading one, and is not saved.
  Observed: a message dated May. '00 in a fresh park (How to verify). (confidence: high)
- **Rizzo.** Rizzo's appearances play in their own loop, which only pumps window messages and
  sound: no frames, no simulation work and no evaluations happen while he is on screen. This
  fits O2's measurement in `clock-and-money.md` ("Questions from implementation" 9: months
  lengthened by the time Rizzo was shown); R10 owns the details. An evaluation that falls due
  during an appearance is made on the first pass afterwards. (confidence: high that the loop
  stops; the length of an appearance is R10's)
- At each evaluation, in this order: the census is brought up to date ([section 2](#2-the-census)),
  every event source rates itself (for Rizzo and for mail), and then the mail step runs
  ([section 3](#3-the-mail-step)). The mail step is skipped only while Rizzo is part-way through
  an appearance he started at an earlier evaluation. An appearance's try lasts at most about
  33 s (six peeks starting about 6 s apart, waiting for the player to click one), far less
  than the 120 s interval, so a regular evaluation never finds him part-way; the only skips
  come from the extra evaluations a pending terrain hint makes while a try is running
  (`rizzo.md` §1; corrected 2026-11-30, cross-check with R10). When Rizzo is switched off
  the mail step always runs. (confidence: high)

### 2. The census

The census is recomputed lazily: whenever an event source needs it and at least one **unit of
simulation work** (R1, "Frames": the batched work units, not week steps) has run since the
last computation. A new or loaded park starts with the census out of date. In practice it is
computed once at the start of each evaluation; after a long pause, the evaluation made on
unpausing (before any work unit runs) reuses the census computed before the pause, and so
does not add to *D* again. All counts are **live**: the current number of individuals of each
object type at that moment, not the weekly samples. It counts:

- **Counted species.** Every object type of a natural category (tree, shrub, grass/flower,
  mammal, bird, reptile/amphibian) that has at least one individual in the park and is either
  **available** (buyable, `objects.md` "Which objects can be bought") or of the **tree**
  category. Tree growth stages are separate object types, so one tree species can count up to
  three times (sapling, pole, mature). Water forms (197–200) are not available and are not
  trees, so they never count, and their individuals don't count toward the land species
  either: a park whose only Loons are on water has no counted Loon (144), and "count of Loon"
  below is 0. (confidence: high)
- *N* = number of counted species.
- *n*<sub>T</sub>, *n*<sub>S</sub>, *n*<sub>F</sub>, *n*<sub>M</sub>, *n*<sub>B</sub>,
  *n*<sub>R</sub> = counted species that are trees, shrubs, grasses/flowers, mammals, birds,
  reptiles/amphibians.
- *G*, *F* = counted species whose climate suitability (`objects.md`, set when the park's
  climate is chosen) is **good**, respectively **fair**.
- *Y* = counted species whose **ten most recent 50-year values** *v*₀ … *v*₉ are all ≥ 2.
  These are the values `pda.md` §9 defines for the 50-year Population Graph (*v*₀ the average
  of the last 50 weekly samples, *v*₁ … *v*₉ older averages; ten values ≈ 500 weeks ≈ 10.4
  game years), but computed from **each object type's own history**: a tree stage, or a land
  animal without its water form, is judged on its own samples, not on the stage or form sums
  that the graph plots. In a park younger than about ten game years the older values are 0, so
  *Y* = 0. (confidence: high)
- *D* = a running total that is **never reset while the program runs and not saved**: each
  time the census is computed it adds the number of counted species (again each type on its
  own history) with *v*₀ = 0 and *v*₁ > 5: a type present now whose average over the last 50
  weeks rounds down to 0 while the period before averaged more than 5. (confidence: high)
- *I* = the **identification count**, kept for the whole program run and **not saved with the
  park**: it rises by 1 at every correct identification on the Identa-Species page, and by 1
  for every already-identified species each time a saved park is loaded (only the
  per-species identified mark is saved). Neither starting a new park nor loading one resets it
  first. So after starting the program and loading a park, *I* equals the number of species
  identified in it, but a second load or a new park carries the old count on. (confidence:
  high; this corrects `pda.md` "Guessing", which said the counter is kept with the park)
- *V* = number of visitors in the park; *g* = number of Gazebos, *h* = Fire Hydrants,
  *t* = Trash Cans, *p* = Dirt Paths (Packed Earth doesn't count). (confidence: high)
- A **facility total** *X* that the trash and hydrant rules compare against. It is always
  **0**: the game sums the individuals of only those structure types that have none in the park.
  See [Edge cases](#edge-cases-and-quirks). (confidence: medium-high)

"Count of species *k*" below means the number of individuals of object type *k* in the park.

### 3. The mail step

The event sources are visited in a fixed order (until Rizzo first appears: each appearance
re-sorts the same list by Rizzo rating, stably, and the mail step then walks it in that order,
which changes which message ends up on top; `rizzo.md` §3; corrected 2026-11-30, cross-check
with R10). Only four of them can produce mail; in visiting
order they are:

1. **Promotion**,
2. **Boss reminders**,
3. **General mail**,
4. **Gazebo requests**.

(Two more sources, trash and fire-hydrant reminders, would come after the gazebo requests but
never produce mail; see [Edge cases](#edge-cases-and-quirks). The other sources only drive
Rizzo.)

For each source: if its mail rating from this evaluation is above zero, it picks an email
entry; if the pick is "none", nothing happens; otherwise a new message with that entry is added
at the **top** of the mailbox, dated with the current game date. So one evaluation can deliver
up to four messages, all with the same date, the gazebo request ending up on top. There is no
memory of earlier messages: any entry can arrive again, except as stated for promotions and
disaster notes. (confidence: high)

**Random draws.** Only the distributions below matter; a port need not reproduce the order of
draws from the shared generator (R1, "Questions from implementation" answer 4). For reference:
all eleven sources (the four above, the two dead reminder sources and five Rizzo-only ones)
rate themselves first, in one fixed order (the list order, which each Rizzo appearance
re-sorts, so rating follows the re-sorted order too; corrected 2026-11-30, cross-check with
R10), and some draw numbers for their Rizzo rating as well;
then the mail step makes the picks. Of the mail ratings: the general-mail coin is **not** drawn
while a disaster is in progress, `rand(12)` for gazebo requests is not drawn when *g* = 0, and
the dead 1-in-5 for entries 34/35 is never drawn. (confidence: high)

#### 3.1 Promotion

Rating: above zero exactly when the criteria for the next class hold. Let
*q* = *G* / *N* (the share of counted species that suit the climate well); if *N* = 0 the
rating is 0 (no promotion). The rating is set afresh at every evaluation, so a promotion due
at one evaluation is not carried to the next. (corrected 2026-11-30, cross-check with R13: this
said "nothing is rated", which read as keeping the old value)

| Current class | Promotion to | Requires (all of) |
|---|---|---|
| 0 Skink | Duck | *q* ≥ 0.5; each of *n*<sub>T</sub>, *n*<sub>S</sub>, *n*<sub>F</sub>, *n*<sub>M</sub>, *n*<sub>B</sub>, *n*<sub>R</sub> ≥ 3 |
| 1 Duck | Owl | *q* ≥ 0.75; each category ≥ 5; *I* ≥ 10 |
| 2 Owl | Wolf | *q* ≥ 0.85; each category ≥ 5; *Y* ≥ 5; *I* ≥ 20; *h* ≥ ⌊*X*/10⌋ and *t* ≥ ⌊*X*/5⌋ (always true, *X* = 0) |
| 3 Wolf | Elk | *q* ≥ 0.95; each category ≥ 8; *Y* ≥ 15; *I* ≥ 30; same hydrant and trash-can test |
| 4 Elk | none | — |

Pick, and its effect on the class:

| Current class | Entry sent | Class afterwards |
|---|---|---|
| Skink | 26 "Way to go!" or 27 "Super job!", coin flip | Duck |
| Duck | 29 "Great job!" | Owl |
| Owl | 30 "Suuuper ranger!" or 31 "Killer job!", coin flip | Wolf |
| Wolf | 32 "Your promotion" or 33 "Award winner", coin flip | Elk |
| Elk | none | Elk |

- The class rises **when the message is delivered**, not when it is read, so the Duck, Owl and
  Wolf unlocks of `objects.md` appear at once. The bonus money comes later, when the message is
  first read and closed (section 4.3 and R1).
- At most one promotion per evaluation; a park that already qualifies for the next class too is
  promoted again two minutes later.
- Entries 24 and 25 ("Good work!", "Nice job!", Chipmunk level) and 28 ("Impressive work!", an
  Owl text) are never sent.
- The criteria are checked at every evaluation, from the census only: money, visitors, time and
  the budget play no part, and nothing ever lowers the class.

(confidence: high)

#### 3.2 Boss reminders

Rating: above zero with a coin flip at each evaluation.

Pick: a coin flip chooses one of two branches.
- **Animal management:** if *D* > 3, one of entries 16 "Animal management", 17 "Animal
  management", 18 "Biodiversity", 19 "Poor animals", uniformly (`rand(4)`); otherwise none.
- **Identification:** if *N* > 10 and *I* / *N* < 0.33, then another coin flip: on success
  one of entries 20 "Species identification", 21 "Species identification", 22 "Name those
  animals", 23 "Identification check", uniformly; otherwise none.

So per evaluation: probability ½ · ½ = ¼ of an animal-management note when *D* > 3, and
½ · ½ · ½ = ⅛ of an identification note when its condition holds. (confidence: high)

#### 3.3 General mail

Rating: above zero always while a disaster is in progress (any Fire 190–192, Kudzu 194–195,
Garbage Dump 189 or Alien Tile 196 in the park); otherwise with a coin flip.

**Disaster notes.** A disaster start leaves a single pending note (a later one replaces an
earlier one): fire, kudzu, garbage dump, or alien invasion. Which starts leave a note is in
`hazards.md` §7 and the disaster sections it points to: a fire only if a tile actually caught,
a garbage dump only if it was placed, kudzu whenever a shrub or grass/flower species qualified
for the start, even when its chosen individual stood on water and nothing was converted (with
no qualifying species nothing happens: no sound, no note; corrected 2026-11-30, cross-check
with R13), an alien invasion when its picture was laid. When the general-mail source
next picks, a pending note takes precedence and is cleared:

| Pending note | Entry sent |
|---|---|
| fire | 59 "Fire help", 61 "Recent fire" or 62 "Post-fire study", `rand(3)` |
| kudzu | 65 "Kudzu gone crazy!" or 66 "Kudzu all over", coin flip |
| garbage dump | 67 "Garbage dump" or 68 "Trash heap", coin flip |
| alien invasion | none (the note is just cleared) |

Starting a disaster from the Disasters menu counts the same as a random one. The note waits
across evaluations: while the disaster lasts the source is rated every time, so the note
usually arrives at the next evaluation; if the disaster is already over (or never put anything
on the map, like a kudzu start that converted nothing), each later evaluation has a coin-flip
chance. The note is not saved. (confidence: high)

**Ordinary picks.** Without a pending note, a coin flip chooses one of two groups; within the
group an entry is drawn uniformly, and if its condition fails, **nothing** is sent this time
(there is no redraw).

Group A, `rand(23)` → entry 36 … 58:

| Entries | Condition |
|---|---|
| 36–52 | none (always sent) |
| 53 "Overcrowding" | *V* > 20 |
| 54 "Non-native plants" | *N* > 0 and (*G* + *F*) / *N* > 0.2 (sic: fires when the park is mostly *well* suited; see quirks) |
| 55 "Trampling" | *p* < 0.2 · *V* |
| 56 "Interpretation signs" | none |
| 57 "Trash complaints" | *t* < 0.2 · *V* |
| 58 "More paths" | *p* < 0.2 · *V* |

Group B, `rand(34)` → entry 69 … 102:

| Entries | Condition |
|---|---|
| 69 "Your park" (grouse) | count of Grouse > 5 |
| 70 "Eeeeek!" | count of Mouse > 30 |
| 71 "Blueberry picking" | none: it is always sent (a Blueberry test exists but its failure still sends the entry) |
| 72 "Overnight camping" | none |
| 73 "Nah nah!" | *V* > 0 |
| 74 "A surprise visit" | count of Porcupine > 5 |
| 75 "Gazebo rental, I think" | *g* > 0, **or** (count of Chipmunk + count of Jackrabbit > 20 and *V* > 10) |
| 76 "Harassment" | count of Chipmunk + count of Jackrabbit > 20 and *V* > 10 |
| 77 "Born to be wild" | *N* > 0 and *G* / *N* > 0.75 |
| 78 "Migration madness" | *n*<sub>B</sub> > 0 |
| 79 "Collection" | *n*<sub>R</sub> > 0 |
| 80 "I smell humans" | count of Beaver > 0 and *V* > 0 |
| 81 "Your visitors beware" | count of Cougar > 0 and *V* > 0 |
| 82 "Tree trimming" | *n*<sub>T</sub> > 0 and count of Robin > 0 |
| 83 "I need space!" | count of Loon (144) > 0 and *V* > 0 |
| 84 "Ranger talk" | none |
| 85 "Your park" (herons, $2,500) | count of Heron > 5 |
| 86 "Congratulations!" ($500) | *n*<sub>B</sub> > 5 |
| 87–99 | none |
| 100 "Blueberry pie" | count of Blueberry > 10 |
| 101, 102 | none |

Never sent by any source: 9–15 (see the trash and hydrant quirk), 24, 25, 28, 34, 35, 60
"Firestorm", 63 "Rebuilding marshes", 64 "Recent drought". (confidence: high)

#### 3.4 Gazebo requests

Rating: 0 without a Gazebo (the mail rating is cleared, not kept from the last evaluation;
only the source's Rizzo rating is left unchanged, `rizzo.md` §5.8; corrected 2026-11-30,
cross-check with R13). With *g* ≥ 1 gazebos, let
*k* = min(⌊*g* / 4⌋ + 1, 10); the source is rated above zero when `rand(12)` ≤ *k*, i.e. with
probability (*k* + 1) / 12: 1/6 for 1–3 gazebos, 1/4 for 4–7, up to 11/12. Past rentals don't
change the odds.

Pick: entries 0–8 "Gazebo rental", uniformly (`rand(9)`). Entries 34 "Business Cents" and 35
"We're in the money" would be sent one time in five once rentals were counted, but the count
never rises, so they never come. (confidence: high)

### 4. The mailbox

#### 4.1 What a message holds

Each message keeps: its email entry, its date (text, set on delivery: the short month name, a
dot, a space, an apostrophe and the two-digit year, e.g. `May. '00`, as in R1), and three flags,
**read**, **answered** and **deleted**. (confidence: high)

#### 4.2 The list

- Newest first. When the list is next looked at, deleted messages are removed, and then, while
  more than **19** messages remain, the **oldest** is dropped. The list is looked at by the
  new-mail check (every 5 s, **only while the park view is the active screen**), when the
  Email page or a message is built, when Rizzo picks a topic, and when saving (the save trims
  the list first and then writes it, so a saved mailbox never holds deleted messages or more
  than 19; see 4.6). So with the PDA (or map) open for a long time the mailbox can hold more
  than 19 messages for a while; they are trimmed the next time the list is looked at. A
  mailbox loaded with more than 19 messages (not produced by the game's own saves) is likewise
  trimmed at the next look. (confidence: high)
- The Email page is a snapshot (`pda.md` §2): mail arriving while it is shown does not appear
  until the page is rebuilt (switching tabs, or Back from a message). (confidence: high)
- The Email page (sprite 304 as background, header row "From / Subject / Date / Read") lists
  one row per message, 15 px apart (the list font's text height + 1; measured on screen,
  corrected 2026-11-30, cross-check with R11), in a scrolling list: sender at the row's left + 8,
  subject at + 158, date at + 318 (relative to the list's left edge). A message that **asks
  for an answer** (Yes/No type, table below) and is **unread** shows sprite 312 at + 130
  (between sender and subject); a **read** message shows sprite 313 at + 425 (the Read column).
  (confidence: high for content; medium for exact pixel offsets)
- Clicking a row plays 20042 and opens the message.

#### 4.3 Reading a message

The message view (background sprite 331) shows "From: *sender*", "Subject: *subject*",
"Date: *date*" in the upper box and the body below (`|` breaks lines). Relative to the Email
page origin (the PDA page at screen (69, 59)): header box (30, 46)–(472, 100), body box
(30, 110)–(472, 273); buttons Yes at (177, 272) and No at (274, 272) (sprite 333), Back at
(146, 316) and Delete at (299, 316) (sprite 332). (confidence: medium for coordinates)

On **opening**:
- Boss messages (entries 9–35) that are still unread play their voice clip, `RIZZO.SPD` sound
  16000 + *n*. (confidence: high)
- The Yes and No buttons are shown if the entry is of the Yes/No type and the message has not
  been **answered**. (confidence: high)

On **leaving** the message by any route (Back, Delete, Yes, No, closing the PDA or switching
to another PDA tab), first the **read-pay rule** runs: if the entry is a paying one (table
below) and the message is still unread, its money is added (into Eco Awards, R1). Then:

| Action | Sound | Effect |
|---|---|---|
| Back | 20045 | marks read; returns to the list |
| Delete | 20046 | marks deleted (gone at the next list refresh); returns to the list. An unread paying message still pays first. |
| Yes | 20043 | **accept** (section 4.4); marks answered and read; the Yes/No buttons disappear, the message stays open |
| No | 20044 | **decline** (no effect at all); marks read but **not** answered; buttons disappear |
| PDA closed or other tab | — | marks read |

Since "read" is set as soon as a message is left once, each paying message pays exactly once.
(confidence: high)

#### 4.4 Message types

Hard-coded per entry (independent of the `*`/`?` marker in the text):

| Entries | Yes/No | Pays when first read and closed | Accept (Yes) does |
|---|---|---|---|
| 0–8 Gazebo rental | yes | — | a gazebo rental (section 4.5) |
| 24, 25 | — | $1,000 (never sent) | — |
| 26, 27 | — | $2,500 | — |
| 28, 29 | — | $5,000 (28 never sent) | — |
| 30, 31 | — | $10,000 | — |
| 32, 33 | — | $25,000 | — |
| 36 Ponderosa pines | yes | — | 40 free Ponderosa Pine (48) |
| 38 Want a moose? | yes | — | 40 free Moose (115) |
| 39 Aspen bumper crop | yes | — | 40 free Quaking Aspen (6) |
| 41 Lots of maples | yes | — | 40 free Red Maple (39) |
| 42 Volunteers | yes | — | nothing |
| 44 Free shooting stars | yes | — | 40 free Shooting Star (96) |
| 63 Rebuilding marshes | yes | — | free Sedge (95) set to 0 (never sent) |
| 72 Overnight camping | yes | — | **$80**, booked as Park Revenue |
| 85 Your park (herons) | — | **$2,500** | — |
| 86 Congratulations! | — | **$500** | — |
| 87 Inheritance | — | **$1,000** | — |
| all others | — | — | — |

- Free units **set** the type's count (R1, "Gifts").
- Entries whose text is marked `?` but get no Yes/No: 43 "The slave driver", 59 "Fire help",
  60 "Firestorm", 65 "Kudzu gone crazy!", 67 "Garbage dump". The offers of help in 59, 65 and
  67 are text only. Entry 72 is marked `*` in the text but gets Yes/No.
- Entry 40 "Bighorn sheep" carries a hidden gift (40 Bighorn Sheep) that nothing can apply:
  it has no Yes/No.
- **No leaves the question open.** After No the message is read but not answered, so opening it
  again shows Yes and No again, and the player can still accept later.

(confidence: high)

#### 4.5 Gazebo rentals

Accepting entry *n* (0–8) uses the visitor count and fee of R1's Email money table:
visitors (or, for entry 4, 40 Deer) are placed around a random Gazebo as R7 describes, then the
fee is paid into Eco Awards. If the park has no Gazebo any more when Yes is pressed, nothing
happens (no visitors, no money), but the message still counts as answered, and the rental
sound below is still queued: it waits until a Gazebo is next drawn in use.

If placing an individual fails (its first tile and 500 redraws all refused, R7), the rental
**stops placing** at that point: that individual and the rest are not placed, those already
placed stay. It then finishes as usual: the fee is paid, the gazebo goes to its arriving
state, and the Yes action completes (answered and read). The error is caught inside the
rental, so nothing is shown and the EMAIL cheat carries on with the next message. The sound
below has already been queued. (corrected 2026-11-30, cross-check with R13: this said the
rental aborted without paying and left the message unanswered; confidence: high)

Pressing Yes on a rental, before the individuals are placed, queues a sound that plays the
next time **any** Gazebo (not necessarily the rented one) is drawn in its in-use state. There
is a single pending-sound slot for the whole game, holding a sound and the facility type it
waits for: a later rental replaces an earlier pending one, and so does a visitor entering a
Merry-Go-Round (its sound 20085 then waits for a Merry-Go-Round instead; `visitors.md`).

| Entry | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|
| Sound | 20081 | 20079 | 20082 | 20078 | 21111 (the Deer call) | 20077 | 20080 | 20080 | 20083 |

(confidence: high for the sound IDs and the no-gazebo case; medium for when the sound plays)

#### 4.6 Saving and loading

A saved park keeps, per message in arrival order (oldest first): the email entry, the read,
deleted and answered flags, and the date text (up to 31 characters). The list is trimmed just
before it is written (4.2), so the deleted flag is always clear in the game's own saves; a
loaded message marked deleted, or a loaded mailbox over 19, is dropped at the next look at
the list. Specifically, the third 32-bit word of each saved `EML ` record stores this **deleted
flag** (0 or 1, never a declined flag): game-written saves always write 0 because saving trims
deleted messages beforehand, and a nonzero value on load marks the message deleted so the next
mailbox refresh drops it (added 2026-11-30, R15; confidence: high). Loading restores the same order (newest first)
and replaces the current mailbox. The ranger class is saved with the park and its unlocks are
re-applied on load. Not saved: the evaluation clock, a pending disaster note, *D* and *I*
(*I* is rebuilt by the load rule in section 2). (confidence: high; the byte layout belongs to
the `.PRK` format work)

### 5. The new-mail flag

As in `interface.md` (New-mail flag), checked here against the mailbox rules:

- Every 5 s of real time, once the flag is not flashing, the game takes the mailbox size (after
  the refresh of section 4.2) and compares it with the size it saw at the previous check. If
  it grew, the flag at (10, 450) (sprite 312) plays 20084 and flashes: 16 changes of
  visibility, 500 ms apart, then it is hidden. The new size is remembered at every check.
  (confidence: high)
- So the flag reacts to arrivals within 5 s (or right after a flash ends). It **doesn't flash**
  when the mailbox is already full (19 messages: the arrival pushes out the oldest and the size
  stays 19), nor when a deletion and an arrival cancel out between two checks. Reading mail
  does not stop it; it always ends by itself after 8 s. (confidence: high)
- The remembered size is not reset between parks: loading a park with more messages than the
  previous mailbox flashes the flag about 5 s later. (confidence: medium)
- The check runs only while the park view is the active screen. Mail that arrives while the PDA
  or the map is open is noticed at the first check after returning to the park view: the flag
  flashes then if the trimmed size is larger than at the last check, even if the player has
  already read the new mail in the PDA. (confidence: high)

### 6. Ranger certificate

- **When.** The Park menu lists **Print Certificate** while the ranger class is Elk (the menu is
  rebuilt every time it appears). The promotion to Elk (entries 32 and 33) tells the player so.
  (confidence: high)
- **What it does.** It prints at once to the printer and resolution chosen in Page Setup (no
  print dialog), as a document named "SimPark", one page. Nothing is shown on screen. If the
  bitmap can't be opened, or it is not a BMP, nothing is printed and no message appears.
  (confidence: high)
- **Picture.** `SIMPARK.SMK` at a scale of one bitmap pixel per 1/72 inch (6.61 × 3.92 in),
  centred horizontally in an 8-inch-wide area and vertically in a 10-inch-tall area measured
  from the printable area's top-left corner (offsets clamped at 0). (confidence: high)
- **Text.** One line in Arial, black on white, about 8 points tall, whose top-left corner is at
  bitmap pixel (45, *H* − 25), *H* = 282 the bitmap height, which places it just right of the
  printed "Code:" label at the bottom left. The line is

  *name*, one space, *date*, four spaces, *code*

  - *name*: the player's name exactly as typed on the name screen (default "Ranger ", whose
    own trailing space then gives two spaces before the date).
  - *date*: today's system date, `MM/DD/YY`.
  - *code*: ten characters. Each is made by drawing `rand(127)` from the game's shared
    generator, keeping the result only if it is the code of a letter or a digit (otherwise
    drawing again), and upper-casing it; so the 62 letters and digits are equally likely before
    upper-casing, and each upper-case letter comes out twice as often as each digit. Then,
    counting from 1, the **6th** character is replaced by the last character of the name,
    upper-cased, and the **7th** by the second character of the date (the second digit of the
    month). With an empty name there is no last character and the 6th character is
    unpredictable; a port can use a space. The certificate's Arbor Day form presumably used the
    code as a check.

  (confidence: high for content and rule; medium for the exact point size and placement on
  real printers)
- The ranger's class, park name and score are not printed; the bitmap itself says "Elk Level
  Ranger". (confidence: high)

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Evaluation interval | 120,000 ms of real time | hard-coded | high |
| Mail step frequency | every evaluation | hard-coded | high |
| Mailbox limit | 19 messages, oldest dropped | hard-coded | high |
| New-mail check | every 5,000 ms; 16 flashes × 500 ms; sound 20084 | hard-coded (also R3) | high |
| Promotion: good-climate share | 0.5, 0.75, 0.85, 0.95 | hard-coded | high |
| Promotion: species per category | ≥ 3, ≥ 5, ≥ 5, ≥ 8 | hard-coded | high |
| Promotion: identifications | –, ≥ 10, ≥ 20, ≥ 30 | hard-coded | high |
| Promotion: stable species *Y* | –, –, ≥ 5, ≥ 15 (stable = the ten newest 50-year values *v*₀ … *v*₉ of the type's own history all ≥ 2) | hard-coded | high |
| Animal-management trigger | *D* > 3; collapse = 50-year values of the type's own history with *v*₀ = 0 and *v*₁ > 5 | hard-coded | high |
| Identification-nag trigger | *N* > 10 and *I*/*N* < 0.33 | hard-coded | high |
| Group A thresholds | *V* > 20; (*G*+*F*)/*N* > 0.2; *p*, *t* < 0.2 *V* | hard-coded | high |
| Group B thresholds | Grouse > 5, Mouse > 30, Porcupine > 5, Chipmunk + Jackrabbit > 20 with *V* > 10, *G*/*N* > 0.75, Heron > 5, bird species > 5, Blueberry > 10 | hard-coded | high |
| Gazebo request odds | (min(⌊*g*/4⌋ + 1, 10) + 1) / 12 per evaluation | hard-coded | high |
| Paying entries | table in section 4.4 (every amount is a whole multiple of $10) | hard-coded | high |
| Gift counts and types | 40 (Sedge 0) | hard-coded (R1) | high |
| Certificate scale | 72 bitmap pixels per inch, area 8 × 10 in, text at (45, *H* − 25), Arial ≈ 8 pt | hard-coded | medium |
| Certificate code | 10 alphanumerics, positions 6 and 7 from the name and the month | hard-coded | high |

## Edge cases and quirks

- **Trash and hydrant reminders never come.** The trash-can and fire-hydrant sources compare
  the counts of Trash Cans and Fire Hydrants with a facility total that is always 0, so their
  mail rating is always 0 and entries 9–15 ("Trash problem" … "Fire Hydrants") are never
  sent. The same total makes the Owl→Wolf and Wolf→Elk hydrant and trash-can conditions always
  true. Reproduce: never send 9–15. (confidence: medium-high; an observation with many visitors,
  no trash cans and no hydrants over a long session would confirm)
- **"Blueberry picking" (71) ignores its blueberry test**, and **"Gazebo rental, I think" (75)**
  can arrive with no gazebo when chipmunks plus jackrabbits exceed 20 and there are more than
  10 visitors. (confidence: high)
- **Session counters.** *I* and *D* belong to the program run, not to the park. A new park
  inherits the previous park's identifications for the promotion and nag rules; loading the
  same park twice counts its identified species twice; restarting the program clears both.
  (confidence: high)
- **Tree stages count as species.** A tree species present as saplings, poles and mature trees
  adds up to three counted species, which helps the tree-category criteria and changes *N*.
  (confidence: high)
- **Late Yes.** Answering No doesn't close the question; the gift, rental or camping fee can
  still be taken later by reopening the message and pressing Yes. (confidence: high)
- **The EMAIL cheat** (typing E-M-A-I-L in the park view) accepts **every** Yes/No message in
  the mailbox at once, answered or not, read or not, and without marking them: rentals run
  again (visitors and fee), gifts are re-set to 40, entry 72 pays $80 again. It can be repeated.
  (confidence: high)
- **The test email** (group 1) is never sent: no source picks it and the cheats don't create
  messages. A saved park naming it would show it, but the game has no message type defined
  for it, so what its buttons and payments would do is undefined; don't support it.
  (confidence: high)
- **A missing entry** (text resource absent) is shown as sender "SimPark", subject "\*ERROR\*",
  body "Missing email:*n*" and date "Feb. 31, 1902". Not reachable with the shipped data.
  (confidence: high)
- **Disaster notes are single and session-only**: two disasters before the next general-mail
  pick produce one note (the later one); a note doesn't survive restarting the program, but it
  does survive loading another park in the same run. (confidence: high)
- **Mail while full.** At 19 messages each arrival silently drops the oldest, unread or not, and
  the flag stays still (section 5). (confidence: high)
- **"Non-native plants" (54) is backwards.** Its condition counts the species rated good or
  fair for the climate, so it arrives when more than 20 % of the park's species *suit* the
  climate (nearly always in a normal park), and never in a park full of poorly suited species,
  the opposite of what the text complains about. Reproduce as stated. (confidence: high)
- **Permanent disasters double the general mail.** The general-mail source is rated at every
  evaluation while any Fire, Kudzu, Garbage Dump or Alien Tile is in the park, instead of half
  the time. A Garbage Dump can't be bulldozed and Alien Tiles stay until removed (`hazards.md`),
  so a park that has had a dump or an alien invasion gets general mail at twice the normal
  rate for good (the disaster note itself is sent only once). (confidence: high)

## How to verify

1. Start a new park, leave it running unpaused and watch the new-mail flag: a first message may
   arrive within seconds, later ones only at two-minute marks of real time (independent of
   the game date). Pausing for several minutes and unpausing gives an immediate chance.
2. In a fresh park with no gazebo, no messages "Gazebo rental" (0–8) ever arrive; build one
   Gazebo and expect a rental request roughly every 12 minutes on average (1/6 per
   evaluation).
3. Open an unread promotion or entry 85/86/87, check the money hasn't changed, press Back: the
   money rises by the table amount once; reopen and Back again: no change.
4. Open entry 72 "Overnight camping": Yes/No appear; Yes adds $80 to Park Revenue on the budget
   page.
5. Press No on a gift; reopen it: Yes/No are shown again; Yes now gives the gift.
6. Fill the mailbox to 19 messages and wait for more: the flag no longer flashes, and the
   oldest messages disappear from the bottom of the list.
7. Start a kudzu disaster from the menu next to some shrubs or flowers (so that kudzu is
   actually placed): within one evaluation (≤ 2 min) "Kudzu gone crazy!" or "Kudzu all over"
   arrives, without Yes/No. If the start converted nothing, the note only comes with the
   general-mail coin flip at a later evaluation.
8. Over a long session with many visitors, no trash cans and no fire hydrants, no "Trash …" or
   "Fire Hydrant" message ever arrives.
9. Reach Elk Class (or test the menu with a saved Elk park): Print Certificate appears under
   Park and prints the bitmap with "*name* *MM/DD/YY*    *CODE*" after "Code:".

Observation (R8, 2026-11-30, reference install, Medium, Continental Warm, empty park, unpaused,
PDA closed for 610 s of real time, May '00 to Oct '02): exactly one message, entry 46 "Ranger
interlude", dated **May. '00**, i.e. delivered by the evaluation at the very start (item 1).
Opening it showed the header and body with Back and Delete only; Back put the red check
(sprite 313) in the Read column. No further message in the next four or five evaluations,
which this spec puts at roughly (2/3)<sup>5</sup> ≈ 13 % in an empty park: plausible, but a
longer run would firm up the rates.

`observations/screen-tour.md` reports **no email at all in about four game years** of an
almost empty park. The PDA is not an explanation: it pauses nothing (`pda.md` §2; O2 saw the
clock run with it open), and the evaluation runs on every screen. By this spec the general-mail
source alone delivers a message at about one evaluation in three in an empty park (rated half
the time; 18 of the 23 group A entries and 18 of the 34 group B entries have no condition or
one an empty park meets): *p* ≈ ½ · (½ · 18/23 + ½ · 18/34) ≈ 0.33. The tour's months took
15–40 s, so its four years were roughly 12–30 minutes, 6–15 evaluations, and the chance of no
message at all is (1 − *p*)<sup>*n*</sup>: about 9 % for 6 evaluations, 2 % for 10, under 1 %
for 13. The tour's paused time was not logged, and pausing stops evaluations, so the
unpaused time may have been shorter still. The R8 run (1 message in 6 evaluations, about a
36 % chance of one or none) fits the spec. Together the two runs are on the low side but not
decisive; a run of an hour or more counting arrivals (open question 2) would settle the rate.

## Confidence and open questions

Per claim: **high** for the evaluation interval, the mail sources, their order and odds, every
entry's condition, the message types and payments, the mailbox rules and the certificate
text; **medium-high** for the "facility total is always 0" reading (and so for trash and hydrant
mail never arriving); **medium** for screen coordinates, the certificate's physical size and
when the gazebo sound plays.

Open questions:
1. **Population-graph points.** (answered 2026-11-30, R8, from `pda.md` §9:) *v*₀ averages the
   last 50 weekly samples and each of *v*₁ … *v*₉ about 50 more, so the ten values cover about
   500 weeks ≈ 10.4 game years (48 weeks to the year). Settled.
2. **The tour saw no mail** (see How to verify). The R8 observation got one message at the
   start and none in the following ~8 minutes; a run of an hour or more, counting arrivals,
   would confirm the per-evaluation odds.
3. (Settled: the PDA pauses nothing, `pda.md` §2.)
4. Rizzo's part-way state, which can skip a mail step, and the length of the stall while he is
   on screen, belong to R10.
   *Answered (2026-11-30, R10):* `rizzo.md` §1 (try states, skips), §2 (each peek stalls the
   game about 2.2–2.75 s) and §6 (an appearance stalls it for its whole length).
5. Where exactly the gazebo rental sound fires (first frame of the in-use animation on screen,
   or on the next simulation step) was not traced.

## Questions from implementation

1. **(3D) A stale mail rating when a source "rates nothing".** §3.1 says nothing is rated when
   *N* = 0, and §3.4 rates the gazebo requests "none" without a Gazebo, while `rizzo.md` says
   ratings a source doesn't set keep their old value. Read literally, a promotion rated due at
   one evaluation and a park whose last species vanished before the next would be promoted
   again at the next mail step (the pick only looks at the class), and a gazebo bulldozed
   between two evaluations would still get a rental request. Does the mail rating keep its
   old value in those cases, or is it cleared (by the rating, or by the mail step after the
   pick)? The port sets it to 0 in both cases (no promotion without the criteria, no request
   without a Gazebo); the Rizzo ratings are 3G's.

   **Answer (R13, 2026-11-30):** The rating clears it in both cases. At *N* = 0 the promotion
   source sets both its ratings (mail and Rizzo) to 0. Otherwise it sets both to the same value
   at every evaluation: above zero when the next class's criteria hold, else 0. With no Gazebo
   the gazebo source sets its **mail** rating to 0 (its pick would also give "none"). Only its
   Rizzo rating is left as it was, as `rizzo.md` §5.8 already says. A rating is never carried
   from one evaluation to the next for these two sources' mail side, so there is no stale
   promotion and no request for a bulldozed gazebo. The mail step doesn't clear ratings after
   the pick; it doesn't need to. §3.1 and §3.4 are corrected. Confidence: high. Port: matches,
   no change.
2. **(3D) EMAIL with a rental that fails.** §4.5 says a rental whose individual finds no tile
   in 500 draws aborts the rest of the Yes action. When the EMAIL cheat accepts every Yes/No
   message, does such an abort stop the cheat (the remaining messages are not accepted) or
   only that rental? The port goes on with the other messages.

   **Answer (R13, 2026-11-30):** Neither: §4.5 was wrong, and nothing is aborted. The rental
   catches its own error. When one individual finds no tile, the rental stops placing (that
   individual and the rest of the count are not placed; those already placed stay) and carries
   on as if it had finished: the fee is paid and the gazebo goes to its arriving state. The
   Yes action then completes normally (marked answered and read, buttons gone), and the EMAIL
   cheat goes on to the next message. Nothing is shown and no sound plays for the error.
   §4.5 and `visitors.md` §1b are corrected. Confidence: high. Port: EMAIL already goes on.
   The rental itself must change: on a failed draw, still pay the fee, set the gazebo
   arriving and count the message as answered and read (sim.md "Rentals" says the
   opposite).

# PDA screens: behaviour spec

> Provenance: research task R11; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); 2026-11-30.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: pending.

## Summary

The PDA ("Computer" button) is a full-screen panel over the park view with seven tabs: a
species identifier (Identa-Species), a checklist of identified species, a field guide built from
the encyclopedia text, the email reader, the budget, park information with three sub-pages
(change location, census, population graphs) and a bird-call quiz (Name That Song). Each page is
rebuilt from the current game state whenever it is shown; only the population graphs follow the
simulation live. The simulation keeps running while the PDA is open. This spec gives each page's
layout, controls, behaviour and data sources, the population history the graphs plot, and the
credits ("About SimPark") screen. The PDA frame, the tab bar and the page backgrounds are in
`interface.md` (R3) and are only summarised here.

## Data it reads

### Coordinates

All positions are screen pixels on the 640 × 480 panel, rectangles (left, top)–(right, bottom),
right and bottom exclusive, as in `interface.md`. The PDA body is at (32,2)–(608,477); every page
occupies (69,59)–(571,458) (the **page rectangle**; its top-left (69,59) is the **page origin**).
Positions below are absolute; where a layout is built from the page edges this is said.

### Sprites

Sprite numbers as in `interface.md` (number = group ID + entry). "COMPUTER *g*, *e*" is
`COMPUTER.SPD` group *g*, entry *e*. A sprite is drawn with its top-left at the control's
position plus the sprite's hotspot (`interface.md`); all sprites below have hotspot (0,0) unless
stated, so they are drawn at the control's top-left.

| Sprite | Archive, group, entry | Size | Use |
|---|---|---|---|
| 302 | COMPUTER 300, 2 | 502×352 | Identa-Species background |
| 303 | COMPUTER 300, 3 | 504×351 | Species Checklist background (with the printer icon art) |
| 304 | COMPUTER 300, 4 | 504×351 | Email list background |
| 305 | COMPUTER 300, 5 | 503×352 | Budget background |
| 306 | COMPUTER 300, 6 | 502×351 | Park Information background (with the three button pictures) |
| 308 | COMPUTER 300, 8 | 502×351 | Change Park Location background (climate map) |
| 309 | COMPUTER 300, 9 | 502×351 | Park Census and (art for) Back / Print |
| 310, 311 | COMPUTER 300, 10–11 | 18×18 | list scroll arrows up, down (all PDA lists except the email list) |
| 312 | COMPUTER 300, 12 | 25×17 | envelope: email row of an unread message of a Yes/No entry (which entries ask Yes/No is fixed per entry, not by the `*`/`?` marker; §7, `events.md`) (also the park view's new-mail flag) |
| 313 | COMPUTER 300, 13 | 28×18 | tick: "Read" column of the email list, identified species in the checklist |
| 314 | COMPUTER 300, 14 | 502×351 | welcome page |
| 315 | COMPUTER 300, 15 | 502×351 | Population Graphs background |
| 316, 317 | COMPUTER 300, 16–17 | 400×258 | Identa result: "Correct!" (thumbs up, book icon at bottom right), "Sorry!" (thumbs down) |
| 318 | COMPUTER 300, 18 | 18×18 | list scroll thumb (all PDA lists except the email list) |
| 319, 320 | COMPUTER 300, 19–20 | 160×75, 162×75 | Identa answer button, normal and pressed |
| 321 | COMPUTER 300, 21 | 500×350 | Name That Song set-up background |
| 322, 323 | COMPUTER 300, 22–23 | 500×350 | Name That Song overlay with 3 or 5 card slots |
| 324 | COMPUTER 300, 24 | 499×56 | Name That Song bottom strip |
| 325 | COMPUTER 300, 25 | 39×20 | Name That Song: marker over the hint button last used |
| 326 | COMPUTER 300, 26 | 21×11 | Name That Song: arrow pointing at the Play Song button |
| 327 | COMPUTER 300, 27 | 21×13 | Name That Song: arrow over each card once the song has played |
| 328 | COMPUTER 300, 28 | 500×350 | Name That Song game-over background |
| 329 | COMPUTER 300, 29 | 32×16 | Population Graphs: frame around the chosen number of years |
| 330 | COMPUTER 300, 30 | 500×350 | Name That Song round background |
| 331 | COMPUTER 300, 31 | 504×351 | Email message background (envelope) |
| 332 | COMPUTER 300, 32 | 55×23 | Email "Back" and "Delete" button |
| 333 | COMPUTER 300, 33 | 46×24 | Email "Yes" and "No" button |
| 334 | COMPUTER 300, 34 | 18×18 | email list scroll thumb (lighter) |
| 335, 336 | COMPUTER 300, 35–36 | 18×18 | email list scroll arrows up, down |
| 344 | COMPUTER 300, 44 | 502×351 | climate-region mask (hit testing, as on the location screen) |
| 345 | COMPUTER 300, 45 | 22×13 | census "I'm being overeaten" (red mouth) |
| 346 | COMPUTER 300, 46 | 22×13 | census "I'm starving" (skull) |
| 347 | COMPUTER 300, 47 | 300×200 | "Are You Sure?" box (Change Park Location) |
| 348 | COMPUTER 300, 48 | 480×366 | About box |
| 350–353 | COMPUTER 300, 50–53 | 103×47 | Name That Song buttons when selected: one bird, two birds, two notes (Easy), four notes (Hard) |
| 355 | COMPUTER 300, 55 | 55×68 | Name That Song: cover over the card last clicked |
| 356 | COMPUTER 300, 56 | 127×70 | Name That Song: Play Song button once the song has played |
| 357, 358 | COMPUTER 300, 57–58 | 49×40, 42×32 | print buttons (census and graphs; checklist). Not drawn: the art is in the backgrounds |
| 400–408 | COMPUTER 400, 0–8 | various | selected-region highlight (Change Park Location, as on the location screen) |
| 10000 + *N* | COMPUTER 10003 | 310×200 | Identa picture of species *N* |
| 11000–11298 | COMPUTER 11000, 11084 | 80×48 (a few 79–90 wide) | Identa answer pictures (named by the identifier trees) |
| 12000 + *N* | COMPUTER 12003 | 502×351 | Field Guide page background of species *N* (pictures included) |
| 12500–12505 | COMPUTER 12500, 0–5 | 502×351 | Field Guide index background: trees, shrubs, grasses and flowers, mammals, birds, reptiles and amphibians |
| 70–75 | SIMPARK 70, 0–5 | 47×48 | PDA category buttons (trees … reptiles and amphibians) |
| 77 | SIMPARK 70, 7 | 47×48 | red ring drawn over the selected PDA category button |
| 100–105 | SIMPARK 100, 0–5 | 47×48 | PDA category buttons, dark: nothing left to identify in that category (Identa only) |
| 8000 + *N* | SIMPARK 8003 / 8201 | 54×68 | card picture (Name That Song cards) |

Frames 1, 7, 49 and 54 of group 300 are empty or unused by the PDA. Confidence:
high for every role listed (each was traced to its use); sizes are read from the data.

### Text resources (`docs/formats/text-resources.md`)

| Resource | Used by |
|---|---|
| `COMPUTER.SPD` type 2, group 14000, slots 0–5 (identifier trees) | Identa-Species, one tree per category in bar order |
| `COMPUTER.SPD` type 6, 13000 + *N* (encyclopedia) | Field Guide page of species *N* |
| `COMPUTER.SPD` type 7, 16000 + slot (email) | Email list and message |
| `COMPUTER.SPD` type 2, 15000 + *N* (call text, group 15130) | Name That Song hints |
| `COMPUTER.SPD` type 2, ID 0 (credits) | About box |

All other text is the game's visible text (quoted below). Confidence: high.

### Fonts

Text is drawn with Windows fonts selected by number. Heights are em heights in pixels (see
`interface.md` Fonts); "black" is weight 900, "bold" 700, "semibold" 600.

| Font | Face, weight, height | | Font | Face, weight, height |
|---|---|---|---|---|
| 0 | Arial semibold 12 (same as 3) | | 9 | Times New Roman semibold 12 |
| 2 | Arial regular 12 | | 10 | Times New Roman regular 16 |
| 3 | Arial semibold 12 | | 11 | Times New Roman black 16 |
| 4 | Arial regular 16 | | 12 | Times New Roman regular 24 |
| 5 | Arial black 16 | | 13 | Times New Roman black 24 |
| 6 | Arial regular 24 | | 14 | Arial bold 16 |
| 7 | Arial black 24 | | 15 | Arial bold 24 |
| 8 | Times New Roman regular 12 | | 16 | Arial bold 14 |
| | | | 17 | Arial bold 22 |

(Font 1 is never created.) `interface.md`'s fonts A–F are numbers 3, 4, 6, 7, 14 and 15.
Confidence: high.

### Colours

Palette indices; RGB from the master palette, or the Windows system colours for 0–9 and
246–255 (`park-rendering.md` §1). The ones used here: 0 black, 21 black (#000000 in the file),
30 dark brown #3B331B, 43 green #5BA707, 46 orange #FFA72B, 50 orange-red #AB3707, 51 brown
#932B00, 53 dark red #470000, 55 dark red #670700, 57 brown #7F1700, 93 beige #E7E3C3, 103 brown
#533700, 111 cream #FFFFDB, 112 tan #D7C79B, 136 brown #7B3B13, 137 brown #672B07, 138 brown
#5B1F00, 141 red #8F0000, 143 red #D70000, 144 red-orange #FF3300, 146 orange #FF8700, 147
amber #FFAB00, 148 yellow #FFCF00, 150 yellow #FFFF63, 151 light yellow #FFFF8F, 153 yellow
#FFDB6F, 177/179/181 greens #4F7707/#77A32B/#A3C347, 184 yellow-green #C3CF63, 192/193 dark greens
#1B2B2F/#2B4743, 197/198/199 sage greens #7BB79B/#93D3AF/#A7E7C7, 205/207 #3B4700/#0B1307, 212
light blue #6BB7DB, 214 pale blue #AFE7FF, 222 dark green #004B13, 223 dark green #00330F, 241
navy #00134B, 242 navy #07235B, 243 blue #0F376F, 249 red (system), 252 blue (system), 255 white
(system).

### Game state read

- **Species flags** (per object type, set at load, `objects.md`): *available* (card picture
  8000 + *N* exists, or made available by the ranger class); *has a call* (sound 21000 + *N*
  exists in type 5); *identified* (set by Identa-Species, kept in the saved park).
- **Population** of a type: the most recent weekly sample of its population history (§9), i.e.
  `animals.md`'s **graph population**, not a live count and not its "census population". Each
  type's history holds only that type's own count; the sums are taken when the PDA reads them:
  - a tree is read on its mature stage (the only available one): the PDA starts from the tree's
    first stage and follows the object table's next-stage links (tree extension), adding each
    stage's sample (e.g. Sycamore 133 → 138 → 170); the sapling and pole types themselves read
    as 0;
  - an animal with a water form (special kind 6) is read on its land form, adding the water
    form's sample (Mallard Duck 134 + 197, Loon 144 + 198, Swan 153 + 199, Snapping Turtle
    172 + 200).
- **Cause tallies** of a natural type (`animals.md` §13, `plants.md` §11): the decayed weekly
  running values of health lost per cause; the PDA uses **predation** (being eaten),
  **starvation** (the feeding formula's losses and fight damage, animals only) and the running
  total *U*. They exist only for available types: losses of a tree's stages are recorded on its
  mature type, of a water form on its land form.
- Budget lines (`clock-and-money.md`), player name, ranger class, climate region, the
  region's minimum temperature and rainfall (climate table, `objects.md`), the email list.

## Behaviour

### 1. Common controls

**Text labels.** A label has a rectangle, a text, a font, a colour and an alignment. Horizontal:
left (text starts 2 px right of the left edge), centred, or right (text ends 2 px left of the
right edge). Vertical: top (2 px below the top), centred, or bottom (2 px above the bottom). PDA
labels have no shadow and a transparent background. A **multi-line** label word-wraps its text to
the rectangle width − 4; "|" forces a line break and an empty segment ("| |") leaves a blank line;
a trailing space at a line end is dropped. Lines are stacked at the font height plus an extra
spacing (0 unless stated; −1 or −3 on some labels), the block is aligned vertically as a whole,
and each line horizontally on its own. Text that doesn't fit is not clipped. Confidence: high.

**Buttons.** Unless stated, a control reacts when the mouse button goes down on it (as in
`interface.md`); many PDA buttons are invisible hot areas over art in the page background. A
button with a caption shows it as a tooltip (`interface.md` Tooltips). Confidence: high.

**PDA lists** (Identa species, checklist, email, census, graph picker). A list is a rectangle
with an 18 px scroll bar on its right edge: up arrow in the top 18×18 square, down arrow in the
bottom one, a thumb in the track between them (sprites 310, 311, 318; the email list uses 335,
336, 334); the arrows repeat while held. The rows (left edge to right edge − 19) are one font
height + 1 px tall (15 px with font 0, measured on the email and checklist lists) and their
backgrounds alternate between the list's two colours *A* and *B*, *A* on the first item. Each
item's text starts 8 px from the left edge (lists with icons say otherwise), in the list's text
colour, font 0 unless stated. Lists with hover highlighting draw the row under the pointer filled
in the text colour with its text in colour *A*; clicking that row activates its item. Only
complete rows are drawn. Confidence: high for the behaviour, medium for exact thumb drawing.

Precisions (corrected 2026-11-30, cross-check with R13; questions 1–3 and 9 below):
- **Drawing.** The list first stripes every complete row of its viewport, *A*, *B*, *A*, …
  from the top, whether or not an item is there. Then it paints each visible item's row:
  item *k* (the first item is 1) in *A* when *k* is odd, *B* when even (the Species Checklist
  uses its own rule, §5). The strip below the last complete row is never painted, so the page
  shows through.
- **Scroll bar.** The track between the arrows is filled in *A*. The 18-px thumb is drawn only
  when there are more items than complete rows. With *m* = items − complete rows and *p* the
  rows scrolled, its top is at the track top for *p* = 0, at track bottom − 18 for *p* = *m*,
  else at track top + trunc(*p* · (track height − 18) / *m*). The thumb can be dragged. A
  click on the track above or below it scrolls one row.
- **Arrow repeat.** Pressing an arrow scrolls one row at once. While it is held the arrow gets
  one tick per 125 ms frame (at least 30 ms apart): ticks 1–5 do nothing, tick 6 and every
  later one scroll one row. That is a first repeat about 0.65–0.78 s after the press, then 8
  rows a second, until release.

**Category bar** (Identa-Species and Field Guide). Six buttons, 47×48, at y 414–462 and
x = 164 + 53*i* (*i* = 0 trees, 1 shrubs, 2 grasses and flowers, 3 mammals, 4 birds, 5
reptiles and amphibians), sprites 70 + *i*; tooltips "Trees", "Shrubs", "Grasses and Flowers",
"Mammals", "Birds", "Reptiles and Amphibians". The selected category's button has the red ring
(sprite 77) drawn over it. In Identa-Species a category with nothing left to identify shows the
dark icon 100 + *i* instead. The bar is centred under the page: its width is 2 × (3·47 + 15) =
312, so it spans x 164–476. The bar's own bottom is 2 px below the page bottom (460); the
buttons hang 2 px further, so they cover y 414–462 (observed centre y 438). Confidence: high.

### 2. Frame, navigation and timing

- **Opening** (Computer button, sound 20022) shows the page that was shown last, including the
  three Park Information sub-pages (then with the Park Information tab highlighted). Until any
  page has been shown in this session it is the welcome page. The remembered page lasts for the
  whole session (it isn't reset by a new game or a load). Confidence: high.
- **Tabs** (`interface.md`): clicking a tab other than the current page's (sound 20029) closes
  any tooltip, discards the current page and builds the new one from scratch. Clicking the tab of
  the page already shown does nothing; on a Park Information sub-page, its tab rebuilds Park
  Information. Confidence: high.
- **Pages are snapshots.** Every page reads the game state when it is built. Only the
  Population Graphs page is updated afterwards: each frame the PDA compares the week of the year
  (step mod 48) with the last one seen and, when it changed, tells the current page; Population
  Graphs then recomputes its axis labels and redraws the plot (unless its species picker is
  open). All other pages keep their contents until rebuilt. Confidence: high.
- **What keeps running.** Opening the PDA does not pause anything: the simulation clock is driven
  by the program's timer whatever screen is up, so weeks, money, emails and disasters advance
  while the PDA is open (O1 saw the date move with the PDA open; O2 measured it,
  `observations/verify-wave1.md` item 13: 45 s with the PDA open). The same holds for the About
  box (§11). Pause from the menu bar works
  as everywhere. The park-view-only features (new-mail flag, ambient calls, compass) are not on
  screen. Confidence: high (simulation), medium (park-view features stop because their screen is
  not active).
- **Closing**: a click outside the PDA body (sound 20022); `interface.md`.
- **Modal pop-ups** (Identa result, "Are You Sure?") swallow clicks that land inside their
  modal area but outside their box, with a sound (Identa: 20067, an empty slot, so silent; change
  location: 20065). The modal area is (69,59)–(571,412) for the Identa result and the page
  rectangle for "Are You Sure?". Clicks outside the modal area are handled as usual: the tabs
  (above it) still switch pages and a click outside the PDA body still closes the PDA, discarding
  the pop-up; for the Identa result the category bar (below its area) also still reacts.
  Confidence: high for the areas, medium for the category-bar case (not observed).

### 3. Welcome page

Background 314. One multi-line label covering the whole page rectangle, font 7, colour 255
(white), centred both ways: " Welcome, *name*.| | Select a menu function." where *name* is the
player name as typed on the name screen (it starts with "Ranger "). No controls. Confidence: high.

### 4. Identa-Species

Purpose: pick an unidentified species living in the park, show its picture and let the player
narrow it down with the category's decision tree, then name it.

**Layout** (background 302):

| Element | Rectangle | Details |
|---|---|---|
| Title | (74,59)–(389,79) | font 0, colour 197, centred, top: "What is it?" for trees, shrubs, grasses and flowers; "Who is it?" for the animal categories |
| "Possible Species" | (401,59)–(571,79) | font 0, colour 197, left, top |
| Picture | (77,78)–(387,278) | sprite 10000 + *N* of the species to identify (310×200) |
| Message | (77,78)–(387,278) | multi-line, font 7, colour 255, centred both ways; empty unless no species is left |
| Question | (248,289)–(388,356) | multi-line, font 0, colour 197, centred both ways; only at question nodes |
| Answer buttons | left (81,288)–(233,350), right (404,288)–(556,350) | only at question nodes; see below |
| Possible species list | (397,81)–(565,278) | PDA list; *A* 193, *B* 192, text 197 (150 when it holds a single species), hover highlighting |
| Statement | (77,357)–(557,405) | the node's statement, see below |
| Category bar | see §1 | |

**Answer buttons.** Each shows sprite 319 at its top-left with the answer's picture (sprite from
the tree's answer line) centred in the button rectangle; the answer's label is the button's
tooltip (it isn't drawn). Unlike other controls they act on release: pressing shows sprite 320,
releasing inside the button selects that answer (sound 20033) and moves to child 0 (left) or 1
(right); moving out and releasing cancels. Confidence: high (medium for the exact frame offset
of sprite 319 against the 152×62 button area; observe).

**Statement.** The node's statement line is laid out word by word in font 2, colour 255, from 4
px inside the top-left corner, wrapping at the right edge − 4. Each `<phrase/X/level>` mark shows
its phrase as a separate word group; a mark with a level other than 0 is clickable: it turns red
(249) under the pointer and clicking it (sound 20034) goes back to the tree node whose path is
the current path cut to *level* − 1 digits, i.e. the question that the phrase answers. Plain
text is not clickable. `X` and `x` are displayed and behave identically, and a trailing "/"
after the level is ignored. Confidence: high.

**Possible species list.** All species lines (`!name/number`) below the current node (for a
species node, its one species). Each item shows the **name as written in the identifier tree**,
which differs from the object table for some species (tree "Date Palm" vs table "Palm", "Fir"
vs "White Fir", "Spruce" vs "Black Spruce", "Walnut" vs "Black Walnut", "Oak" vs "White Oak",
"Maple" vs "Red Maple", "Elm" vs "American Elm", "Aspen" vs "Quaking Aspen" …), and
the list is sorted by those tree names in byte order. Clicking an item is the player's guess (any
time, not only at a leaf); the guess is matched by the line's **object-type number**, not by
name. (The Field Guide, checklist, census and graphs show object-table names.)

**Random draws.** Here and in §6 and §10, rand(*m*) is one output of the shared game generator
(the 15-bit value of `objects.md`'s rand) taken modulo *m*. A **random scan** of the object types
works on the list 1 … *n* (*n* = number of loaded types, 207 in the retail data):
1. draw *i* = rand(*n*) and remove the *i*-th remaining entry (counting from 0), moving the last
   entry into its place;
2. if entries remain, draw the next *i* = rand(number remaining) at once, before the removed type
   is tested;
3. test the removed type; stop if it qualifies, otherwise continue with step 1's removal using
   the *i* already drawn.
So a scan that stops at the *k*-th type tested has drawn *k* + 1 numbers (*n* if it runs through
every type), and every type is equally likely to be tested at each position. (A right guess,
below, also runs one scan, until it reaches the guessed type, to mark it identified.)

**Choosing the species to identify.** A random scan for a type that is in the category, not yet
identified, available, and has a population above 0 (§ Game state). If the scan runs out, the
category has nothing to identify. Because the scan uses the shared generator, opening this page
or changing category changes the simulation's random sequence. Confidence: high.

**Opening the page.** The page checks all six categories (each check is a search as above, so it
draws random numbers) and gives categories with nothing to identify the dark icon. Then:
- if a species and a tree position are remembered from the last visit, and that species is still
  unidentified, available and present, it continues there (same category, species and node);
- otherwise it selects the remembered category (trees at first) as below.
The remembered category, species and node last for the session (not saved with the park).
Confidence: high.

**Nothing to identify.** When the selected category has nothing to identify, the page is
rebuilt without the picture, the answer buttons and the possible-species list. What remains
is the message, the labels and the category bar over background 302. The background's own
art (the list's scroll arrows, the hatched answer-button frames) shows where those controls
would be: no rows, no track fill, no thumb. (corrected 2026-11-30, cross-check with R13;
question 5; confidence: high)

**Selecting a category** (bar button, sound 20010): loads that category's tree, searches for a
species. If found: the picture, the root node and the list are shown. If not: titles, picture,
question, buttons and list are cleared, the message area shows "You have no more trees to
identify at this time." ("shrubs", "grasses or flowers", "mammals", "birds", "reptiles or
amphibians" for the others) and the button gets its dark icon. Confidence: high.

**Guessing.** Clicking a list item:
- **right** (the item is the species being identified): sound 20031; the species is marked
  identified (it appears ticked in the checklist and is never picked again); a counter of correct
  identifications goes up by one (read by the email/promotion rules, `events.md` §2). The
  counter belongs to the program run: it is not saved, not reset by a new park or a load, and
  loading a park adds one per species identified in it; only the per-species identified mark is
  saved;
  the result box opens with sprite 316 and "Correct! | | *name*, your species | list has been
  updated." (*name* = the player name);
- **wrong**: sound 20032; the result box with sprite 317 and "Sorry! | | Better go back and | look
  more carefully.".

**Result box.** Modal over (69,59)–(571,412). The picture (400×258) is centred in that area at
(120,106)–(520,364); the text is a multi-line label over the same rectangle, font 5, colour 255,
centred both ways. Buttons (relative to the picture's top-left, absolute here):

| Button | Rectangle | Shown as | Click (each closes the box) |
|---|---|---|---|
| Next species | (138,297)–(215,342) | label "Next species", font 3, colour 255, centred | sound 20035; acts like clicking the current category button (sound 20010, a new species is searched) |
| Go to the field guide (right answer) | (424,297)–(500,342) | the book icon in sprite 316; tooltip "Go to the field guide page for this species" | sound 20035; switches to the Field Guide tab, on the identified species' category, showing its page |
| Try Again (wrong answer) | (424,297)–(500,342) | label "Try Again", font 3, colour 255 | sound 20038; back to the root node of the same species |

Confidence: high.

### 5. Species Checklist

Background 303 (static; nothing reacts except the print button).

| Element | Rectangle | Details |
|---|---|---|
| Title | (119,65)–(521,92) | "*name*'s Species Checklist", font 17, colour 51, centred both ways |
| "Plants" | (164,95)–(197,119) | font 5, colour 51, left, top |
| "Animals" | (384,95)–(546,119) | font 5, colour 51, left, top |
| Plants list | (109,118)–(310,375) | PDA list, *A* 198, *B* 199, text 0, no hover highlighting |
| Animals list | (331,118)–(532,375) | same |
| Print | (528,62)–(574,99) | invisible; tooltip "Print Species Checklist"; prints a single monochrome text-report page straight to the configured printer (no print dialog; uses `Park > Page Setup...` settings): bold Arial heading `"Species Checklist - <Month> <Year>"`, `"Plants"` and `"Animals"` column headings, and the entries of both lists (stripping any leading icon/control character), splitting either side into two sub-columns if it exceeds 45 entries (updated 2026-11-30, R15; confidence: high) |

Entries: every available natural type (plants: trees, shrubs, grasses and flowers; animals:
mammals, birds, reptiles and amphibians) that is identified or has a population above 0. The
plant names are cut at the first "(" (no available plant name has one). Identified species get
the tick (sprite 313) at x + 8 of the row; every name is drawn at x + 33. Sorting is by byte
order of the internal entry, which starts with "*" for identified species, so **all identified
species come first** (alphabetical), then the unidentified ones present in the park. Clicking a
row does nothing. Confidence: high.

**Row colours** (corrected 2026-11-30, cross-check with R13; question 3). Unlike the other
lists (§1), each item row's colour depends on where the row is on the screen. Take *y* as the
row's own top on the screen, 15 as the row height, and *f* as the number of the first visible
item (1 unless the list is scrolled). The row is *A* (198) when ⌊*y*/15⌋ + *f* is odd, else
*B* (199). Each row is 15 px below the one above, so for item *k* (first item 1),
⌊*y*/15⌋ = ⌊*y*₀/15⌋ + *k* − *f*, where *y*₀ is the **list's** top on the screen. The rule
therefore comes down to: item *k* is *A* when ⌊*y*₀/15⌋ + *k* is odd. That depends on the
item and on the list's screen position, not on scrolling, so an item keeps its colour when the
list scrolls. Both lists have *y*₀ = 118 and ⌊118/15⌋ = 7 is odd, so even items are *A* and odd
items *B*: 199, 198, 199, … from the top, the reverse of the other lists. Empty rows below keep
§1's striping from the list top (*A* on rows 0, 2, 4, …), so after an even number of items two
198 rows meet. Confidence: high. (Restated 2026-11-30 after review: an earlier wording put
the row's own top into the item-number form, which made every item 199.)

### 6. Field Guide

Always opens on the Trees index. Category bar as in §1 (no dark icons).

**Index page** (background 12500 + category):
- Title: the category name ("Trees" … "Reptiles and Amphibians"), font 17, centred, top-aligned
  in (69,99)–(571,109) (the text overhangs the short rectangle). Colour by category: trees 242,
  shrubs 150, grasses 150, mammals 57, birds 242, reptiles 57.
- Entries: every **available** type of the category (presence doesn't matter), with its
  **object-table name** (not the identifier tree's), sorted by that name in byte order, as
  clickable labels, font 3, at most 20 characters of the name. Row height *h* =
  the font's text height. The first ⌈*n*/2⌉ entries form the left column, x 189–320, the rest
  the right column, x 379–510; both start with their first row at y = 129 + *h* (rows
  *h* + 1 tall, every *h*). Text colour by category: trees 242, shrubs 112, grasses 112,
  mammals 137, birds 242, reptiles 137; an entry under the pointer is drawn in colour 50.
- Clicking an entry (sound 20040) opens that species' page.
- Clicking the selected category's bar button again on the index does nothing; on a species
  page it returns to the index.

**Species page** (background 12000 + *N*, which contains the pictures). Text from encyclopedia
entry 13000 + *N*: the first line is section 1, then a "*" line, section 2, "*", section 3, "*",
section 4, "*", then section 5's heading and item lines up to the next "*" or empty line. (Only
one line is read for each of sections 1–4.) Layout, with "tree" meaning the Trees category:

| Section | Rectangle (trees) | Rectangle (other categories) | Font, colour, alignment |
|---|---|---|---|
| 1 common name | (69,79)–(571,119) | same | font 17, title colour (as index), centred, top |
| 2 scientific name | (69,104)–(571,119) | same | font 16; trees 53, shrubs 153, grasses 153, mammals 57, birds 53, reptiles 57; centred, top |
| 3 description | (101,123)–(385,195) | (101,123)–(558,195) | font 3, entry colour (as index), multi-line, left, top, line spacing −1 |
| 4 second paragraph | (189,229)–(385,292) | (101,205)–(270,292) | same as section 3 |
| 5 heading | (257,305)–(385,319) | (102,301)–(270,319) | font 16; trees 141, shrubs 150, grasses 150, mammals 143, birds 141, reptiles 143; left, top |
| 5 items | (257,321)–(385,458) | (103,317)–(369,458) | each item on its own line as "  ·*item*" (two spaces, a middle dot), font 3, section 2's colour, multi-line, line spacing −1 |

Section 4 is shown the same way for plants and animals; only the Trees layout differs (narrower
text beside the tree picture). This answers `text-resources.md` question 7.

**Buttons** (invisible areas over the page art; they keep their positions on index pages, where
they do nothing):

| Button | Tooltip (species page only) | Click |
|---|---|---|
| Play sound | "Play sound for this species", only if the species has a call | plays sound 21000 + *N* if the species has a call; otherwise nothing |
| Next species | "Next species" | sound 20041; the next entry of the category's index order, wrapping to the first |
| Previous species | "Previous species" | sound 20041; the previous entry, wrapping to the last |

Positions are set when an index is shown (and kept for its species pages):

| Category | Previous | Next | Play sound |
|---|---|---|---|
| (page opened) | (74,380)–(103,407) | (536,380)–(566,407) | (523,67)–(566,110) |
| Trees | (78,376)–(107,402) | (530,377)–(559,403) | unchanged |
| Shrubs, Grasses | (73,379)–(102,405) | (537,380)–(566,406) | unchanged |
| Mammals | (82,377)–(111,403) | (530,376)–(559,402) | (522,67)–(561,106) |
| Birds | (73,379)–(102,405) | (537,380)–(566,405) | (524,68)–(564,107) |
| Reptiles | (79,378)–(108,404) | (529,377)–(558,403) | unchanged |

"Unchanged" means the Play sound area keeps the position it had (from opening or from a
previously shown Mammals/Birds index). Every command on this page (any click that reaches it)
first draws one number, rand(*n*), as the first step of a random scan (§4); only Play sound
continues the scan, which runs until it reaches the shown species' type (so it draws as in §4
until that type is tested). Other commands use no further draws. This side effect is worth
reproducing only if exact random sequences matter. Confidence: high.

### 7. Email

**List** (background 304):

| Element | Rectangle | Details |
|---|---|---|
| Header | (89,68)–(537,89) | "From␣…␣Subject␣…␣Date␣…␣Read", one string with 21, 19 and 13 spaces between the words (from the executable's embedded text; corrected 2026-11-30, cross-check with R13), font 5, colour 151, left, top |
| Message list | (83,90)–(558,372) | PDA list, *A* 197, *B* 198, text colour 243, hover highlighting, scroll sprites 335 (up), 336 (down), 334 (thumb); rows 15 px apart (18 complete rows, y 90–360; measured on screen) |

Each row: sender at x + 8, subject at x + 158, date at x + 318 (x = 83, the list's left edge); a
row of an unread message that asks for an answer (a Yes/No entry; which entries do is fixed in
the executable, not by the `*`/`?` marker, see `events.md`) has the envelope (312) at x + 130; a
read message has the tick (313) at x + 425 ("Read" column). The texts are not clipped against each other. The date is
"Mon. 'YY": three-letter month, a full stop, a space, an apostrophe and the year (step ÷ 48) with
at least two digits, taken when the message arrived (`clock-and-money.md`). The list holds at
most 19 messages: before it is shown, deleted messages are dropped and then messages are removed
from the end of the queue until 19 remain. The queue is newest first (`events.md` §4.2), so the
newest message is the top row and the oldest are the ones dropped. Clicking a row (sound 20042)
opens the message. Confidence: high.

**Message** (background 331, the envelope):

| Element | Rectangle | Details |
|---|---|---|
| Header | (99,105)–(541,159) | "From: *sender*\|Subject: *subject*\|Date: *date*", font 16, colour 243, multi-line, left, top |
| Body | (99,169)–(541,332) | message body, font 16, colour 243, multi-line (body "\|" breaks as in the data) |
| Yes | (246,331), sprite 333 (to (292,355)) | only for an unanswered Yes/No message; label "Yes", font 3, colour 151, centred in the button minus 2 px at the bottom |
| No | (343,331), sprite 333 (to (389,355)) | same, "No" |
| Back | (215,375), sprite 332 (to (270,398)) | label "Back" in (215,375)–(264,396), font 3, colour 151, centred |
| Delete | (368,375), sprite 332 (to (423,398)) | label "Delete" in (368,375)–(417,396) |

Opening an unread message whose email has a voice (RIZZO.SPD type 5, 16000 + slot; group 16009
has slots 9–35) plays it. Which emails have one and what triggers each email is R8's.

The buttons act on the message (R8 owns the effects; the order here is exact):

| Button | Sound | Effect |
|---|---|---|
| Yes | 20043 | 1. if the message pays on reading and is unread, pay it (`clock-and-money.md`); 2. apply the "accept" effect (gazebo rental, gift …); 3. mark it answered (the Yes/No buttons never come back); 4. mark it read. The Yes/No buttons are removed; the message stays open. |
| No | 20044 | 1. pay-on-read as above; 2. "decline" has no effect; 3. mark it read. Buttons removed, message stays open. The message is **not** marked answered, so reopening it shows Yes/No again and it can still be accepted later. |
| Back | 20045 | pay-on-read as above; mark it read; back to the list. |
| Delete | 20046 | pay-on-read as above; mark it deleted (it disappears from the list); back to the list. |

Leaving an open message any other way (another tab, closing the PDA) runs the same
pay-on-read rule and marks it read, as Back does. Confidence: high for the order and the button
effects on the message's state (they agree with `events.md`); the "accept" effects themselves
are R8's.

### 8. Budget

Background 305. Labels only, no controls; built when the page opens and not updated while it is
shown. Values are written "$" then "-" if negative, then the digits with commas every three
(as in the park view). Lines from `clock-and-money.md`.

| Element | Rectangle | Font, colour, alignment |
|---|---|---|
| "Budget For Year %d" (*year* = step ÷ 48) | (84,75)–(571,103) | 7, 255, left, vertically centred |
| "Balance from last year" | (69,117)–(431,141) | 6, 0, right, v-centred |
| its value | (69,117)–(541,141) | 6, 0, right, v-centred (corrected 2026-11-30, cross-check with R13) |
| "What you've spent" | (84,155)–(320,173) | 5, 0, left, v-centred |
| "What you've earned" | (335,155)–(541,173) | 5, 0, left, v-centred |
| Plants, Animals, People Stuff (rows *r* = 0–2) | label and value in (84, 194 + 24*r*)–(305, 218 + 24*r*) | 4, 0; label left, value right; both v-centred |
| Tax Revenue, Park Revenue, Eco Awards (rows *r* = 0–2) | label and value in (335, 194 + 24*r*)–(541, 218 + 24*r*) | same |
| "Total Spent" and its value (Plants + Animals + People Stuff) | (84,279)–(305,309) | 5, 0; label left, value right; both v-centred (corrected 2026-11-30, cross-check with R13) |
| "Total Earned" and its value (Tax + Park + Eco) | (335,279)–(541,309) | same (both v-centred; corrected 2026-11-30, cross-check with R13) |
| "Current Money Available" and the balance | (89,366)–(551,392) | 7, 0; label left, value right; both v-centred (corrected 2026-11-30, cross-check with R13) |

Confidence: high.

### 9. Park Information

Background 306.

| Element | Rectangle | Details |
|---|---|---|
| "Park Information" | (69,89)–(571,139) | font 7, colour 223, centred, top |
| "Name:", "Level:", "Climate Type:", "Minimum Temperature:", "Annual Rainfall:" | x 69–311, rows (155–179), (180–202), (205–225), (230–248), (255–261) | font 16, colour 136, right, top |
| values | x 316–571, same rows | font 16, colour 0, left, top: player name; "Skink Class" … "Elk Class" by ranger class; region name; region minimum temperature in °F, i.e. *L* − 50 with *L* the climate table's yearly low (stored as °F + 50, `objects.md` Constants), number only; region rainfall in inches (number only) |
| "  Population\|  Graphs" | (101,298)–(239,364) | button; label font 3, colour 30, multi-line, left, v-centred |
| "  Park\|  Census" | (262,298)–(374,365) | button, same style |
| "  Change\|  Park\|  Location" | (395,297)–(534,364) | button, same style |

Each button plays 20047 and replaces this page with its sub-page (the tab highlight stays on
Park Information). Every sub-page has a "Back to Park Info" button at (87,355)–(133,392)
(invisible, over the book art; tooltip "Back to Park Info") that plays 20051 and rebuilds Park
Information. Confidence: high.

#### Change Park Location

Background 308 (the climate map) at the page origin.

- Title "Change Park Location" (69,66)–(571,91), font 7, colour 103, centred, top. It is
  clickable and does the same as Back (quirk).
- The climate map control covers the page rectangle and behaves as on the location screen
  (`interface.md`): mask 344 at the page origin, sound 20073 on a region, highlight 400 + region,
  region name (font 14, colour 0, centred on the point) at the anchor relative to the page origin
  (Tropical (380,310), Subtropical (310,210), Maritime (70,60), Continental Warm (310,140),
  Continental Cool (330,90), Semi-Arid (200,200), Arid (140,230), Mountain (110,70),
  Mediterranean (100,190); add (69,59)), and the rain/temperature gauge at (494,174)–(572,278)
  (exact hard-coded layout, labels, colours 210/144 and scaling formulas in `interface.md` under
  Park location screen; added 2026-11-30, R15).
  It starts on the park's current region.
- "Change" (492,355)–(556,391): label font 3, colour 0, centred; tooltip "Change Park Location".
  Shows the confirmation box (no sound).
- Confirmation box (modal; clicks outside it play 20065): sprite 347 centred in the page, at
  (170,158)–(470,358):
  - "Are You Sure?" (185,166)–(455,190), font 7, colour 255, centred, top;
  - "Changing the location of your park may make some of the plants and animals in your park
    very unhappy.|You might want to save your park first." (185,198)–(455,308), font 4,
    colour 255, multi-line, centred, top;
  - "OK, Change" (220,309)–(300,340), font 16, colour 255, centred: the park's climate region
    becomes the selected one and Park Information is shown. At once, the same climate set-up as
    when a park is created runs: the region's yearly low and high temperature, rainfall class and
    rainfall replace the old ones, and every natural type's suitability rating (card frame,
    `objects.md` "Climate suitability") is recomputed for the new climate. Nothing else is reset
    or changed (plants, animals, terrain moisture, money, history). The current temperature
    follows the new low and high from the next weekly climate update (`clock-and-money.md`);
  - "Don't Change It" (340,309)–(420,340): closes the box.
- Back discards the selection.

Confidence: high.

#### Park Census

Background 309.

| Element | Rectangle | Details |
|---|---|---|
| "Park Census" | (69,74)–(571,109) | font 7, colour 223, centred, top |
| "Plants" | (130,119)–(308,140) | font 5, colour 223, centred both ways |
| "Animals" | (335,119)–(513,140) | font 5, colour 223, centred, top |
| Plants list | (130,141)–(308,350) | PDA list, *A* 150, *B* 184, text 0, no hover highlighting |
| Animals list | (335,141)–(513,350) | same |
| Back | (87,355)–(133,392) | as above |
| Print | (506,76)–(552,113) | invisible; tooltip "Print Park Census"; prints a single monochrome text-report page using the same routine as Print Species Checklist (no print dialog): bold Arial heading `"Park Census - <Month> <Year>"`, `"Plants"` and `"Animals"` headings, and all Plants and Animals list entries (species names and counts, stripping any leading icon/control character), splitting either side into two sub-columns if it exceeds 45 entries (updated 2026-11-30, R15; confidence: high) |
| legend | skull 346 at (224,366); "I'm starving" (244,366)–(349,384); mouth 345 at (354,366); "I'm being overeaten" (374,366)–(539,384) | labels font 0, colour 0, left, top |

Entries: every available natural type with a population above 0, as "*name* (*count*)" with the
object-table name, plants (trees, shrubs, grasses and flowers) in the left list, animals in the
right, **sorted by count, highest first**, but not stably (corrected 2026-11-30, cross-check
with R13; question 4). Plants and animals are sorted together, in one list, which is then split
into the two columns in order. Start from type-number order and walk the list from the head,
comparing each species with the one after it. A species with a smaller count than the one
after it is moved to the end of the list. The walk carries on from that next species, which
is next compared with the species now after it. Each walk runs to the list's current end,
including species moved to the end during that same walk. Walks repeat until one moves
nothing. Equal counts end up in the order these moves leave them, which is neither type nor
name order.

Text at x + 2. The count is the **graph population** (§ Game state): a tree
counts all three stages under its mature name, an animal with a water form both forms under the
land form's name (this answers `objects.md` Q18). The warning marks use a different count: *P*
= the listed type's **own live number of individuals right now** (for a tree only its mature
individuals, for an animal only its land form). If *P* = 0 no marks are computed (normal colour,
no icons). Otherwise, with *h*<sub>max</sub> the listed type's max health (for a tree, the mature
stage's) and *U*,
*u*<sub>predation</sub>, *u*<sub>starvation</sub> its running cause values (`animals.md` §13;
for a tree, all stages' losses recorded on the mature type):
- if *U* > *P* · ⌊*h*<sub>max</sub> / 3⌋ the name is drawn in red (143), and then
  - if *u*<sub>predation</sub> / *U* ≥ 0.2 the mouth (345) is drawn at x + 138 ("I'm being
    overeaten");
  - if *u*<sub>starvation</sub> / *U* ≥ 0.2 the skull (346) is drawn at x + 138, or at x + 123
    when the mouth is there too ("I'm starving"). Plants have no starvation cause, so the skull
    never shows for them.
- *U* is not saved with the park: after a load it is 0 until the next weekly final pass, so a
  census opened in that time shows no marks (`animals.md` §13; corrected 2026-11-30,
  cross-check with R13).
Confidence: high for the rule and layout; the causes' contents are `animals.md` §13 and
`plants.md` §11.

#### Population Graphs

Background 315. Opening it plays 20047 (the Park Information button) and 20054.

| Element | Rectangle | Details |
|---|---|---|
| "Population Graphs" | (69,74)–(571,89) | font 7, colour 223, centred, top |
| "Select the species to graph:" | (86,102)–(235,133) | font 3, colour 138, multi-line, spacing −3 |
| Slots 1–5 | x 106–235; y (133–169), (176–211), (219–254), (262–297), (305–340) | the slot's species name or "Species 1" … "Species 5"; font 3, colour 0, multi-line, centred both ways; the coloured tabs left of them are background art |
| Graph | (270,133)–(523,327) | see below |
| Y labels | 6 labels, x 250–268, centred on the 6 grid levels | 0, *M*/5, 2*M*/5 … *M* (each ⌊*M*/5⌋ · *k*); font 3, colour 55, right |
| X labels | 6 labels, centred on x = 270 + *k*·⌊253/5⌋ (*k* = 0–5), y 330–342 | see below; font 3, colour 55, multi-line, centred horizontally and **top**-aligned (first line's top at y 332; the second line hangs below 342, unclipped; corrected 2026-11-30, cross-check with R13), spacing −3 |
| "Select the number\|of years to graph:" | (139,358)–(369,399) | font 3, colour 138, multi-line, spacing −3 |
| Years buttons "1", "5", "10", "50", "100" | (270,367)–(309,390), (329,367)–(368,390), (387,367)–(426,390), (443,367)–(482,390), (497,367)–(536,390) | font 3, colour 0, centred; the chosen one has sprite 329 at its top-left + (3,2), drawn under the number (corrected 2026-11-30, cross-check with R13) |
| Back | (87,355)–(133,392) | as above |
| Print | (506,76)–(552,113) | invisible; tooltip "Print Population Graph"; prints a single monochrome vector line-graph page straight to the configured printer (no print dialog; 8 × 10 in monochrome bitmap rendered from a metafile): bold Arial heading `"Population Graphs - <Month> <Year>"`, a labelled 5×5 grid matching the current scale (population on the vertical axis; 1, 5, 10, 50 or 100 years on the horizontal axis), up to 5 plotted species curves distinguished by 5 monochrome line styles (solid, dashed, dotted, dash-dot, dash-dot-dot) rather than colour, and a legend below pairing each selected species' name with its line style (updated 2026-11-30, R15; confidence: high) |

X labels, left to right: for 1 year "12 Mo.|ago", "9", "7", "5", "3", "Now"; for *Y* = 5, 10,
50 or 100 years "*Y* Yrs.|ago", then ⌊4*Y*/5⌋, ⌊3*Y*/5⌋, ⌊2*Y*/5⌋, ⌊*Y*/5⌋, "Now".

**Plot.** The graph rectangle (one pixel larger right and down) is filled black (0), with 4
horizontal and 4 vertical grid lines in colour 222 at fifths of its height and width. *M* is the
largest of the plotted values (at least 10), rounded up to a multiple of 10 if ≤ 100, of 100 if ≤
1,000, else of 1,000. Each slot with a species plots its 50 values *v*₀ … *v*₄₉ (newest first) as
a polyline: point *i* at x = 523 − *i* · 253 / 49 (integer division of the product), y = 327 −
*v*ᵢ · 194 / *M* (integer division), so "now" is at the right edge. Line colours: slot 1 144, slot
2 146, slot 3 150, slot 4 43, slot 5 252.

**Picking a species.** Clicking a slot (sound 20029) opens a list over the graph,
(235,133)–(395,342), PDA list with *A* 93, *B* 111, text 0, hover highlighting: "(NONE)" then
every available natural type whose values at the current scale are not all 0, sorted by name
(byte order; "(NONE)" stays first). Choosing an item (sound 20053) closes the list and puts the
species in the slot (its name replaces "Species *n*"), or empties the slot for "(NONE)". While the
list is open other controls still work but the weekly refresh is skipped.

**Choosing years** (sound 20054) changes the scale and redraws. The scale (default 1) lasts for
the session; the five slots are kept with the saved park.

**Population history** (recorded by the simulation, read here). Every object type keeps five
rings of samples: *A* (50 entries), *B* (40), *C* (25), *D* (40), *E* (25), all 0 at the start,
and a sample counter *n*. In the last step of each week (`plants.md` §1, "Final pass") **every**
type, including those with no individuals, records once: *n* increases by 1, then
- if *n* mod 100 = 0: *E* receives the average of the two oldest entries of *D*;
- if *n* mod 50 = 0: *D* receives the average of the five oldest entries of *C*;
- if *n* mod 10 = 0: *C* receives the average of the two oldest entries of *B*;
- if *n* mod 5 = 0: *B* receives the average of the five oldest entries of *A*;
- always: *A* receives the type's own current number of individuals (no stage or form sums).
(Averages are integer, rounded down. "Receives" pushes a new newest
entry and drops the oldest. Coarse rings are filled before the finer ones, so they see the values
about to drop out.) *A* covers the last 50 weeks, *B* the 200 before, *C* 250 more, *D* 2,000 more,
*E* 2,500 more. Writing *X*[*k*] for the *k*-th newest entry (*k* = 0 newest) and avg for the
integer average, the 50 plotted values *v*₀ … *v*₄₉ are:

| Years | Values |
|---|---|
| 1 | *v*ᵢ = *A*[*i*] |
| 5 | *v*ⱼ = avg *A*[5*j* … 5*j*+4] (*j* = 0–9); *v*₁₀₊ᵢ = *B*[*i*] (*i* = 0–39) |
| 10 | *v*ⱼ = avg *A*[10*j* … 10*j*+9] (*j* = 0–4); *v*₅₊ₖ = avg *B*[2*k*, 2*k*+1] (*k* = 0–19); *v*₂₅₊ᵢ = *C*[*i*] (*i* = 0–24) |
| 50 | *v*₀ = avg *A*[0 … 49]; *v*₁₊ₖ = avg *B*[10*k* … 10*k*+9] (*k* = 0–3); *v*₅₊ₖ = avg *C*[5*k* … 5*k*+4] (*k* = 0–4); *v*₁₀₊ᵢ = *D*[*i*] (*i* = 0–39) |
| 100 | *v*₀ = avg *A*[0 … 49]; *v*₁ = avg *B*[10 … 29]; *v*₂ = avg *B*[30 … 39]; *v*₃ = avg *C*[5 … 14]; *v*₄ = avg *C*[15 … 24]; *v*₅₊ₖ = avg *D*[2*k*, 2*k*+1] (*k* = 0–19); *v*₂₅₊ᵢ = *E*[*i*] (*i* = 0–24) |

The 100-year view skips *B*[0 … 9] and *C*[0 … 4] (quirk). When the PDA reads a tree's values
it adds the three stages' series entry by entry, and for an animal with a water form both forms'
series (§ Game state). A type's **population** used by
Identa-Species, the checklist and the census is *A*[0]. The history is kept with the saved park.
Confidence: high.

### 10. Name That Song

A quiz for one or two players: hear a bird call, pick the bird among 3 (Easy) or 5 (Hard) cards.
Five rounds per player. The game is lost when the page is left (it always reopens on the set-up
screen).

**Set-up** (background 321):

| Element | Rectangle | Details |
|---|---|---|
| "Name That Song" | (69,89)–(571,139) | font 7, colour 46, centred, top |
| "Number of players:  " | (132,167)–(319,199) | font 14, colour 212, left, top |
| player count | (280,167)–(319,199) | "1" or "2", font 14, colour 46 |
| "Difficulty Selected:" | (336,167)–(469,249) | font 14, colour 212 |
| difficulty | left edge 481, top 167 | "Easy" or "Hard", font 14, colour 46, left |
| One Player | (160,200)–(270,250) | tooltip "One Player"; sprite 350 when selected, else the background art |
| Two Players | (160,268)–(270,318) | tooltip "Two Players"; sprite 351 when selected |
| Easy | (374,200)–(484,250) | tooltip "Easy"; sprite 352 when selected |
| Hard | (374,268)–(484,318) | tooltip "Hard"; sprite 353 when selected |
| Play | (254,342)–(382,376) | label "Play", font 14, colour 46, centred both ways |

Defaults each time the page is built: one player, Easy. One Player (sound 20057) and Two
Players (20075) set the count; Easy (20058) and Hard (20076) set the difficulty; each click
redraws the selection. Play (20059) starts round 1 with player 1. Confidence: high (observed).

**Round** (background 330, overlay 322 for Easy or 323 for Hard at the page origin, strip 324 at
(69,353)):

| Element | Rectangle | Details |
|---|---|---|
| "Round" | (106,138)–(176,154) | font 14, colour 212 |
| round number | (163,138)–(206,154) | font 14, colour 46 |
| "Max Score This Round:" | (106,159)–(269,169) | font 14, colour 212, multi-line |
| max score | (167,179)–(269,199) | font 14, colour 46: 6 (Easy) or 10 (Hard) at the start |
| "Player 1 Score:" | (404,138)–(541,154) | font 14; colour 143 when it is player 1's turn, else 212 |
| player 1 score | (523,138)–(569,154) | font 14, colour 46 |
| "Player 2 Score:", score | (404,159)–(538,169), (523,159)–(569,169) | two players only; colours as above |
| Prompt | (69,210)–(571,249) | font 5, colour 147, centred, top: "Play Song", later "Select a Bird" |
| Play Song | (257,125)–(381,194) | the bird-and-notes art; after the first play it shows sprite 356 |
| Pointer | sprite 326 at (311,199), an arrow pointing up at the button | until the song is first played |
| Hint label | (169,364)–(197,382) | font 3, colour 214: "Hint:" once a hint is used |
| Hint text | from (201,364), width 247 | font 2, colour 212, multi-line, spacing −3 |

Cards (picture = card sprite 8000 + bird, a button; name below it, font 2, colour 148,
multi-line, centred both ways; Hint button below with label "Hint", font 3, colour 212):

| Mode | Card | Picture | Name | Hint |
|---|---|---|---|---|
| Easy | 1 | (164,233)–(218,301) | (146,303)–(233,328) | (170,331)–(208,351) |
| Easy | 2 | (293,249)–(347,317) | (274,319)–(361,344) | (299,347)–(337,367) |
| Easy | 3 | (421,233)–(475,301) | (403,303)–(490,328) | (427,331)–(465,351) |
| Hard | 1 | (101,222)–(155,290) | (84,291)–(171,316) | (107,319)–(145,339) |
| Hard | 2 | (199,233)–(253,301) | (181,303)–(268,328) | (205,331)–(243,351) |
| Hard | 3 | (293,249)–(347,317) | (275,319)–(362,344) | (299,347)–(337,367) |
| Hard | 4 | (387,233)–(441,301) | (369,303)–(456,328) | (393,331)–(431,351) |
| Hard | 5 | (484,221)–(538,289) | (466,291)–(553,316) | (490,319)–(528,339) |

**Choosing the birds.** When a round's page is built, the cards are filled in order, card 1
first. Each card runs its own random scan (§4) and takes the first type that is a bird (category
bit 0x20), has a call (sound 21000 + *N*), is not already on an earlier card of this round and
was not the answer of an earlier round of this game (either player's). Birds need not be
available or present in the park. After all cards are filled, one more draw, rand(3) (Easy) or
rand(5) (Hard), picks the answer: card 1 + that value. Within the qualifying birds each card is
therefore uniform, and the answer is uniform over the cards.

**Play.**
- Play Song: plays the answer's call (sound 21000 + *N*, any number of times). The first time
  the pointer is removed, an arrow (327) appears over each card and the prompt becomes "Select a
  Bird". Arrow positions (top-left): Easy (180,218), (309,234), (439,218); Hard (118,208),
  (218,219), (311,234), (403,218), (501,208). Each press also removes the covers from the cards
  and shows sprite 356 on the button.
- Hint on card *k* (sound 20060): the Hint button labels start in colour 212; after a hint the
  chosen card's turns 241 and the others 214. The marker 325 moves onto that Hint button;
  "Hint:" and the bird's call text (type 2, 15000 + *N*) are shown. The first hint on each card
  lowers the max score by 1.
- Clicking a card: cards can be clicked at any time, also before the song has been played (a
  blind guess). The Play Song button loses sprite 356; the clicked card gets the cover (355,
  55×68, drawn at the card picture's top-left, so it overhangs the 54-px card by 1 px on the
  right); the other cards lose theirs. Right card: sound 20031, the round ends. Wrong card:
  sound 20032; the first wrong click on each card lowers the max score by 1.
- End of round: the current player's score increases by the remaining max score. With one
  player the round number goes up; with two, player 1's turn passes to player 2 in the same
  round, and after player 2 the round number goes up and player 1 plays. The next round's (or
  turn's) page, with new cards, is built at once, with no delay (the right-answer sound plays
  over it). After round 5 (both players) the game-over page is shown the same way.

The max score can't go below 1 (Easy: 6 − 2 wrong − 3 hints; Hard: 10 − 4 − 5).

**Game over** (background 328, sound 20063 when shown):
- "Game Over" (69,99)–(571,139), font 7, colour 46, centred, top.
- "Player 1 Score:" centred in (69,215)–(507,259), font 14, colour 212; score at
  (347,215)–(571,259), colour 46, left.
- Two players: "Player 2 Score:" in (69,244)–(507,299) and score at (347,244)–(571,299); and
  in (69,144)–(531,179), font 5, colour 143, multi-line, centred: "Congratulations Player
  *n*--|you won!" for the higher score, or "You tied!".
- "Play Again" (234,324)–(356,360), font 14, colour 46, centred both ways: sound 20064, back to
  the set-up screen, built afresh: one player, Easy (corrected 2026-11-30, cross-check with
  R13; question 8).

Confidence: high for rules and layout; medium for the exact pixel position of the "Player N
Score:" label (its rectangle is wide and the text centred in it).

### 11. About box and credits

Opened by "About SimPark..." (menu bar). The box, sprite 348 (480×366), is centred on the screen
at (80,57)–(560,423).
- Credits panel (319,147)–(552,337): filled with colour 181. The credits text (type 2, ID 0) is
  shown line by line (lines end at CR; the LF after each is skipped), each line centred
  horizontally, in font 2. Line height *L* = the font's text height. The text starts at the top
  of the panel (its 7 leading blank lines push the title down) and scrolls up 2 px every 100 ms;
  when the top line has moved fully out, the text advances by one line. After the last line it
  starts again from the beginning. Only lines whose whole height fits above the panel's bottom
  are drawn.
- Fading: counting the visible lines from the top (0, 1, 2 …), lines 0–4 are drawn in colours
  181, 179, 177, 205, 207, the middle lines in 21 (black), and the last visible lines mirror
  that (the bottom line 181, then 179 …), so text fades in at the bottom and out at the top.
- "OK" (157,357)–(224,421), font 7, colour 255, centred both ways, over the rock art: any command
  on the box (this button) closes it.
- Credits headings are ordinary lines (they end in ":"); there is no special styling.
- The About box is its own screen: the park view is drawn behind the box (O1 saw the box over
  the computer screen; what stays visible behind it is whatever was drawn last), and nothing
  behind it reacts. Clicks outside the box do nothing; only OK closes it, returning to the
  screen it was opened from. The simulation keeps running meanwhile (§2: the clock is driven by
  the program's timer whatever screen is up). Confidence: high for the clock, medium for what is
  visible behind the box and for outside clicks (not observed).
This answers `text-resources.md` question 9. Confidence: high for the layout and timing; medium
for the exact fade order at the bottom edge.

### 12. Sounds

All `SOUNDZ.SPD` type 5 unless stated.

| Sound | When |
|---|---|
| 20010 | Identa or Field Guide category button; Identa "Next species" (as a category click) |
| 20022 | PDA opens or closes (`interface.md`) |
| 20029 | tab change (`interface.md`); a graph slot clicked |
| 20031 / 20032 | right / wrong guess (Identa, Name That Song) |
| 20033 | Identa answer chosen |
| 20034 | Identa statement phrase clicked |
| 20035 | Identa result: Next species, Go to field guide |
| 20038 | Identa result: Try Again |
| 20040 | Field Guide index entry |
| 20041 | Field Guide previous / next |
| 20042 | email opened |
| 20043 / 20044 / 20045 / 20046 | email Yes / No / Back / Delete |
| 20047 | Park Information sub-page button |
| 20051 | Back to Park Info |
| 20053 | graph species picked |
| 20054 | graph years chosen; opening Population Graphs |
| 20057 / 20075 | One Player / Two Players |
| 20058 / 20076 | Easy / Hard |
| 20059 | Play |
| 20060 | Hint |
| 20063 | game over shown |
| 20064 | Play Again |
| 20065 | click outside the "Are You Sure?" box |
| 20067 | click outside the Identa result box (empty slot: silent) |
| 20073 | region picked on Change Park Location |
| 21000 + *N* | species call: Field Guide play button, Name That Song |
| `RIZZO.SPD` type 5, 16000 + slot | voice of an email, on first opening |

Confidence: high.

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Page rectangle | (69,59)–(571,458) | hard-coded offsets from the centred PDA body | high |
| Category bar | 6 × 47 px buttons, 6 px apart, centred; buttons at y 414–462 (bar bottom at page bottom + 2, buttons 2 px lower) | hard-coded (sizes from sprite 70) | high |
| List scroll bar width | 18 px | hard-coded | high |
| List row height | font text height + 1 | hard-coded | high |
| Email list capacity | 19 messages | hard-coded | high |
| Field Guide index name length | 20 characters | hard-coded | high |
| Census "unhappy" threshold | *U* > *P* · ⌊*h*<sub>max</sub>/3⌋, *P* = the listed type's own live count (marks skipped when *P* = 0) | hard-coded | high |
| Census icon threshold | cause share ≥ 0.2 | hard-coded | high |
| Graph values per series | 50 | hard-coded | high |
| History rings | 50, 40, 25, 40, 25 entries; cascade every 5, 10, 50, 100 samples | hard-coded | high |
| Graph minimum scale | 10 | hard-coded | high |
| Graph line colours | 144, 146, 150, 43, 252 | hard-coded | high |
| Name That Song rounds | 5 per player | hard-coded | high |
| Name That Song max score per round | Easy 6, Hard 10; −1 per first hint and per first wrong click on each card | hard-coded | high |
| Credits scroll | 2 px every 100 ms | hard-coded | high |
| Credits fade colours | 181, 179, 177, 205, 207, then 21 | hard-coded | high |

## Edge cases and quirks

- **The PDA draws from the game's shared random generator**, so it changes later simulation
  outcomes: opening Identa-Species (six random scans, one per category, then possibly a
  seventh for the selected category), changing its category or "Next species" (one scan), a
  right guess (one scan for the guessed type), every Field Guide click (one draw, a full scan for
  Play sound), and each Name That Song round (one scan per card, then rand(3) or rand(5)). Scans
  and draws are defined in §4. A port that wants bit-exact random sequences must reproduce them;
  otherwise they can be given their own generator.
- **Population is the last weekly sample.** A species planted this week is not "present" for
  Identa, checklist or census until the week's last step has run; one that died out still counts
  until then.
- **Checklist ordering puts identified species first** (sorting on an internal "*" marker).
- **Census is sorted by count only**, not by name.
- **Declining a Yes/No email keeps it open to acceptance**: No doesn't mark it answered.
- **The Change Park Location title is a Back button.**
- **The Field Guide play-sound area keeps a stale position** for categories that don't set it.
- **The 100-year graph skips the newest 10 entries of *B* and 5 of *C*.**
- **The PDA's remembered page and Identa state outlive new games and loads** in the session.

## How to verify

1. Open the PDA in a new session: the welcome page with "Welcome, Ranger *name*." Switch tabs
   and close; reopening shows the last page. Open Park Census, close, reopen: Census again with
   the Park Information tab lit.
2. With the PDA open, watch Budget: the money line doesn't change when money changes; reopening
   the tab updates it. The date in the park view advanced meanwhile (simulation not paused).
3. Population Graphs: pick a species present in the park; leave the page open across a game
   week: the curve shifts left by one sample.
4. Identa-Species with one tree species planted: its picture appears; the list shows all trees.
   Click a marked phrase in the statement after answering two questions: the page returns to
   the earlier question. Guess wrong: "Sorry!"; Try Again returns to the first question. Guess
   right: "Correct!"; the checklist now lists it first with a tick; the Trees button turns dark
   if no other tree is left.
5. Field Guide: Trees index lists all 20 available trees in two columns; Alder's page shows
   section 4 beside the leaf; a mammal page shows section 4 under the description at the left.
6. Email: answer a gazebo request with No, go Back, reopen: Yes/No are shown again.
7. Park Census: plant 3 of one flower and 1 of another: the 3 comes first. Let animals starve:
   red name and skull.
8. Name That Song: play a round: each wrong card and each first hint per card costs 1 point
   once; the max score shows the reduction (observed: a hint took 6 to 5 and showed "Hint:" with
   the call text).
9. About SimPark...: credits scroll up about 20 px per second, fading at both edges, restart
   after the last line; OK closes.
10. A species that dies out: it keeps its census entry until the end of that week, then
    disappears.

## Confidence and open questions

Overall **high**: layouts, controls, sounds and data sources were traced for every page, and
the welcome, Identa (empty park), checklist, field guide index and page, email list, budget,
park information, census, population graphs (with the picker), change location (with the
confirmation box) and Name That Song set-up and round screens were checked against screenshots
of the running game (R11, 2026-11-30; kept outside the repository). Note that the dark category
icons (100–105) differ only subtly from the normal ones (70–75).
**Medium**: the exact placement of sprite 319 relative to the Identa answer buttons; the fade
order at the bottom of the credits; that park-view timers (new-mail flag, ambient calls) don't
run while the PDA is up; what stays visible behind the About box.

Open questions:
- ~~Printing (Print Species Checklist, Park Census, Population Graph, and Page Setup/Print) is not
  covered.~~ Answered: the three PDA print buttons above and `Park > Print...` / `Page Setup...`
  in `interface.md` (answered 2026-11-30, R15).
- The accept effects, pay-on-read emails and the email voices belong to R8 (`events.md`).

## Questions from implementation

From task 3F (2026-11-30), comparing the port with `ref-driver` screenshots of the same pages
(`docs/design/pda.md`, Comparison). Items 1–6 were observed and the port follows the
observation; please confirm or correct the body.

1. **List scroll track.** Every list's track between the arrows is filled in its colour *A*
   (census 150, checklist 198, email 197, Identa 193, picker 93). The thumb is drawn only when
   the list can scroll (empty and short lists show the arrows alone). §1 doesn't say either.

   **Answer (R13, 2026-11-30):** Confirmed. The track (the bar's area between the two arrows)
   is filled in the list's first colour *A* every time it is drawn. The thumb (18 px tall) is
   drawn only when the list has more items than complete rows. Let *m* = items − complete rows
   and *p* the number of rows scrolled (0 … *m*). The thumb's top is the track top at *p* = 0,
   the track bottom − 18 at *p* = *m*, and in between track top +
   trunc(*p* · (track height − 18) / *m*). §1 corrected. Confidence: high. Port: no change.
2. **Partial last row.** The space below the last complete row (e.g. census y 336–350, picker
   328–342, email 360–372) is not filled: the page background shows there, and on Population
   Graphs the x-axis labels stay visible under the open picker.

   **Answer (R13, 2026-11-30):** Confirmed. A list draws nothing of its own outside its
   complete rows and its scroll bar. It first stripes every complete row of the viewport
   (*A*, *B*, *A*, … from the top, whether or not an item is there), then draws the visible
   items over them. The leftover strip below shows whatever is underneath. A small quirk with
   no effect on the shipped lists: the striping pass skips a row whose bottom would land
   exactly on the list's bottom edge, while an item row is drawn there. None of the PDA lists
   has a height that is a multiple of the row height. Confidence: high. Port: no change.
3. **Species Checklist row colours.** The checklist's item rows start with colour 199 (item 0
   is 199, item 1 198, …), while the empty rows below continue with 198 on even rows (row 4
   after four items is 198 again). Every other list starts its items with *A* as §1 says. Is
   the checklist's *A*/*B* swapped for items, or is there another rule?

   **Answer (R13, 2026-11-30):** Another rule, used by the Species Checklist only. Empty rows
   come from the striping pass of question 2, which starts with *A* at the list's top row. Item
   rows are then repainted. In every other list item *k* (counting from 1, the first item 1)
   gets *A* when *k* is odd and *B* when even, so as the striping when the list isn't
   scrolled. The checklist instead colours each item row by its **position on the screen**.
   With *y* the row's own top on the screen, 15 the row height and *f* the number of the first
   visible item, a row is *A* when ⌊*y*/15⌋ + *f* is odd, else *B*. As rows are 15 px apart this
   equals: item *k* is *A* when ⌊*y*₀/15⌋ + *k* is odd, with *y*₀ the list's top on the screen.
   The colour is fixed by the item number and the list's position, and an item keeps it when
   the list scrolls. Both checklist lists have *y*₀ = 118 (⌊118/15⌋ = 7, odd), so the first item
   is *B* (199), the second *A* (198), and so on: in effect *A* and *B* swapped compared with
   the other lists, because of where the lists sit. The empty rows below keep the striping
   (row 4 from the top is *A*, so after four items two 198 rows touch). (Neither checklist list
   scrolls on the page anyway.) §5 corrected. Confidence: high. Port: matches the observation;
   a swap is exact for these two lists.
4. **Census order of equal counts.** Observed: plants "Alder (4), Bluebell (3), Bearberry (3),
   Buffalo Grass (1)" (Bluebell is type 77, Bearberry 58), animals "Armadillo, Bat, Blue Jay,
   Bluebird, Box Turtle (4 each), Hawk, Bobcat, Alligator, Warbler (1 each)" (141, 106, 157,
   155). Neither type order nor name order. Which order does the sort leave equal counts in?
   The port keeps type order.

   **Answer (R13, 2026-11-30):** The census sort is a particular procedure, not a stable sort,
   and it is applied to **one list of plants and animals together**. That list is split into
   the two columns only afterwards, keeping its order.
   1. Start with every listed species (available, natural, population above 0) in type-number
      order, each with its count.
   2. Walk the list from the head, comparing each species with the one after it. When a
      species has a **smaller** count than its successor, move it to the **end** of the list,
      then carry on from that successor: it is next compared with the species now after it.
      A walk runs to the list's **current** end, so species moved to the end earlier in the
      same walk are compared again before it stops. (Only this reading reproduces the
      observed columns. A walk limited to the original length gives "Hawk, Alligator, Bobcat,
      …".)
   3. Repeat the walk until one walk moves nothing.

   The result is highest count first, but equal counts end up in an order shaped by the moves.
   With the observed park (types 51 Alder 4, 58 Bearberry 3, 77 Bluebell 3, 86 Buffalo Grass
   1, 101 Armadillo 4, 102 Bat 4, 106 Bobcat 1, 130 Blue Jay 4, 131 Bluebird 4, 141 Hawk 1,
   155 Warbler 1, 157 Alligator 1, 171 Box Turtle 4), this procedure gives exactly the
   observed columns: Alder, Bluebell, Bearberry, Buffalo Grass, and Armadillo, Bat, Blue Jay,
   Bluebird, Box Turtle, Hawk, Bobcat, Alligator, Warbler. The census section is corrected.
   Confidence: high. Port: change: implement this procedure on the combined list.
5. **Identa-Species with nothing to identify.** The list draws no rows at all (only its scroll
   arrows on the background), and the answer buttons show only the background's hatched art.

   **Answer (R13, 2026-11-30):** Confirmed, and the reason is that those controls don't exist.
   When the selected category has nothing to identify, the page is rebuilt without the
   possible-species list, the answer buttons and the picture; only the message, the labels and
   the category bar remain. The arrows and the hatched button frames are part of background 302
   itself, which shows through. There are no rows, no track colour and no thumb. §4 corrected.
   Confidence: high. Port: no change.
6. **Alignments the tables leave open**: the Budget's "Balance from last year" value is
   centred vertically like its label; the Population Graphs x labels are top-aligned in
   y 330–342 (the "ago" line hangs below 342), "centred" being horizontal only; the chosen
   years frame (329) is drawn under the number, which stays visible.

   **Answer (R13, 2026-11-30):** All three confirmed.
   - The Budget's "Balance from last year" value is right-aligned and vertically centred, like
     its label. In fact every Budget label and value is vertically centred: the left-aligned
     ones and the right-aligned values alike, totals and "Current Money Available" included.
   - The Population Graphs x labels are multi-line, horizontally centred and **top**-aligned:
     the first line's top is 2 px below the rectangle's top (y 332). The second line follows
     below and is not clipped to the rectangle.
   - The years frame is created before the five year labels, and the PDA draws a page's
     elements in the order they were created, so the number is drawn over the frame.

   For all text labels: a top or left alignment starts 2 px inside the rectangle, a bottom or
   right alignment ends 2 px inside, and centring uses the whole rectangle. The Budget table
   and the Population Graphs table are corrected. Confidence: high. Port: no change.
7. **Email header.** "From␣…␣Read" is one label padded with spaces; the words' pens are at
   x 91, 237, 391 and 494 on screen (Arial black 16). How many spaces are there between the
   words? (The port places the four words at those positions.)

   **Answer (R13, 2026-11-30):** The header is one string from the executable's embedded text:
   "From", 21 spaces, "Subject", 19 spaces, "Date", 13 spaces, "Read" (72 characters). It is
   drawn as one label, font 5, colour 151, left/top, so its pen starts at x 89 + 2 = 91. The
   other words' positions follow from font 5's advance widths. §7 corrected. Confidence: high.
   Port: no change needed (same positions); drawing the one string gives them by
   construction.
8. **Play Again** (§10): does the set-up it returns to keep the player count and difficulty,
   or reset to one player, Easy (as when the page is built)? The port keeps them.

   **Answer (R13, 2026-11-30):** It resets. Play Again (sound 20064) discards the game-over page
   and builds a new set-up page exactly as when the page is first built: one player, Easy.
   Nothing of the finished game is carried over. §10 corrected. Confidence: high. Port:
   change: reset to one player, Easy.
9. **List arrow repeat rate** (§1, "the arrows repeat while held"): the delay before the first
   repeat and the repeat interval. The port uses 300 ms, then 100 ms.

   **Answer (R13, 2026-11-30):** The repeat is counted in frames, not milliseconds.
   - **The press** scrolls one row at once, as the mouse button goes down.
   - **While the button is held,** the arrow gets one tick per 125 ms frame. The tick comes
     from the frame's update of the current screen, and needs at least 30 ms since the
     previous tick (or since the press), which is always true after the first. The first five
     ticks do nothing. The sixth and every later tick scroll one row.
   - **Release** stops it.

   So the first repeat comes about 0.65–0.78 s after the press: the first tick falls on the
   first frame at least 30 ms after the press, plus five more frames. After that the list
   scrolls one row every 125 ms (8 rows a second). The thumb in the track can also be dragged,
   and a click on the track above or below the thumb scrolls one row (no repeat). This applies
   to every PDA list (one shared list control). §1 corrected. Confidence: high for the counts
   and the 30 ms; medium-high for when the frame update runs relative to the press. Port:
   change: about 6 frames (≈ 0.7 s) before the first repeat, then one row per frame (125 ms).

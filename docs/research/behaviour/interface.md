# Interface flow and layout: behaviour spec

> Provenance: research task R3; binaries `SIMPARK.EXE` (Version 1.0000, 645,632 bytes); 2026-11-29.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: spec review (wave 1), 2026-11-29.

## Summary

SimPark runs as a stack of full-window screens: a start-up sequence (logo, intro video,
title, second video), a launch flow (main menu, name and difficulty, park location, park map)
and the in-game screens (park view, park map, PDA). Every screen is a 640×480 panel centred in
the window; all positions below are in that 640×480 frame, origin top-left, x right, y down,
with rectangles given as (left, top)–(right, bottom), right/bottom exclusive. Controls are
images or text placed on the panel; a control reacts the moment the left mouse button goes
**down** on it (there is no pressed image and no release-to-confirm). Hovering a control that
has a caption shows a tooltip. A Windows menu bar appears only while the mouse is in the top
10 pixels of an in-game screen. Only typed characters reach the game from the keyboard
(no arrow keys, no function keys).

## Data it reads

### Sprite IDs

The game addresses sprites by a single number. A group in an `.SPD` archive with group ID *G*
and *n* entries holds sprite numbers *G* … *G*+*n*−1, and sprite number *N* is entry *N*−*G*
of the group that contains it (type 0 resources across `SIMPARK.SPD` and `COMPUTER.SPD`; the
two archives never overlap). Confidence: high.

A sprite's hotspot is added to the position the game draws it at (top-left = position +
hotspot). Put the other way round, the anchor point lies at (−hotspot x, −hotspot y) from the
image's top-left, which is why object sprites carry negative hotspots. When a sprite is drawn
mirrored left–right, its right edge is at position − hotspot x and its left edge at position −
hotspot x − width (the top is unchanged). For interface images the hotspot is mostly (0,0); the compass arrows (sprites 9–17)
and the location-screen region highlights (sprites 400–408) carry positive hotspots that place
them inside their parent image. Control rectangles are sized from the sprite's width and height.
Confidence: high for the rule (including the mirrored case); medium that all interface sprites
follow it.

| Sprite | Archive, group, frame | Size | Use |
|---|---|---|---|
| 1 | COMPUTER 1, 0 | 640×480 | Maxis Kids logo (start-up) |
| 2 | COMPUTER 1, 1 | 640×480 | SimPark title (shown while loading) |
| 88, 89 | COMPUTER 88, 0–1 | 22×74, 15×74 | rain and temperature tube frames on the location screen (high; corrected 2026-11-30, cross-check with R15) |
| 92 | COMPUTER 88, 4 | 640×480 | main menu background (four rocks) |
| 94 | COMPUTER 88, 6 | 640×480 | name and difficulty background |
| 96 | COMPUTER 88, 8 | 640×480 | park location background (climate map of the USA) |
| 98 | COMPUTER 88, 10 | 640×480 | park map choice background |
| 99 | COMPUTER 88, 11 | 64×22 | back arrow drawn on the park map choice screen |
| 300 | COMPUTER 300, 0 | 576×475 | PDA body with its tab bar |
| 302, 303, 305, 306, 308, 309, 315, 321 | COMPUTER 300, frames 2, 3, 5, 6, 8, 9, 15, 21 | ~502×351 | PDA page backgrounds: Identa-Species, Species Checklist, Budget, Park Information, Change Park Location, Park Census, Population Graphs, Name That Song |
| 314 | COMPUTER 300, 14 | 502×351 | PDA welcome page background |
| 312 | COMPUTER 300, 12 | 25×17 | new-mail flag in the park view; also one of the two email-list icons |
| 313 | COMPUTER 300, 13 | 28×18 | the other email-list icon (read/unread pairing not studied) (corrected 2026-11-30, cross-check with R8: 312 marks an unread message that asks Yes/No, 313 is the tick in the Read column of a read message; `events.md` §4.2) |
| 337–343 | COMPUTER 300, 37–43 | ~50×26 | PDA tab highlights |
| 344 | COMPUTER 300, 44 | 502×351 | hidden colour mask of the location map (hit testing only) |
| 400–408 | COMPUTER 400, 0–8 | various | highlight of the selected climate region |
| 8 | SIMPARK 8, 0 | 85×85 | scroll compass |
| 9 | SIMPARK 8, 1 | 22×23 | compass centre "eye" lit |
| 10–17 | SIMPARK 8, 2–9 | small | lit compass arrows |
| 24 | SIMPARK 24, 0 | 25×60 | card strip page arrows, inactive pair |
| 25, 26 | SIMPARK 24, 1–2 | 25×30 | card strip page up, page down |
| 30–34 | SIMPARK 24, 6–10 | 43×44 | tool buttons: net, bulldozer, microphone, park map, computer |
| 50–56 | SIMPARK 50, 0–6 | 43×44 | category buttons: trees, shrubs, grasses and flowers, mammals, birds, reptiles and amphibians, people stuff |
| 57 | SIMPARK 50, 7 | 11×15 | category "shown" indicator |
| 60–63 | SIMPARK 50, 10–13 | 28×28 | season icons: spring, summer, autumn, winter |
| 64 | SIMPARK 50, 14 | 99×35 | date and money panel |
| 70–75 | SIMPARK 70, 0–5 | 47×48 | PDA category buttons (six living categories) |
| 77 | SIMPARK 70, 7 | 47×48 | red ring drawn over the selected PDA category button (corrected 2026-11-30, cross-check with R11) |
| 80–86 | SIMPARK 70, 10–16 | 43×44 | category buttons, dimmed (category hidden) |
| 87 | SIMPARK 70, 17 | 11×15 | category "hidden" indicator |
| 2900–2906 | SIMPARK 2900, 0–6 | 45×46 | park map layer buttons, layer on |
| 2910–2916 | SIMPARK 2900, 10–16 | 45×46 | park map layer buttons, layer off |
| 3100–3102 | SIMPARK 3100, 0–2 | 53×67 | card frames: green, yellow, red (corrected 2026-11-30, cross-check with R12: were "green, cyan, blue", a palette byte-order misreading) |
| 8000 + *object ID* | SIMPARK 8003 / 8201 | 54×68 | card picture of an object (object ID: see Object IDs below) |

Other frames of COMPUTER group 300 (sizes 18×18 to 480×366) belong to the PDA's inner pages and
were not identified. (corrected 2026-11-30, cross-check with R11: all of them are identified in
`pda.md`, Sprites.)

### Object IDs

Every species and placeable object has one numeric ID, the same number throughout the
interface: card picture = sprite 8000 + ID, ambient call = sound 21000 + ID, spoken species name
(microphone) = Rizzo voice 28000 + ID, and the IDs named in the cheat words below. The game
looks objects up by this ID. That it equals the record number in the object table (type 3) is
confirmed by R4: the ID is the object-table type number. (corrected 2026-11-29, cross-check with R4) Confidence: high that it is one ID space.

### Sounds

All interface sounds are DWD entries of `SOUNDZ.SPD` type 5, addressed the same way (sound
number = group ID + entry index). Sound 20001 (group 20001, entry 0) is a loop used while
scrolling. Sound 20061 is an empty slot in the retail data. Sound 4003 is `SOUNDZ.SPD` group
4000, entry 3. Confidence for the whole table: high (each trigger was traced; the description of
what a sound *sounds like* was not checked).

| Sound | Played when |
|---|---|
| 20001 (loop) | while the compass scroll or the park-map viewport drag is held |
| 20010 | a tool or category button is clicked |
| 20011 | a park map layer button is toggled |
| 20013 | card strip page up or down |
| 20014 | a card is selected |
| 20015 | the compass eye is clicked |
| 20022 | the PDA opens or closes |
| 20023 | a plant is placed |
| 20024 | an animal is placed |
| 20025 | a people-stuff object is placed |
| 20026 | the net catches an animal |
| 20027 | the bulldozer removes something |
| 20029 | PDA tab changes |
| 20043 | Next on a launch screen |
| 20044 | Back on a launch screen |
| 20065 | placement refused (cannot afford, or the ground is wrong) |
| 20068 | a main menu choice, or a difficulty button |
| 20069 | Exit on the main menu |
| 20072 | each key typed in the name field |
| 20073 | a climate region is picked |
| 20074 | New map |
| 20084 | the new-mail flag starts flashing |
| 4003 | microphone on an object of kind 4, the CATSNDOGS cheat, and the start of the Kudzu disaster (menu or random; [`plants.md`](plants.md) section 8) (corrected 2026-11-30, cross-check with R5) |

#### Audio playback behaviour (added 2026-11-30, R15)

- **Output format and panning.** The digital mixer is opened in **22,050 Hz, 8-bit mono** (one
  channel). All audio is strictly mono: there is no stereo panning by map position or otherwise.
  (confidence: high)
- **Mixer capacity and channel slots.** The mixer supports up to **6 concurrent voices**, but
  the game routes every sound through fixed slots that never exceed 4 concurrent voices in normal
  play (5 in its legacy Windows 3.1 fallback mode):
  1. **Background music (`BACKGND.DWD`)** — one dedicated voice, memory-mapped from disk and
     played as a **seamless infinite loop** (priority slightly above normal effects so it is
     never stolen). Plays while in a park with both Sound and Background Sounds enabled.
  2. **Fire loop (sound 2005)** — one dedicated voice, preloaded in memory and played as a
     **seamless infinite loop** while any Fire (190–192) exists in the park and both Sound and
     Background Sounds are enabled (turning Background Sounds off stops the fire loop as well as
     the music).
  3. **Standard effects slot** — a single 32,768-byte buffer used for almost all UI clicks, tool
     actions, placement/removal sounds, launch-screen sounds, Field Guide calls, Name That Song,
     and ambient species calls.
     - If the sound's resource size is **at most 32,768 bytes**, starting it **immediately stops
       and replaces** whatever was playing in this slot (including restarting the same sound).
       Two short sound effects never overlap.
     - If the sound's resource size is **greater than 32,768 bytes**, it does not touch the
       short-effects slot; instead it spills into the streaming slot if that slot is idle and no
       voice sequence is active, and is **silently dropped** if the streaming slot is busy.
  4. **Streaming / speech slot** — a single double-buffered 32,768-byte streaming slot used for
     Rizzo voice lines, microphone voice reports and visitor remarks, animated-structure sounds,
     and >32,768-byte effects overflowing from the standard slot.
     - Starting a standalone sound here **stops and replaces** any standalone sound already
       playing in this slot (restarting it if it is the same clip).
     - While a **multi-clip voice sequence** (such as a microphone report or Rizzo sequence) is
       in progress, non-sequence requests for the streaming slot (including overflowing effects)
       are **silently dropped** until the sequence finishes.
  - Because the four slots are independent, background music, the fire loop, one short sound
    effect, and one speech/long clip **do** play concurrently.
  - *Legacy fallback mode:* on Windows 3.1 (Win32s), `BACKGND.DWD` is not played; instead, two
    additional 64 KB ambient-snatch slots trigger short clips from sounds 2000–2004 every 0, 1.7,
    3.4 or 5.1 s (filling slot 1, then slot 2 if slot 1 is busy, otherwise stopping and replacing
    slot 1).
  (confidence: high)
- **Relative volumes.** Every voice — `BACKGND.DWD`, the fire loop (2005), short effects, and
  streaming/speech clips — is played at the **same full default mixer gain (100%)**, with no
  dynamic volume changes or ducking. Any loudness balance between music, fire, voice, and effects
  comes solely from the PCM amplitudes recorded in the audio data. (Quirk: the short-effect
  player computes half-volume and a random left/right channel cut for the legacy Windows 3.1
  ambient slots, but omits the mixer's volume-override flags and runs the mixer in mono, so the
  mixer ignores those fields and plays them at 100% mono as well.) (confidence: high)

### Text

All interface strings are embedded in the executable (visible text, quoted below). INI keys
read by the interface: `[smacker] path` (video folder), `[TUTORIAL] path` (tutorial program).
Confidence: high.

### Executable resources

- Menu bar (resource 1000), shown only while the pointer is at the top edge (see Menu bar).
- Cursors: group cursors 30, 31, 32, 50–57, each a 32×32 monochrome cursor, hotspot bottom-left
  (0,31) except 57 (centre, 15,15).

| Cursor | Picture | Used for |
|---|---|---|
| 30 | butterfly net | Net tool |
| 31 | bulldozer | Bulldozer tool |
| 32 | microphone | Microphone tool |
| 50, 51, 52 | shovel | Trees, Shrubs, Grasses and Flowers |
| 53, 54, 55 | paw prints | Mammals, Birds, Reptiles and Amphibians |
| 56 | shovel | People Stuff |
| 57 | "no" sign (circle with bar) | no use found (low) |
| none | system arrow | no tool selected, menus, launch screens |
| none | system hourglass | while loading or opening videos |

The cursor number always equals the active tool's button number. Confidence: high.

### Fonts

Text is drawn with Windows fonts. Heights are em heights in pixels (Windows "character
height": the cell height minus internal leading), not cell heights:

| Font | Face, weight, height | Used by |
|---|---|---|
| A | Arial, semibold (600), 12 | date and money |
| B | Arial, regular, 12 (corrected 2026-11-30, cross-check with R12: was 16) | tooltips |
| C | Arial, regular, 24 | name field, "New map" |
| D | Arial, black (900), 24 | main menu labels |
| E | Arial, bold, 16 | Easy/Medium/Hard, climate region name |
| F | Arial, bold, 24 | screen titles |

Further fonts exist (Arial bold 14 and 22, Arial black 16, Times New Roman 12/16/24 regular and
600/900) for the PDA and printing. Confidence: high.

### Colours

Palette indices (RGB from the master palette, `SIMPARK.SPD` type 4 ID 0, which is stored blue,
green, red; values corrected from an RGB reading by the coordinator on 2026-11-29, checked
against the data):

| Index | Colour | Use |
|---|---|---|
| 151 | #FFFF8F light yellow | launch screen text |
| 56 | #7B0707 dark red | launch text under the mouse, selected difficulty |
| 173 | #836700 dark gold | "Choose a Park Location" |
| 18 | #43CBD3 turquoise | name field background |
| 110 | #FFFFBB pale yellow | date and money text |
| 93 | #E7E3C3 pale beige | park map panel fill |
| 98, 101 | #775343, #2B1B13 (browns) | park map panel inner and outer border lines |
| 144 | #FF3300 red-orange | temperature gauge fill on the climate screens (added 2026-11-30, R15) |
| 210 | #377FAF blue | rainfall gauge fill on the climate screens (added 2026-11-30, R15) |
| 245 | #1F6B97 blue | background of the map preview on the map choice screen |
| 253 | #FF00FF | selected-card outline, park map viewport rectangle |
| 0 | (black on screen; magenta in the file) | text shadow, tooltip text, name text |
| 255 | (white on screen; green in the file) | tooltip background |

Indices 0 and 255 are Windows' reserved colours; the game relies on the system showing them as
black and white. Confidence: medium (check on screen).

## Behaviour

### Text labels

A launch-screen label is a rectangle with a text, a font, a normal and a highlight colour and
an alignment: vertically centred or top or bottom, horizontally centred or left or right. Top,
bottom, left and right alignment keep a 2-pixel inset from the edge; centring has no inset
(corrected 2026-11-30, cross-check with R12: was "all with a 2-pixel inset"). Text is drawn
twice: once in index 0 one pixel up and left (shadow), then in its colour. Labels that are "hot"
switch to the highlight colour while the pointer is over them and back when it leaves.
Clicking anywhere in a label's rectangle activates it. Confidence: high.

**Single-line and multi-line labels** (corrected 2026-11-30, cross-check with R12). A label is
either single-line or multi-line, fixed when the screen is built. In a multi-line label a "|"
starts a new line, and the text is also word-wrapped to the rectangle's width. Each line is
aligned horizontally on its own, and the lines follow one another downwards, one line height
apart. The three main-menu labels "Start a|New Park", "Play a|Saved Park" and "Tutorial" are
multi-line; "Tutorial" simply has one line. Every other launch label, Exit included, is
single-line. (confidence: high for which labels; medium-high for the word wrap, which no
shipped label needs)

**Alignment rule** (added 2026-11-30, cross-check with R12). Write *w* for the text's measured
width and *h* for its height. For a single-line label *h* is the font's cell height. For a
multi-line label it is the number of lines times the line height, so the whole block is
placed. Then:
- top-aligned *y* = top + 2; bottom-aligned *y* = bottom − *h* − 2; vertically centred
  *y* = top + ⌊(bottom − top − *h*)/2⌋;
- left-aligned *x* = left + 2; right-aligned *x* = right − *w* − 2; centred
  *x* = left + ⌊(right − left − *w*)/2⌋, with *w* taken per line in a multi-line label.

The launch labels' alignments:

| Label(s) | Horizontal | Vertical |
|---|---|---|
| Start a / New Park, Play a / Saved Park, Tutorial (multi-line), Exit (single-line) | centred | centred |
| What is your name?, How hard do you want your game to be?, Easy, Medium, Hard | centred | centred |
| Choose a Park Location | centred | centred |
| Choose a Park Map | centred | **top** |
| New map | **right** | **top** |

The colour for every label on a screen is set when the screen is built: 151 with highlight 56
on the main menu, name and map-choice screens, 173 on the location screen.

### Tooltips

When the pointer enters a control that has a caption, a tooltip appears at once (no delay): the
caption in font B (Arial regular, 12 px em), black on white. It disappears when the pointer
moves to another control and whenever a tool, card or PDA tab is chosen.

Box and placement, with *w* × *h* the caption's extent:
- The box is (*w* + 4) × (*h* + 4). Its left edge is *cx* − ⌊*w*/2⌋ − 2, where
  *cx* = ⌊(control left + control right)/2⌋.
- Its top is the control's bottom + 5. The **only** controls that put it above instead
  (control top − 19) are the Identa-Species answer buttons (sprite 319, `pda.md`). Every other
  control, cards included, uses below.
- Clamping, in pixels with exclusive right and bottom edges:
  - The left edge is at least 0. If the box would reach the screen width *W*
    (left + *w* + 4 ≥ *W*), the left edge becomes *W* − *w* − 5. The box's last column is then
    *W* − 2, leaving **one** free pixel column at the right edge.
  - Vertically the same: the top is at least 0, and top = *H* − *h* − 5 when the box would
    reach the bottom.
  - So the card tooltips, whose controls end at y = 480, are pulled up to end one pixel above
    the bottom edge.

Confidence: high. (corrected 2026-11-30, cross-check with R12: was font 16, "right edge at most
screen width − 5", and "a few controls" placing it above)

### Start-up sequence

States run in order, one step per frame:

| Step | Shows | Ends when | Skip |
|---|---|---|---|
| 1 | Sprite 1, the Maxis Kids logo, full screen | 2,000 ms elapsed, or a key was typed | any key |
| 2 | `INTRO.SMK`, 640×480, centred in the window (hourglass while the file opens) | video ends | not played at all if a key was typed during step 1; a key typed during playback stops it |
| 3 | Sprite 2, the SimPark title, with the hourglass, while the game builds its simulation data | loading done | none |
| 4 | `BOSS.SMK`, 640×480, centred | video ends | a key typed during playback stops it |
| 5 | Main menu | | |

Only typed keys skip; mouse clicks do not. Videos are read from `[smacker] path`; the screen is
cleared to black between steps. Video playback keeps processing window messages, so closing
the window during a video still works. Confidence: high.

In this copy `INTRO.SMK` and `BOSS.SMK` are 864-byte blanks: the game opens them and plays
whatever frames they have (effectively nothing), then moves on. The content of the real videos
is unknown here; by name, `BOSS.SMK` is a second intro (perhaps the park boss), played after
loading.

**Command line.** If the game is started with a file name argument (quoted or not), it skips
the whole sequence: it shows the title image with the hourglass, loads that park and goes
straight into the park view; if loading fails it goes to the main menu. Confidence: high.

### Sound system around the menus

Entering the main menu shuts the sound system down completely (so the tutorial program can use
the sound card); it is started again when the player leaves the main menu for the name screen
or when a game starts. As a result, the main menu is silent, including its own click sounds.
Confidence: medium-high (observe).

### Main menu

Background sprite 92. Four hot labels in font D, colour 151, highlight 56, centred in their
rectangles (two-line labels split at "|"):

| Label | Rectangle | Action |
|---|---|---|
| Start a / New Park | (100,110)–(320,260) | sets the new-game defaults (name "Ranger ", difficulty Easy, location Semi-Arid, map size 128×128) and opens the name screen |
| Play a / Saved Park | (365,140)–(535,280) | opens a standard Windows open-file dialog titled "Load a Saved Park", filters "Saved Parks (*.prk)" and "All Files", default extension `prk`; if a file is chosen and loads, the game starts in the park view; on cancel it stays on the menu |
| Tutorial | (170,300)–(315,380) | runs the program named by `[TUTORIAL] path`; if the key is empty or the program can't be found, a warning box: "Cannot launch the tutorial (%s). Check the ini file."; if it starts, SimPark minimises itself, waits 10 seconds, then restores itself and stays on the menu |
| Exit | (365,315)–(500,380) | quits immediately, no confirmation |

Each plays sound 20068 (Exit 20069), inaudible here because of the sound shutdown above.
Confidence: high.

### Name and difficulty screen

Background sprite 94. Text colour 151; selected difficulty colour 56.

| Control | Rectangle | Details |
|---|---|---|
| "What is your name?" | (85,85)–(555,120) | font F, centred, not clickable |
| Name field | (129,126)–(510,153) | yellow (18) background, font C, black, centred; shows the name followed by "_" |
| "How hard do you want your game to be?" | (85,175)–(555,205) | font F, centred |
| Easy | (160,240)–(270,290) | font E, centred |
| Medium | (270,240)–(380,290) | font E |
| Hard | (380,240)–(476,290) | font E |
| Back | (84,365)–(148,388) | tooltip "Back"; the arrow is part of the background |
| Next | (470,360)–(560,410) | tooltip "Next"; the curved arrow in the background |

Confidence for this section: high.

- Typing: every typed character plays sound 20072. Backspace deletes the last character (the
  name may become empty). Printable characters (letters, digits, space, punctuation) are
  appended while the name is shorter than 16 characters; others are ignored. Enter does nothing.
  The name starts as "Ranger " (or the previous name when coming back). Confidence: high.
- (corrected 2026-11-30, cross-check with R12) **Every** character message reaching the name
  field plays 20072 first, before it is looked at: Backspace, Enter, characters refused
  because the name is full, and unprintable ones all play it. Backspace removes the last
  character, and so does the character 255 (ÿ), which is treated as Backspace. Enter changes
  nothing.
- Easy/Medium/Hard: click plays 20068 and makes that one dark red (56; corrected 2026-11-30, cross-check with R12: was "dark blue"), the others back to
  151. Difficulty starts at the previous choice, Easy for a new game. Labels are not hover-hot.
- Next: plays 20043, stores name and difficulty, goes to the location screen.
- Back: plays 20044, returns to the main menu.

### Park location screen

Background sprite 96. Title "Choose a Park Location" at (85,70)–(565,105), font F, colour 173,
centred. Back (84,365)–(148,388) and Next (470,360)–(560,410) as on the name screen; Next
(20043) stores the region and goes to the map choice screen, Back (20044) returns to the name
screen.

The climate map control starts at (70,65). Clicking it looks up the pixel under the pointer in
the hidden mask sprite 344 (placed at the control origin); if that pixel's colour index is one
of the region keys below, sound 20073 plays and the region is selected. Selecting a region:

- draws the region's highlight sprite (400 + region) over the map (its hotspot positions it),
- places the region name (font E, black, centred on the point) at the anchor below,
- updates the climate gauge panel at (495,180)–(573,284): hard-coded layout and scaling, shared
  with the PDA's Change Park Location screen (where it sits at (494,174)–(572,278), offset
  (+425, +115)–(+503, +219) from the climate map origin). Let (*L*, *T*)–(*R*, *B*) be the panel
  rectangle (width 78, height 104) and *m* = ⌊(*L* + *R*)/2⌋ its horizontal midpoint (534 on the
  location screen, 533 in the PDA):
  - **Tubes:** rain tube sprite 88 (22×74) at (*m* − 24, *T* + 18)–(*m* − 2, *T* + 92), i.e.
    (510,198)–(532,272) on the location screen; temperature tube sprite 89 (15×74) at
    (*m* + 2, *T* + 18)–(*m* + 17, *T* + 92), i.e. (536,198)–(551,272).
  - **Inner fill area:** inset 4 px on all four sides of each tube, so inner top
    *y*<sub>top</sub> = *T* + 22 (202 on the location screen), exclusive inner bottom
    *y*<sub>bot</sub> = *T* + 88 (268, last lit row 267), and inner height *H*<sub>in</sub> = 66 px.
  - **Rain fill (palette index 210):** maps 0 to 60 in/yr linearly across the 66 px inner height
    using the region's annual rainfall *r* (`clock-and-money.md` Constants):
    *y*<sub>rain</sub> = *y*<sub>bot</sub> − trunc(66 · *r* / 60), filling
    (*m* − 20, *y*<sub>rain</sub>)–(*m* − 6, *y*<sub>bot</sub>) (14 px wide, columns 514–527 on
    the location screen).
  - **Temperature fill (palette index 144):** maps −30 °F to +100 °F (span 130 °F; stored values
    20 to 150 in °F + 50 units) linearly across the 66 px inner height using the region's yearly
    low *t*<sub>lo</sub> and high *t*<sub>hi</sub> in °F (i.e. *L* − 50 and *H* − 50 from
    `clock-and-money.md`):
    *y*<sub>lo</sub> = *y*<sub>bot</sub> − trunc(66 · (*t*<sub>lo</sub> + 30) / 130) and
    *y*<sub>hi</sub> = *y*<sub>bot</sub> − trunc(66 · (*t*<sub>hi</sub> + 30) / 130) (so 0 °F lands
    at *y* = 268 − trunc(66 · 30 / 130) = 253 on the location screen), filling
    (*m* + 6, *y*<sub>hi</sub>)–(*m* + 13, *y*<sub>lo</sub>) (7 px wide, columns 540–546).
  - **Labels:** all drawn in font B (Arial regular, 12 px em), colour 0 (black), no shadow, with
    the standard 2 px edge inset: `"Rain"` in (*L*, *T*)–(*m* − 2, *T* + 16) right/top;
    `"in/yr"` in (*L*, *T* + 94)–(*m* − 2, *T* + 112) right/top; `"Temp"` in
    (*m* + 2, *T*)–(*R*, *T* + 16) left/top; `"°F"` in (*m* + 2, *T* + 94)–(*R*, *T* + 112)
    left/top. The numeric readouts are drawn beside the bars: rainfall *r* in
    (*m* − 46, *y*<sub>rain</sub> − 4)–(*m* − 26, *y*<sub>rain</sub> + 4) right/v-centred;
    *t*<sub>hi</sub> in (*m* + 19, *y*<sub>hi</sub> − 4)–(*m* + 39, *y*<sub>hi</sub> + 4)
    left/v-centred; *t*<sub>lo</sub> in (*m* + 19, *y*<sub>lo</sub> − 4)–(*m* + 39,
    *y*<sub>lo</sub> + 4) left/v-centred. `"Hi"` and `"Lo"` strings exist in the executable's
    text table but are **not** drawn (corrected 2026-11-30, cross-check with R15).

| Region | Name | Mask colour index | Label anchor |
|---|---|---|---|
| 0 | Tropical | 42 | (450,375) |
| 1 | Subtropical | 32 | (380,275) |
| 2 | Maritime | 218 | (140,125) |
| 3 | Continental Warm | 37 | (380,205) |
| 4 | Continental Cool | 124 | (400,155) |
| 5 | Semi-Arid | 46 | (270,265) |
| 6 | Arid | 133 | (210,295) |
| 7 | Mountain | 41 | (180,135) |
| 8 | Mediterranean | 156 | (170,255) |

Default region for a new game: 5, Semi-Arid; otherwise the previous choice. Confidence: high
for the mechanism, table, and gauge layout/formulas (corrected 2026-11-30, cross-check with R15).

### Park map choice screen

Confidence for this section: high (layout, actions, sounds); terrain generation itself is not
covered here.

Background sprite 98. Entering this screen creates the park (128×128 tiles, with the chosen
region, name and difficulty) and generates its terrain.

| Control | Rectangle | Details |
|---|---|---|
| "Choose a Park Map" | (85,74)–(565,100) | font F, colour 151, centred horizontally, top-aligned |
| Map preview | (120,110)–(376,366) | 256×256 overview of the generated terrain on colour 245; not clickable |
| New map | (415,230)–(560,270) | hot label, font C, colour 151, highlight 56, right-aligned and **top-aligned** (text at y 232, ending at x 558; added 2026-11-30, cross-check with R12); on the small rock |
| Back | (84,366)–(148,389) | draws sprite 99 (back arrow), tooltip "Back" |
| Start Game | (470,360)–(560,410) | the target in the background, tooltip "Start Game" |

- New map: sound 20074, regenerates the terrain and redraws the preview.
- Back: 20044, location screen. Start Game: 20043, starts the game in the park view.

### Park view layout

The park view fills the window with the isometric view (see the renderer spec); the controls sit
on top:

| Control | Rectangle | Notes |
|---|---|---|
| Date and money panel | (8,8)–(107,43) | sprite 64; not clickable |
| Season icon | (11,11), 28×28 | sprites 60–63 |
| Compass | (547,8)–(632,93) | sprite 8 |
| Tool column | (587,126)–(630,354) | five 43×44 buttons, 2 px apart, at y = 126, 172, 218, 264, 310 |
| Category column | (0,80)–(54,400) | seven rows 46 px apart |
| Card strip | bottom, (30,412)–(63 + 54·*n*, 480), *n* = cards on the current page (at most 10, so at most 603) | only while a category is chosen |
| New-mail flag | (10,450), 25×17 | sprite 312; only while flashing |
| Menu strip | (0,0)–(640,10) | invisible hover zone |

The tool column is right-aligned 10 px from the right edge and centred vertically; the category
column is at x = 0, centred vertically; the compass is 8 px from the top and right edges.
Confidence: high (for a 640×480 window).

### Tool buttons (right column)

| Sprite / cursor | Tooltip | Click |
|---|---|---|
| 30 | Net | tool Net |
| 31 | Bulldozer | tool Bulldozer |
| 32 | Microphone | tool Microphone |
| 33 | Park Map | opens the park map |
| 34 | Computer | opens the PDA |

Net, Bulldozer, Microphone and Park Map play 20010; Computer plays 20022. Each closes the card
strip. Selecting a tool sets the cursor; there is no visual "selected" state on the button.
Clicking the same tool again keeps it selected. Confidence: high. (added 2026-11-30,
cross-check with R12) **Park Map and Computer drop the active tool**: they set "no tool"
(arrow cursor) as well as closing the strip, so after the map or the PDA closes no tool is
active and no strip is open. Seen in the running game after closing the PDA.

### Category column (left)

Seven rows, row *i* (0–6) at y = 80 + 46·*i*:

| Part | Rectangle in the row | Sprite |
|---|---|---|
| Show/hide toggle | (0, y+14)–(11, y+29) | 57 shown, 87 hidden; tooltip "Hide" when shown, "Show" when hidden |
| Category button | (11, y)–(54, y+43) | 50+*i* when shown, 80+*i* when hidden; tooltip Trees, Shrubs, Grasses and Flowers, Mammals, Birds, Reptiles and Amphibians, People Stuff |

Category bits: Trees 1, Shrubs 2, Grasses 4, People Stuff 8, Mammals 16, Birds 32, Reptiles 64.
The view's visibility filter holds one bit per category; all seven are shown at the start.

- Toggle: flips that category's visibility in the park view (objects of hidden categories are
  not drawn), swaps the toggle and button images. No sound.
- Category button: plays 20010. If it is already the active tool, the tool is dropped (no tool,
  arrow cursor) and the card strip closes. Otherwise the category is made visible (if hidden),
  it becomes the active tool (cursor 50–56) and the card strip opens for it.

Confidence: high.

### Card strip

Opens at the bottom when a category tool is chosen.

- Holds the objects of that category that are available to the player, up to 32 (32 slots;
  the game does not check the limit, and no category has more than 29 available objects).
  Availability is a run-time flag, not a field of the object record: set at load for objects
  that have a card picture (8000 + ID), later changed by the ranger class (Rizzo Award, Ranger
  Award, Merry-Go-Round) and the MERRYMERRY cheat (`objects.md`). Plant and animal lists are
  sorted by name (byte order); People Stuff keeps table order. (corrected 2026-11-29, cross-check with R4)
  (corrected 2026-11-30, cross-check with R12) The sort leaves out the category's **last**
  available type in table order, which stays at the end: Trees end with Sycamore, Grasses and
  Flowers with Violet, Reptiles and Amphibians with Snapping Turtle (`objects.md` "Sort quirk").
- Shows 10 cards per page (one less than the number of 54-pixel slots that fit across the
  window). Cards are 54×68, the first at x = 63, then every 54 px, from y = 412 to 480. The strip
  is only as wide as its cards.
- Each card draws the object's picture (sprite 8000 + object ID) and a frame on top: 3100
  (green), 3101 (yellow) or 3102 (red) (colour names corrected 2026-11-30, cross-check with R12), chosen by the object's climate suitability rating
  (8 good, 16 fair, anything else, i.e. 32, poor; `objects.md`). The rating is computed when
  the park's climate is set, not stored in the record; People Stuff is always rated 8, so its
  frames are green. (corrected 2026-11-29, cross-check with R4)
- The selected card gets a 2-pixel outline in colour 253.
- Tooltip: "*name* ($*cost*)" with the object's name and price from the object table. Shows
  $0 while the object has free placements left.
- Page arrows at x 30–55: the inactive pair (sprite 24) at (30,416)–(55,476) whenever there is
  at least one card; page up (sprite 25) at (30,416)–(55,446) when not on the first page; page
  down (sprite 26) at (30,446)–(55,476) when not on the last page. Up/down play 20013.
- Clicking a card plays 20014 and selects it.
- The selected card and the current page are remembered per category for the session.

Confidence: high (layout, paging, sorting and the frame rule).

### Compass (scrolling and the eye)

Centre (589,50). A press only reaches the compass when it lands inside its 85×85 image
rectangle; presses elsewhere go to the park view as usual. Within the image, the distance *d*
from the centre decides the zone: *d* < 12 is the eye, everything else is the arrow ring (the
ring test is *d* < 84, which covers the whole square including its corners, about 60 px from the
centre). During a held scroll the pointer may leave the image: while 12 ≤ *d* < 84 it keeps
steering; at *d* < 12 or *d* ≥ 84 scrolling pauses (no lit arrow) until the pointer comes back
into range.

- Eye (click): plays 20015 and toggles "hide panels": hides and disables the tool column and
  the category column and closes the card strip, drops the active tool. Clicking again brings
  them back. The lit-eye sprite 9 is drawn over the compass centre while the panels are hidden
  and removed when they come back. Confidence: high for the toggle, medium for which state shows
  sprite 9.
- Arrow ring (press and hold): starts the scroll loop sound 20001 and captures the mouse. While
  held, the direction is the sector of the pointer around the centre, re-evaluated on every
  move; the matching lit arrow is drawn over the compass. Moving the pointer back into the
  centre stops scrolling until it leaves again. Releasing the button stops scrolling and the
  sound and removes the lit arrow.

| Sector (angle from the right, counter-clockwise, screen up = 90°) | Arrow sprite | View origin step (tile x, tile y) |
|---|---|---|
| −22° to 22° (right) | 16 | (+1, −1) |
| 22° to 68° | 17 | (0, −1) |
| 68° to 112° (up) | 10 | (−1, −1) |
| 112° to 158° | 11 | (−1, 0) |
| 158° to 202° (left) | 12 | (−1, +1) |
| 202° to 248° | 13 | (0, +1) |
| 248° to 292° (down) | 14 | (+1, +1) |
| 292° to 338° | 15 | (+1, 0) |

The sector boundaries are the lines *dy* = ±0.4·*dx* and *dy* = ±2.5·*dx* (screen
coordinates). One step is taken every 100 ms while held (corrected 2026-11-30, cross-check with
R12: the 100 ms is a minimum checked once per 125 ms frame, and each step re-arms from the
time it was taken, so the rate is one step per frame, **8 per second**. The first step comes
on the first frame after the press, 0–125 ms later; see `park-rendering.md` §11). The origin stays within
−12 ≤ *x* ≤ *W* − 9 and −2 ≤ *y* ≤ *H* + 1 for a *W*×*H*-tile park; a step that would leave that
range is not taken. While scrolling, the game asks for cursor number 20, which does not exist,
so the cursor stays as it was. Confidence: high.

### Date and money

Panel sprite 64 at (8,8). Inside:

- Season icon at (11,11): the game clock counts 48 steps a year (4 per month, January first).
  With *k* = step mod 48: winter (63) for *k* < 10, otherwise season (*k* − 10) div 12: 0 spring
  (60), 1 summer (61), 2 autumn (62), 3 winter (63). So winter covers January, February, the
  first half of March and the second half of December.
- Two right-aligned, vertically centred lines in font A, colour 110, between the icon's right
  edge and the panel's right edge − 2: the upper half shows the date, the lower the money.
- Date: three-letter month (Jan … Dec, month = *k* div 4) and the year as " '" plus two digits,
  year = step div 48, starting at 00. A new park starts at step 17, so the first date shown is
  "May '00".
- Money: "$", a "-" if negative, then the amount with commas every three digits ("$-1,250").
- Redrawn when the money or the step changes.

Confidence: high.

Exact boxes (added 2026-11-30, cross-check with R12; confirms the above): the date label is
(39,10)–(105,25) and the money label (39,25)–(105,41), right/bottom exclusive. Left = the season
icon's right edge (11 + 28), right = panel right − 2, and the split is the panel's middle row,
⌊(8 + 43)/2⌋ = 25. Both are font A, Arial **semibold (600) at 12 px** em, colour 110, drawn once
(no shadow) on the panel. Each line is **right-aligned**: it starts at *x* = 105 − 2 − *w*, *w*
being the string's measured advance width, so the advance box ends at x = 103. It is
**vertically centred**: *y* = top + ⌊(box height − *h*)/2⌋, *h* the font's cell height. Where
the ink ends depends on the last glyph's right side bearing in the font actually used, so the
last lit column is a pixel or a few before 103. O1/2C measured 98 for "May '00" and 101 for
"Jul '01". In this task's run under Wine, "Nov '00" ended at 99 and "$15,000" at 100, with
the date ink in rows 11–20 and the money in rows 26–38. A port using its own font should
right-align the advance width to x = 103, not the ink. (confidence: high for the boxes and
the alignment rule)

### Ambient calls

Every 10 seconds the park view tries up to 20 times to pick a species at random (uniformly among
all species IDs). The first pick that is marked as having a call (a flag in its object record; corrected 2026-11-30, cross-check with R12: a run-time flag set at load when sound 21000 + ID exists, not a record field)
and has at least one individual in the park plays sound 21000 + its ID from `SOUNDZ.SPD`
(group 21102, so only IDs 102–156 can sound, and only those whose slot is filled). If none of the
20 picks qualifies, nothing plays. Confidence: high.

### New-mail flag

Every 5 seconds the park view checks the number of email messages. If it grew, the flag (sprite
312 at (10,450)) plays 20084 and flashes: visible and hidden alternately every 500 ms, 16
changes in all, then it disappears. It is not clickable. Confidence: high.

### Cursor modes and clicking in the view

The first click in the view captures the mouse until release. The tile under the pointer is
found from the view origin and the pointer with the isometric tile size (80 px across, 42 px
down per tile step; exact conversion belongs to the renderer spec).

| Mode | Click | Dragging with the button held |
|---|---|---|
| none (arrow) | nothing | nothing |
| Net (30) | picks the animal under the pointer (only mammals, birds, reptiles count); if there is one, plays 20026 and removes it from the park. Free. | repeats on every move |
| Bulldozer (31) | picks a plant or people-stuff object under the pointer, else whatever is on the tile; objects of kind 2 or 3 are refused silently; otherwise plays 20027 and removes it. With nothing on the tile, it dries the tile one level (deep water → shallow, shallow → land; `objects.md`) and plays 20027 if that worked; bare land: nothing. (corrected 2026-11-29, cross-check with R4) Free. | repeats on every move |
| Microphone (32) | picks any object under the pointer and plays 20010, then: a visitor (an object whose seven category bits are all zero; visitors are the only such objects, corrected 2026-11-30, cross-check with R7) plays a random voice line from one of four `RIZZO.SPD` type 5 sound groups, 1000 (36 lines), 1100 (16), 1200 (13) or 1300 (9), the group being the visitor's colour-set number mod 4 (`visitors.md` section 9); an object of kind 4 plays 4003; a plant or animal "speaks" (see Microphone on plants and animals) | no repeat |
| Trees, Shrubs, Grasses (50–52) | places the selected card's object on the tile (rules below) | repeats on each new tile |
| Mammals, Birds, Reptiles (53–55) | places the selected animal on the tile | no repeat |
| People Stuff (56) | places the selected object (rules below); a footprint highlight follows the pointer | repeats on each new tile |

Microphone on plants and animals: only for objects whose report type is available to the
player; a water form (Mallard (water) etc.) reports as its land form, using the land form's
name and records (corrected 2026-11-30, cross-check with R6). The game
queues a short spoken report and plays it in order:
1. the species name: Rizzo voice clip 28000 + object ID (`RIZZO.SPD` type 10, group 28003);
2. if the individual's condition is at least 60% of its maximum, one or two "content" lines
   (Rizzo voice group 2900). For animals the line depends on how many different food species
   it has in the park (none below four), not on how many of its own kind are around. For types
   rated good for the climate (suitability 8) with no water unhappiness (corrected 2026-11-30,
   cross-check with R10; always true for animals), and only with six
   or more food species, a random extra line follows (corrected 2026-11-30, cross-check with
   R6; exact rules in `animals.md` §15);
3. otherwise lines naming each problem (in this order: water, disturbance, climate, predation,
   food; corrected 2026-11-30, cross-check with R10; never
   age) that accounts for more than 20% of its species' recent unhappiness. Climate is named
   whenever it is nonzero. There is a random choice among 1–4 variants per problem (group
   3000; corrected 2026-11-30, cross-check with R6).
Most lines exist in two voice variants (adjacent clip numbers); which variant an individual uses
is fixed per individual but effectively arbitrary. Clips 3015, 3018 and 3023 have a single
voice. Confidence: high for the structure and line selection, which are now in `animals.md`
§15; low for what the clips say (R10) (corrected 2026-11-30, cross-check with R6).

Placement of plants and animals:
1. Cost = the object's price, or 0 while it has free placements left (then one is used).
2. If cost > money: sound 20065, nothing placed.
3. The tile's terrain must suit the object (terrain mask in the object record) and must not be a
   forbidden combination (land inside a structure's footprint). There is no "habitat" rule
   letting animals onto unsuitable terrain because of a plant; the only exception is that
   the four species with a water form (Mallard Duck, Loon, Swan, Snapping Turtle) are placed
   as their water form on water (`objects.md`). Otherwise 20065. Three refused clicks in a
   row on land tiles with the same complete tile state (level, moist, developed, shoreline
   markers; any species) set a flag that the hint system reads (R10). (corrected 2026-11-29, cross-check with R4)
4. On success the object is created, money goes down by the cost, the cost is added to the
   year's spending on plants (20023) or animals (20024).

People Stuff: the Water item (ID 175, the only object of kind 7) deepens the tile one level
(land → shallow → deep) and plays 20027; paths are kind 1 and are placed like the others
(corrected 2026-11-29, cross-check with R4); others
need a square footprint of *s*×*s* tiles (*s* from the object record, at least 1): the square
whose largest tile *x* and largest tile *y* are the pointer tile's. All its tiles must suit the
object and be empty; the object is then created at (pointer *x* − *s* + 1, pointer *y*).
Success plays 20025 and adds the cost to people-stuff spending. Confidence: medium (rules here are interface-level; R4 owns the details).

### Park map

Opened from the Park Map button. Shows the park view behind a framed panel:

- Map area: a square of side ⅔ × min(window width, height) = 320 for 640×480, at (160,55); the
  overview bitmap (2*W*×2*H* pixels for a *W*×*H* park, so 256×256) is scaled into it by
  nearest neighbour: destination pixel (*u*, *v*) shows source pixel (⌊*u*·2*W*/320⌋,
  ⌊*v*·2*H*/320⌋), no smoothing, every pixel copied (no transparency). For 256→320 every fourth
  source pixel, starting with the first, appears twice. Panel frame 5 px around it,
  (155,50)–(485,431), filled with colour 93, with two border lines (98 inside, 101 outside).
- The main view's visible area is drawn as a rectangle in colour 253.
- Seven layer buttons in a row below the map at y = 380, x = 162 + 45·*i*, 45×46: sprites
  2900–2906 when the layer is on, 2910–2916 when off; tooltips "Trees on/off" … "People Stuff
  on/off" (same category order and bits as the left column). Clicking toggles that layer on the
  map, plays 20011 and redraws.
- Pressing anywhere on the panel other than a layer button starts a drag: the mouse is
  captured and loop sound 20001 plays. While dragging, whenever the pointer is inside the
  diamond-shaped map (|*dx*| + |*dy*| < 160 from the map centre, i.e. half the map side), the
  viewport rectangle is moved so its centre is at the pointer and the view origin is recomputed
  from the rectangle's top-left; outside the diamond the rectangle stays put. Releasing stops it.
  There is no clamp: the origin is whatever the conversion below gives, so the rectangle can
  hang partly off the map.
- Conversion from the rectangle's top-left (*r*ₓ, *r*ᵧ) to the view origin, with *W*×*H* the
  park size, *S* = 320 the map side and (160,55) the map's top-left:
  - *p* = ⌊(*r*ₓ − 160)·2*W*/*S*⌋, *q* = ⌊(*r*ᵧ − 55)·2*H*/*S*⌋ (overview-bitmap pixels);
  - *D* = √(*W*² + *H*²);
  - *A* = (*q*/(2*H*) + ½)·*W* + *p*∖2 − *W*, *B* = (*p*/(2*W*) − ½)·*H* + *q*∖2, where *n*∖2 is
    integer halving toward zero;
  - *C* = (½ − *q*/(2*H*))·*W* + *p*∖2 − *W*, *E* = (½ − *p*/(2*W*))·*H* + *q*∖2;
  - origin *x* = trunc(*W*/*D* · √(*A*² + *B*²)), origin *y* = trunc(*H*/*D* · √(*C*² + *E*²));
  - then origin *x* is negated if (1 − *p*/*W*)·*H* > *q*, and origin *y* is negated if
    (*p*/*W* − 1)·*H* > *q*.
  Confidence: medium (read as written; worth checking numerically against the original).
- Clicking anywhere outside the panel closes the map; the park view returns at the new
  position, with the map's layer choice as its visibility filter.
- While animal layers are on, the map refreshes as animals move.

Confidence: high (layout), medium (that the layer choice carries back to the view without
updating the left column's images: a possible quirk). (corrected 2026-11-30, cross-check with
R12: there is no quirk. When the map closes it writes its origin and layer choice into the park
view. When the park view is back on top it applies its layer mask to the left column, swapping
the lights and button images of every changed category, and redraws. O2 and this task both saw
the column follow the map. Confidence: high.)

### Menu bar

While the pointer is inside the top 10 pixels of an in-game screen (park view, park map, PDA)
the Windows menu bar from resource 1000 appears and the cursor becomes the arrow; it disappears
when the pointer leaves. Menus:

| Menu | Item | Behaviour |
|---|---|---|
| Park | Minimize | minimises the window |
| | New | Yes/No box "Are you sure you want to give up the current game?"; Yes discards the park and opens the name screen |
| | Open... | the "Load a Saved Park" dialog; success: the park runs (unpaused) in the park view; a failed load drops back to the main menu; cancelling keeps the current game |
| | Save... | a save-file dialog titled "Save Your Park"; asks "%s is already an existing file.  Do you want to overwrite it?" before overwriting; "Your park could not be saved to disk.  It is probably write-protected or full." on failure |
| | Print Certificate | only listed once the player's level is above 3 (Elk Class); prints the certificate (`SIMPARK.SMK`, a BMP) |
| | Page Setup... | opens the standard Windows Print Setup dialog and saves the chosen printer, paper and margins for both `Park > Print...` and the three PDA print buttons (updated 2026-11-30, R15) |
| | Print... | opens the custom "SimPark: Print Park" modal dialog to print the entire isometric park as a multi-page colour tiled bitmap poster (details below; updated 2026-11-30, R15) |
| | Exit | see Exiting |
| Disasters | Fire, Kudzu, Garbage Dump, Alien Invasion | start that disaster; each is checked while it is in progress |
| | No Disasters | toggles; checked when disasters are off |
| Options | Pause Simulation | toggles pause; checked while paused |
| | Sound Off | toggles all sound effects |
| | Background Sounds Off | toggles background music |
| | Rizzo Off | toggles Rizzo |
| About | About SimPark... | opens the credits screen |

Confidence: high for items and their checks; medium for exact loading outcomes.

### Printing the park (`Park > Print...`) (added 2026-11-30, R15)

`Park > Print...` opens a custom modal dialog titled `"SimPark: Print Park"` that prints the
**entire isometric park map as a tiled, multi-page colour bitmap poster** (rendered directly
from the isometric park renderer in bands, not a screenshot of the current viewport). The dialog
shows a miniature preview of the park overlaid with the printable page grid, where clicking a
page cell toggles whether that page will be printed (unselected pages are shaded grey), along
with these controls:

- **larger (8.5 x 4 feet)** / **smaller**: selects the poster scale (at 300 DPI, 3× vs 1× pixel
  scaling; at 180/200/360/400 DPI, 2× vs 1×), recomputing the page grid.
- **lighten**: lightens every non-black palette colour one-third of the way toward white
  (*c* ← *c* + ⌊(255 − *c*)/3⌋ per RGB channel) before printing.
- **print page numbers** (labelled `"print page pumbers"` in the original dialog): stamps each
  page's sequential number in its top-left corner.
- **select all** / **select none**: enables or disables every page in the grid.
- **setup...**: opens the standard Windows Print Setup dialog (`Park > Page Setup...`) and
  recomputes the page grid for the chosen printer/paper.
- **print** / **cancel**: clicking **print** mutes game sound, displays a modal
  `"SimPark: Printing Progress"` window with a Cancel button, and prints each selected page as
  its own print job (`SimPark Park <n>`), skipping completely blank interior bands.

Confidence: high.

### Exiting

Closing the window or choosing Exit: if the game is still in its first week (year 0, step
below 18), a Yes/No box "Are you sure you want to exit SimPark?" (Yes quits). Otherwise a
Yes/No/Cancel box "Do you want to save your game before leaving SimPark?": Yes opens the save
dialog and quits once saved (cancelling the dialog keeps playing); No quits; Cancel keeps
playing. Confidence: high.

### Message boxes

All dialogs are standard Windows message boxes, task-modal, titled "SimPark" unless stated, in
six styles: warning (OK), information (OK), error (OK), Yes/No question, Yes/No/Cancel question,
OK/Cancel warning. Ctrl+V anywhere shows "Version 1.0000" in a plain box. Confidence: high.

### Keyboard

The game window processes **only** Windows character messages — it does not handle key-down or
key-up messages, defines no accelerator table, and never polls keyboard state (added 2026-11-30,
R15). Consequently:

- **Non-character keys do nothing anywhere in the game**: arrow keys (`Up`/`Down`/`Left`/`Right`),
  `Page Up`/`Page Down`, `Home`/`End`, `Insert`/`Delete`, function keys (`F1`–`F12`), and
  standalone modifier keys never generate character messages and are completely ignored in the
  park view, park map, PDA, About screen, and launch screens.
- **`W`/`A`/`S`/`D`** are ordinary letters with no scrolling or navigation function; they act
  only as typed text on the Name screen, as a start-up skip key, or as letters in the cheat
  buffer.
- **`Escape`** generates a character message (code 27): during start-up it skips the logo/intro
  video like any other typed key; on the Name screen it plays sound 20072 and is rejected; on
  in-game screens it enters the cheat buffer and does **not** close the PDA, park map, or About
  box, nor pause or exit the game.
- **Menu mnemonics and modal dialogs**: the four top-level menu titles (`Park`, `Disasters`,
  `Options`, `About`) have no underlined mnemonics, so `Alt`+letter does not open them. Once the
  `Park` dropdown is opened while the menu bar is visible, its items have standard Windows
  mnemonics (`M` Minimize, `N` New, `O` Open, `S` Save, `T` Page Setup, `P` Print, `X` Exit);
  the other three menus have no mnemonics. Standard Windows modal dialogs (message boxes,
  Open/Save, Print/Page Setup) respond to standard Windows dialog keys while open.

Confidence: high (R15).

For typed characters: the start-up sequence uses any typed character to skip the logo or videos,
and the name screen uses them for the name (falling through to the handler below if a control
character such as Ctrl+V is not consumed). Elsewhere, Ctrl+V shows `"Version 1.0000"`, and the
last ten characters typed (upper-cased) are kept; when they end with one of these words its
effect happens at once:

| Word | Effect | Confidence |
|---|---|---|
| WARBUCKS | money set to $100,000 | high |
| CATSNDOGS | sound 4003, then 2,500 tries to drop a random species on a random tile, kept where the ground suits it | high |
| PAVEME | every plant (tree, shrub, grass or flower, alive or dead, including Kudzu, Charred Ground and UberGarbage) is removed and Packed Earth (174) put on its tile, free of charge; animals, visitors and structures are untouched (corrected 2026-11-30, cross-check with R9; see `hazards.md`) | high |
| SDI | removes every Alien Tile (196) in the park, no sound (`hazards.md`) (corrected 2026-11-30, cross-check with R9) | high |
| HIALIENS | starts the alien invasion with its own set of pictures (`hazards.md`) (corrected 2026-11-30, cross-check with R9) | high |
| MERRYMERRY | sound 20061 (empty) and makes the Merry-Go-Round (181) available with a price of 200 (`hazards.md`, `objects.md`) (corrected 2026-11-30, cross-check with R9) | high |
| BEAUREGARD | toggles the visitor-colour mode of `park-rendering.md` §9 (corrected 2026-11-30, cross-check with R9) | high |
| RIZME | Rizzo appears at once from the bottom (no peek) with lines from his normal selection, even with Rizzo Off or during a fire (`rizzo.md` §11) (corrected 2026-11-30, cross-check with R10) | high |
| EMAIL | accepts the mailbox's Yes/No messages at once, without marking them; repeatable; no message. Details in `events.md` (R8) (corrected 2026-11-30, cross-check with R9) | see `events.md` |
| NOLAN | a message box titled "NoLaN WaS HeRe", question icon, OK button, text "No burger, but Scott and Serdar still get in the game." (spacing as in `hazards.md`) (added 2026-11-30, cross-check with R9) | high |

### PDA

Opened by the Computer button (sound 20022). The PDA body (sprite 300, 576×475) is centred:
(32,2)–(608,477). The park view stays drawn behind it, the menu strip works, and clicking
anywhere outside the PDA closes it (20022 again).

Tabs along the top, each 71 px wide at y 30–57, x = 69 + 71·*i*:

| Tab | Tooltip | Tab highlight sprite, x |
|---|---|---|
| 0 | Identa-Species | 337 at x 77 |
| 1 | Species Checklist | 339 at x 152 |
| 2 | Field Guide | 338 at x 224 |
| 3 | Email | 340 at x 301 |
| 4 | Budget | 343 at x 381 |
| 5 | Park Information | 341 at x 450 |
| 6 | Name That Song | 342 at x 517 |

The highlight of the current tab is drawn at y = 33. Clicking another tab closes any tooltip,
replaces the page, moves the highlight and plays 20029. Pages occupy (69,59)–(571,458). The
PDA reopens on the last page shown; the very first time it shows the welcome page: background
314 with " Welcome, *name*.| | Select a menu function." When the game's week changes while the
PDA is open, the current page is told to refresh.

| Page | Background sprite | Known contents |
|---|---|---|
| Welcome | 314 | greeting text |
| Identa-Species | 302 | species category bar (sprites 70–75, the selected one ringed by sprite 77 (corrected 2026-11-30, cross-check with R11); `pda.md` has the full page layouts; tooltips Trees … Reptiles and Amphibians) along the bottom; "What is it?" / "Who is it?" flow, "Correct! | | %s, your species | list has been updated." / "Sorry! | | Better go back and | look more carefully.", "You have no more trees to identify at this time." and the like |
| Species Checklist | 303 | scrolling list; print button "Print Species Checklist" |
| Field Guide | 12500 + category (index pages), 12000 + species (species pages) (corrected 2026-11-30, cross-check with R11) | same category bar; encyclopedia pages; previous/next/play-sound buttons ("Previous species", "Next species", "Play sound for this species", "Go to the field guide page for this species") |
| Email | (not found) | list "From / Subject / Date / Read", message view "From: %s|Subject: %s|Date: %s", Delete, Back; read/unread icons 312/313 (corrected 2026-11-30, cross-check with R8: backgrounds 304 for the list and 331 for an open message; 312 marks an unread message that asks Yes/No, 313 marks a read message; Yes/No buttons use 333, Back/Delete 332; details in `events.md` §4) |
| Budget | 305 | "Budget For Year %d", "Balance from last year", "What you've spent" (Plants, Animals, People Stuff, Total Spent), "What you've earned" (Tax Revenue, Park Revenue, Eco Awards, Total Earned), "Current Money Available" |
| Park Information | 306 | "Name:", "Level:" (Skink, Duck, Owl, Wolf, Elk Class), "Climate Type:", "Minimum Temperature:", "Annual Rainfall:"; buttons "  Change|  Park|  Location", "  Park|  Census", "  Population|  Graphs" (two leading spaces per line; corrected 2026-11-30, cross-check with R11) |
| Change Park Location (from Park Information) | 308 | "Back to Park Info", "Change"; confirmation "Changing the location of your park may make some of the plants and animals in your park very unhappy.|You might want to save your park first." with "OK, Change" / "Don't Change It" |
| Park Census | 309 | list with Plants/Animals, "Print Park Census", "Back to Park Info" |
| Population Graphs | 315 | "Select the species to graph:" Species 1–5, "Select the number|of years to graph:", "%d Mo.|ago", "%d Yrs.|ago", "Now", "Print Population Graph" |
| Name That Song | 321 | "Number of players:" One Player / Two Players, Easy / Hard, Play, Round, "Player %d Score:", "Max Score This Round:", "Select a Bird", "Play Song", Hint, "Game Over", "Congratulations Player %d--|you won!", "You tied!", "Play Again"; buttons 350–353 (corrected 2026-11-30, cross-check with R11) |

The three Park Information sub-pages keep the Park Information tab highlighted. Confidence:
high for the frame, tabs and page list; low for page contents (strings seen, layouts not
studied).

## Constants

| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|
| Logo time before the intro | 2,000 ms | hard-coded | high |
| Screen panel size | 640×480, centred in the window | hard-coded | high |
| New park size | 128×128 tiles | hard-coded | high |
| First game step | 17 (May, year 0) | hard-coded | high |
| Steps per year / per month | 48 / 4 | hard-coded | high |
| Name length limit | 16 characters | hard-coded | high |
| Default name | "Ranger " | executable text | high |
| Default region | Semi-Arid | hard-coded | high |
| Cards per page | slots across the window − 1 = 10 | hard-coded slot width 54 | high |
| Maximum cards per category | 32 | hard-coded | high |
| Compass scroll step interval | 100 ms minimum, checked once per 125 ms frame: one step per frame, 8 per second (corrected 2026-11-30, cross-check with R12) | hard-coded | high |
| Compass zones (distance from centre) | eye below 12; arrow ring 12 up to 84; 84 or more ignored (the press itself must be inside the 85×85 image) | hard-coded | high |
| Email check interval | 5,000 ms | hard-coded | high |
| Mail flag flash | 16 changes, 500 ms each | hard-coded | high |
| Ambient creature call (see Park view, ambient calls) | every 10,000 ms, up to 20 tries | hard-coded | high |
| Menu strip height | 10 px | hard-coded | high |
| Tooltip offset | 5 px below (or 19 px above, Identa-Species answer buttons only); box text + 4 px; clamped to leave 1 px at the right and bottom edges (corrected 2026-11-30, cross-check with R12) | hard-coded | high |
| Tutorial wait | 10,000 ms | hard-coded | high |
| Cheat money | $100,000 | hard-coded | high |

## Edge cases and quirks

- The main menu is silent (sound system shut down there), including its click sounds.
- Typing any key during the logo skips the intro video entirely, not just the logo.
- While scrolling with the compass the cursor does not change (the game asks for a cursor that
  doesn't exist).
- Re-clicking an active category button turns the tool off; re-clicking an active tool button
  does not.
- Clicking a category whose objects are hidden makes the category visible again.
- A card's tooltip shows "$0" while free placements remain; free placements are counted down
  each time a card is built for display as well as when placing (low confidence; observe).
- The park map's layer buttons replace the park view's visibility filter on return, without
  the left column's toggles showing it (medium; observe). (corrected 2026-11-30, cross-check
  with R12: not a quirk; the left column is updated on return, see Park map.)
- Cursor 57 (the "no" sign) exists but nothing uses it.

## How to verify

1. Start the game: the Maxis Kids logo stays about 2 s; pressing a key during it goes straight
   to the SimPark title (no intro). Clicking the mouse does not skip.
2. Main menu: label colours change on hover; clicks make no sound.
3. Name screen: try typing 20 characters (stops at 16), Backspace to empty, Enter (no effect).
   Easy/Medium/Hard: only the clicked one turns dark red (index 56, #7B0707). (corrected
   2026-11-30, cross-check with R12: was "dark blue")
4. Location screen: click each region; check label positions and gauges; click the ocean
   (nothing happens). Confirm Semi-Arid is preselected.
5. Map choice: "New map" regenerates; Back returns to location with the previous region.
6. Park view: measure the compass, tool column, category column and status panel positions;
   confirm "May '00" as the first date and the season icon by month.
7. Hold the compass in each of the 8 sectors; measure scroll speed (should be 8 steps/s, one
   per frame). (corrected 2026-11-30, cross-check with R12: was 10)
8. Click the compass centre: tool and category columns vanish; click again: they return.
   Note whether the lit-eye overlay is on in the normal or the hidden state.
9. Open a category: count cards per page (10), check page arrows and the tooltip format.
10. Use each tool; listen for the sounds in the table; check the bulldozer can't remove
    the fire (kind 3) and the garbage dump (kind 2) (corrected 2026-11-29, cross-check with R4).
11. Move the pointer to the top edge: the menu bar appears; check Print Certificate is missing
    until Elk Class.
12. Park map: confirm 320×320 map at (160,55), 7 layer buttons, clicking outside closes, and
    whether a layer turned off on the map stays off in the view.
13. PDA: confirm position (32,2), tab hit areas, the welcome text on first open, and that
    clicking outside closes it.
14. Type WARBUCKS in the park view: money becomes $100,000.
15. Ctrl+V: "Version 1.0000" box.
16. Screenshot palette indices 0, 253 and 255 on screen (expected black, magenta, white).
17. Zoom into any launch-screen label: each glyph has a black copy offset one pixel up and to
    the left (the shadow), with the coloured text on top.
18. Use the microphone on a tree: expect its name spoken, then one or more lines about how it
    is doing. Wait in a quiet park with birds: a call every 10 s or so at most.
19. On the park map, drag the rectangle to each corner of the diamond and note the main view's
    position afterwards (checks the conversion and the lack of a clamp).

## Confidence and open questions

Overall: high for start-up, launch screens, park-view layout, tool/category/card mechanics,
compass, status and menu bar; medium for placement rules and colours; low for PDA page contents
(corrected 2026-11-30, cross-check with R11: the PDA pages are now specified in `pda.md`, high).

Open questions:
- PDA inner screens: layout, controls and behaviour of each page (Identa-Species question tree,
  checklist list, field guide navigation, email list/reading/deleting, budget figures, park
  info and its three sub-pages, Name That Song game rules). Only the strings and backgrounds
  are known. Needs a follow-up research task. Answered: `pda.md` (answered 2026-11-30, R11).
- ~~The climate gauge values per region and how the bars are drawn.~~ Answered: Park location
  screen section (answered 2026-11-30, R15).
- Answered: card sort order (by name) and the frame values 8 and 16 (suitability rating), see
  the card strip section (corrected 2026-11-29, cross-check with R4).
- Which state of the compass eye shows sprite 9 (observe).
- Content of `INTRO.SMK` and `BOSS.SMK` in an unripped copy.
- ~~Effects of the BEAUREGARD, RIZME, EMAIL and MERRYMERRY codes.~~ Answered: see the
  Keyboard table, `hazards.md` §6 and `events.md`; RIZME's exact behaviour stays with R10
  (corrected 2026-11-30, cross-check with R9).
- Use of sprites 100–105 (dark category icons, 47×48). Answered: the Identa-Species category
  buttons of categories with nothing left to identify (`pda.md` §1, §4; answered 2026-11-30,
  R11).
- ~~About screen (scrolling credits) and printing dialogs: not studied.~~ Answered: About screen
  in `pda.md` §11 (answered 2026-11-30, R11); `Park > Print...` and `Page Setup...` in Printing
  the park above and the three PDA print buttons in `pda.md` (answered 2026-11-30, R15).
- Rizzo's on-screen presence (R10). (answered 2026-11-30, R10: `rizzo.md`)

## Questions from implementation

From the wave 1 spec review (2026-11-29):

1. **Hotspot sign.** This spec puts the sprite's top-left at position + hotspot, while
   `docs/formats/sprite.md` describes the hotspot as an anchor measured from the top-left, which
   implies position − hotspot. Which is right?

   **Answer:** top-left = position + hotspot is right; it is how the game's sprite drawing
   works. It doesn't contradict an anchor reading: the anchor point lies at (−hotspot) from the
   top-left, which is why object sprites have negative hotspots such as (−40,−41) for an 80×41
   tile (anchor 40 px right of and 41 px below the top-left, i.e. the bottom centre). So
   sprite.md's "position − hotspot" wording is the one to correct: draw at position + hotspot,
   or equivalently position − anchor with anchor = −hotspot. Mirrored drawing: right edge at
   position − hotspot x. Body updated (Sprite IDs). Confidence: high.
2. **Compass hit zone.** The ring is counted up to d < 84, but the image is 85×85. Must a click
   also fall inside the compass rectangle, or do clicks below the compass, in the park view,
   scroll too? Please also clarify the constants row "12, 42 (ring counted up to 84)".

   **Answer:** the press must land inside the compass's 85×85 rectangle; clicks below or beside
   it go to the park view and do not scroll. Inside the square every point is under 84 px from
   the centre (the corners are about 60 px away), so the 84 limit only matters during a held
   scroll, when the pointer may wander off the compass: from 12 up to 84 px it keeps steering,
   beyond 84 px (or back inside 12) scrolling pauses until it returns. 42 is the image's
   half-width, used to build the limit (84 = 2 × 42); it is not a separate zone boundary in
   behaviour. Body (Compass) and the constants row rewritten. Confidence: high.
3. **People Stuff anchor.** The footprint's largest x and largest y are the pointer tile's, but
   the object is created at (x − s + 1, y), i.e. the smallest x with the largest y. Is that
   intended (an isometric anchor)?

   **Answer:** that is what the game does: it checks the *s*×*s* square ending at the pointer
   tile and records the object at (pointer *x* − *s* + 1, pointer *y*). With the screen-to-tile
   mapping (moving right on screen raises tile *x* and lowers tile *y*), smallest *x* with
   largest *y* is the footprint's leftmost tile on screen, so it reads as the anchor tile the
   object's sprite hangs from. Whether that was the designers' intent can't be read from
   behaviour; reproduce it as is and let the renderer and objects specs (R2, R4) confirm that a
   multi-tile object's sprite anchors on that tile. Confidence: high (behaviour), low (intent).
4. **Visitor category.** The microphone row says "visitor (category 0)", which doesn't fit the
   category bit scheme (1, 2, 4, …). What is meant?

   **Answer:** "category 0" meant an object whose category field has none of the seven bits set,
   i.e. it is not a tree, shrub, grass, mammal, bird, reptile or people-stuff item. Those are the
   people walking the park (visitors and the like). Body reworded. Confidence: medium (that all
   such objects are people).
5. **Object vs type IDs.** The cheat words refer to "object 174", "object 181" and "type 196".
   Are these the same kind of ID (object-table record numbers)?

   **Answer:** yes, all three are the same object ID, the one also used for card pictures
   (8000 + ID), ambient calls (21000 + ID) and spoken species names (28000 + ID). PAVEME and
   MERRYMERRY look an object up by that ID; SDI compares each placed object's ID with 196. That
   this ID equals the record number in the type 3 object table is likely but was not checked
   here; R4 should confirm. Body: new "Object IDs" paragraph, cheat rows reworded. Confidence:
   high (one ID space), medium (= record number).
6. **Sprite 312.** It falls inside "PDA page backgrounds 302–321", but is also the new-mail flag
   and a read/unread email icon, and 314 is the welcome page. Please split the range by role.

   **Answer:** split in the Sprite IDs table. Page backgrounds: 302 Identa-Species, 303 Species
   Checklist, 305 Budget, 306 Park Information, 308 Change Park Location, 309 Park Census, 315
   Population Graphs, 321 Name That Song; 314 the welcome page. 312 (25×17) is the new-mail flag
   and one of the two email-list icons, 313 (28×18) the other. The remaining frames of that group
   are PDA inner-page art not identified yet. Confidence: high for the listed roles.
7. **Card strip width.** The right edge *w* is never defined. Is it 603 (63 + 10 × 54)?

   **Answer:** the strip's right edge is 63 + 54·*n*, where *n* is the number of cards on the
   current page, so 603 only on a full page. A last page with 3 cards ends at 225. Its left edge
   (30) includes the page arrows. Body (Park view layout) updated. Confidence: high.
8. **Details left out:**
   - how the 256→320 park-map scaling is sampled;
   - the clamp range when dragging on the park map;
   - where the species sounds come from;
   - which archive sound 4003 is in.

   **Answer:**
   - Map scaling: nearest neighbour, destination pixel *u* shows source pixel
     ⌊*u* × 256 / 320⌋ (same for rows), no filtering, no transparency. In practice the first of
     every four source pixels is doubled. Body (Park map) updated. Confidence: high.
   - Drag clamp: there is none. The view origin comes from a fixed conversion of the viewport
     rectangle's top-left (formula now in the Park map section); the rectangle only moves while
     the pointer is inside the map diamond, which limits it in practice. Confidence: medium.
   - Species sounds: the ambient calls are `SOUNDZ.SPD` sounds 21000 + object ID (group 21102,
     so only IDs 102–156 can have one). The microphone does not play those. It plays a spoken
     report from `RIZZO.SPD` voice clips: the species name (28000 + ID, group 28003), then
     condition lines from groups 2900 and 3000. The body's microphone row was wrong ("plays its
     species sound") and is corrected, with a new "Microphone on plants and animals" paragraph.
     Confidence: high for the sources, medium/low for line selection.
   - Sound 4003: `SOUNDZ.SPD`, group 4000, entry 3. Added to the Sounds section. Confidence:
     high.
9. **Behaviour behind two constants.**
   - What does the "ambient creature call, 10,000 ms / 20 tries" constant do?
   - Please add the one-pixel up-left text shadow to "How to verify".

   **Answer:** every 10 s the game tries up to 20 random species; the first that has a call and at
   least one individual in the park plays its call (sound 21000 + ID); otherwise silence. New
   "Ambient calls" section; constant marked high. The text shadow is now check 17 in How to
   verify (and microphone and map-drag checks 18–19 were added).
10. **Missing confidence markers:**
    - the Sounds table and the Text section;
    - the difficulty, Next and Back items on the name screen;
    - the map choice screen.

    **Answer:** added. Sounds table and Text: high. Name screen (typing, difficulty, Next, Back):
    high. Map choice screen: high for layout, actions and sounds (terrain generation isn't part
    of this spec).
11. **Font size.** Does "character height" mean cell height or em height?

    **Answer:** em height. The fonts are requested with a negative height, which Windows treats
    as character height without internal leading (the em size); the cell is taller by the
    font's internal leading. A port using its own font files should size by em (pixel size
    12/16/24) and accept small per-font differences. Body (Fonts) updated. Confidence: high.

From the re-review of the answers (2026-11-29), still open:

12. **Park-map conversion.** Are the divisions q/(2H), p/(2W) and p/W exact or integer divisions?

    **Answer:** exact. q/(2H), p/(2W) and p/W are real (single-precision floating-point)
    divisions, with *W* and *H* converted to reals; only *p*∖2 and *q*∖2 are integer halvings
    toward zero. *D*, the square roots and the products are real too; the two origin values
    are then truncated toward zero, and the two "negate if" tests compare reals (strictly
    greater). Confidence: high. (answered 2026-11-30, R11)
13. **Microphone report.**
    - Give the exact voice groups ("2900–3000 range" vs "groups 2900 and 3000").
    - Double-check that the names are in `RIZZO.SPD` type 10 and the visitor lines in type 5.
    - What plays for objects that aren't available to the player?

    **Answer:**
    - The report's condition lines are `RIZZO.SPD` type 10 voice clips in exactly two groups:
      group 2900 (clips 2900–2921) and group 3000 (clips 3000–3037). The contented lines use
      2900–2916, the problem lines 3000–3037.
    - Confirmed: the species name is type 10, clip 28000 + ID (group 28003), and the report's
      clips are played as type 10 voice. The visitor lines are type 5 sounds, ID = 1000 + 100·*g*
      + rand(*c*) with *g* the person's colour-set number mod 4 (`visitors.md` §9) and
      *c* = 36, 16, 13, 9 for *g* = 0–3
      (groups 1000, 1100, 1200, 1300 of `RIZZO.SPD` type 5).
    - For a plant or animal that isn't available to the player no report is built: only the
      click sound 20010 plays. (Objects of kind 4 play 4003, people their visitor line, other
      objects with none of the six natural category bits just the click.)
    Confidence: high. (answered 2026-11-30, R11)
14. **Ambient calls.** Which set of IDs is the "uniformly among all species IDs" draw taken from?

    **Answer:** from every object type in the loaded object table: each try draws
    *k* = rand(*n*) + 1 with *n* the number of types loaded (207 in the retail data), using
    the shared game generator, so structures and growth stages are drawn too and simply fail the
    test. A draw qualifies when the type has a call (a sound 21000 + *k* exists in type 5; the
    "flag in its object record" in the body is this run-time flag, set at load from the data)
    and its list of individuals is not empty (a live count, not the weekly sample of `pda.md`).
    Confidence: high. (answered 2026-11-30, R11)

From the wave 2 observation run O2 (2026-11-30, details in
[`verify-wave1.md`](../observations/verify-wave1.md)):

15. **Compass scroll speed.** Observed 8 steps per second, not 10: 1000 ms held gave 8 steps
    (three times), 2000 ms gave 16, 500 ms gave 4 (four times, four sectors), read from the
    park map rectangle. That is one step per 125 ms frame. Is the 100 ms interval checked only
    once per frame? Same question as R2's Q (k).

    *Answer (answered 2026-11-30, R12):* yes. The test "at least 100 ms since the last step"
    runs once per frame, and a step resets the reference to the current time. So it steps on
    every frame: 8 per second at 125 ms frames. A port should step once per frame. Compass
    section, Constants and How to verify item 7 corrected. Confidence: high.
16. **Card frame colours.** On screen the frames are green, **yellow** and **red**, not green,
    cyan and blue. Sprites 3101 and 3102 read with the palette as blue-green-red are yellow
    (255, 231, 0) and red (215, 0, 0); the names look like an RGB reading. The mapping of
    ratings to sprites (8 → 3100, 16 → 3101, 32 → 3102) wasn't contradicted. Please correct the
    colour names here and in `objects.md`.

    *Answer (answered 2026-11-30, R12):* only the names were wrong. good → 3100 green, fair →
    3101 yellow, poor → 3102 red. Corrected in the Sprite IDs table, the Card strip section and
    `objects.md`. Confidence: high.
17. **Card order.** In a Continental Cool park, tree page 2 reads Loblolly Pine, Magnolia, Palm,
    Ponderosa Pine, Quaking Aspen, Red Maple, White Fir, White Oak, White Pine, **Sycamore**.
    Sycamore (type 170, the last tree record) comes after White Pine, so the strip isn't sorted
    by name for every type. Birds and mammals seen were in name order. What is the sorting rule
    (a sort that stops early, a key other than the name, a separate list for late records)?

    *Answer (answered 2026-11-30, R12):* a sort that stops one short. The available types are
    collected in table order and sorted by name (byte order), but the sorted range leaves out
    the last element. The category's last available type in table order stays at the end.
    Affected in the data: Trees (Sycamore), Grasses and Flowers (Violet, after Water Lily) and
    Reptiles and Amphibians (Snapping Turtle, after Tree Frog), all three seen in the running
    game. Shrubs, Mammals and Birds look sorted because their last type (Winterberry, Wolf,
    Woodpecker) sorts last anyway. Card strip section and `objects.md` corrected. Confidence:
    high.
18. **Selected difficulty colour.** The name-screen section and "How to verify" item 3 say the
    clicked difficulty turns "dark blue (56)". On screen it is dark red (123, 7, 7) = #7B0707,
    which is index 56 in the Colours table. Only the wording is wrong?

    *Answer (answered 2026-11-30, R12):* yes, only the wording. The selected difficulty is drawn
    in index 56, dark red, the same colour as the hover highlight. Name-screen section and How
    to verify item 3 corrected. Confidence: high.
19. **Park map layers and the left column.** The Park map section suspects a quirk: a layer
    turned off on the map carries to the view without updating the left column's images.
    Observed: after turning Trees off on the map and closing it, the left column's light was red
    and its button showed the hidden image. Is there a quirk at all, perhaps in some other order
    of actions?

    *Answer (answered 2026-11-30, R12):* no quirk, in any order. The map works on its own copy
    of the layer mask. When it closes it writes the mask (and the origin) into the park view.
    Whenever the park view becomes the top screen again it applies its mask to the left column,
    updating the light and button image of every category that changed, and redraws. Reproduced
    in this task's run (Trees off on the map → red light, dark button). The column toggles and
    the view always agree. Park map section and Edge cases corrected. Confidence: high.

From implementation wave 2 (task 2C, game shell, which observed the original), answered by R12
on 2026-11-30:

20. **Tooltips (from 2C).** R3 says Arial 16, observed about 12; R3 says an edge margin of 5 px,
    observed about 1. Card tooltips sit below, not above. Which controls, if any, put tooltips
    above?

    *Answer (answered 2026-11-30, R12):* 2C is right on both counts. The tooltip font is Arial
    regular at 12 px em; the 16 in the Fonts table was wrong. The box is the text extent + 4 in
    each direction. When it would reach the right or bottom edge it is moved to end one pixel
    before it (left = *W* − *w* − 5, so its last column is *W* − 2). The "5" is that formula's
    constant, not a 5 px margin. The left and top clamp is at 0. Below (control bottom + 5) is
    the rule for every control except the **Identa-Species answer buttons** (sprite 319, PDA),
    the only controls that place it 19 px above their top. Card tooltips are below and then
    pulled up by the bottom clamp, since the cards end at y = 480. Tooltips section, Fonts and
    Constants corrected. Confidence: high.
21. **Do the Park Map and Computer buttons drop the active tool? (from 2C)**

    *Answer (answered 2026-11-30, R12):* yes. Both set "no tool" (arrow cursor) and close the
    card strip before opening the map or the PDA, so no tool is active afterwards. Seen in this
    task's run: after the PDA closed, no strip and no tool. Net, Bulldozer and Microphone set
    their own tool. Tool buttons section updated. Confidence: high.
22. **The date and money panel (from 2C):** text alignment, weight and size. "May '00" ends at
    x 98 and "Jul '01" at 101.

    *Answer (answered 2026-11-30, R12):* Arial semibold (weight 600), 12 px em, colour 110,
    drawn once without a shadow. Two boxes, date (39,10)–(105,25) and money (39,25)–(105,41),
    each with its line **right-aligned** (advance box ending at x = 103, a 2 px inset) and
    **vertically centred**. The ink ends a pixel or few before 103, depending on the last
    glyph's right bearing and on the glyph rounding of the font in use. 2C's 98 and 101 and
    this task's 99 ("Nov '00") and 100 ("$15,000") are all within that. Date and money
    section updated. Confidence: high.
23. **Vertical alignment of the launch-screen labels (from 2C)** ("New map" is top-aligned).

    *Answer (answered 2026-11-30, R12):* every launch label is vertically centred except "Choose
    a Park Map" (top-aligned, horizontally centred) and "New map" (top-aligned,
    right-aligned). Top alignment puts the text at top + 2. The full table and the alignment
    formulas are now under Text labels. Confidence: high.
24. **Does every character typed in the name field play 20072, including Backspace and Enter?
    (from 2C)**

    *Answer (answered 2026-11-30, R12):* yes. The sound is played first for every character
    message the field receives: letters, Backspace, Enter, characters refused because the name
    is full, and unprintable characters. Only then is the character handled. Name screen
    updated. Confidence: high.
25. **Ambient calls (from 2C).** Which record field or test marks a type as having a call, and
    which IDs are drawn from? (R11 says the draw is over every loaded type 1–207.)

    *Answer (answered 2026-11-30, R12):* no field of the object record. At load the game
    checks, for each type *N*, whether `SOUNDZ.SPD` has a sound resource 21000 + *N*, and
    remembers it as a run-time flag (alongside the 4000/6000/7000/8000 image checks). The draw
    is R11's: each of up to 20 tries picks a type uniformly from all loaded types (1–207), and
    the first with the flag and at least one live individual plays. Confirms Q14. Confidence:
    high.
26. **When does the music start and stop? What are R1's winter and disaster ambience tracks
    (sound IDs)? (from 2C)**

    *Answer (answered 2026-11-30, R12):*
    - **The music** is one track: the file `BACKGND.DWD`, a single DiamondWare sound
      (`docs/formats/dwd.md`) next to the executable, not in an `.SPD`. It is played looping when the park view opens (new or
      loaded park) and stopped when the park view closes (Park > New, Open, quitting). Opening
      a park restarts it from the beginning. The park map and the PDA don't affect it. It is
      also re-evaluated when the vegetation state changes, when a fire starts or ends, and when
      "Background Sounds Off" is toggled. That menu item stops or restarts it and saves the
      choice as `[Options] NoBackgroundMusic`. It doesn't play with sound off, nor on the
      silent main menu.
    - **Winter** has no track of its own: the mode changes internally but the same music keeps
      playing, with nothing audible. R1's "one track for winter" is corrected in
      `clock-and-money.md`.
    - **Disasters:** only fire. While any Fire (190–192) exists, sound 2005 (`SOUNDZ.SPD`) loops
      on top of the music. It stops when the last fire is gone (`hazards.md`). Kudzu, the dump
      and aliens change nothing.

    Confidence: high for the track, the file and the fire loop; medium-high for the exact list
    of moments it is re-evaluated.
27. **Is the compass's first step taken on the press, or after the first interval? (from 2C)**
    Holding 300 ms gave 2 steps and 500 ms gave 5.

    *Answer (answered 2026-11-30, R12):* on the first frame after the press, without waiting
    for an interval. While no direction is active the step reference is kept 100 ms in the
    past, so the frame that first sees the direction steps at once. Steps then come one per
    125 ms frame. A hold of *T* ms therefore gives about 1 + ⌊(*T* − δ)/125⌋ steps, δ (0–125 ms)
    being the wait for the next frame. That is 2–3 for 300 ms and 4–5 for 500 ms, which fits
    both 2C's counts and O2's (4 for 500 ms). Moving the pointer back into the dead zone and
    out again steps at once on the next frame. Confidence: high.

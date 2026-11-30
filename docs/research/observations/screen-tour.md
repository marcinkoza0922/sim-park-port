# Screen tour

> Observed in the reference install (patched `SIMPARK.EXE` 1.0, windowed, under Wine 11.22 in
> headless gamescope), task O1, 2026-11-29/30. Driven with `ref-driver`; screenshots kept outside
> the repository in `~/simpark-reference/shots/`. An independent, observed check of the
> interface spec (R3).

All positions are game coordinates on the 640×480 screen, (x, y) from the top left. "Centre"
positions are where clicks were sent and worked; rectangles are read off screenshots and are
accurate to a few pixels. Hit areas were not measured exactly (only where clicks landed).

General behaviour seen everywhere:

- **Hover feedback** on the start-up screens: a button's label turns from pale yellow to dark
  red while the pointer is over it, and stays red for the selected choice.
- **Tooltips** in the park view: after about 1 s of hovering, a small white box with black text
  appears just below and right of the pointer (e.g. "Trees", "American Elm ($50)").
- **Screen changes** play a sound and take about 1–2.5 s; clicks during the change are lost.
- **Menus and dialogs** of the computer screen are ordinary Windows menus and message boxes.

## 1. Start-up

1. Window opens black, then immediately the **Maxis Kids logo** (white "MAXIS" in coloured
   letters in a white crescent, red "KIDS" below) on black, centred, for about 2 s.
2. The intro video would play here; in this copy `INTRO.SMK` is a blank frame, so nothing
   visible happens.
3. The **main menu** appears about 2.5 s after the window.

## 2. Main menu

Background: dark blue water framed by pebbles and autumn leaves. Four rocks with labels:

| Control | Rectangle (approx.) | Centre | Click |
|---|---|---|---|
| Start a New Park | 100–330, 105–265 | (212, 185) | sound, then the name and difficulty screen (§3) |
| Play a Saved Park | 350–545, 115–280 | (450, 200) | Windows "Open" dialog (§10.3) over the menu; opening a `.prk` goes straight to the park view |
| Tutorial | 165–320, 285–380 | (242, 338) | message box (§10.4): "Cannot launch the tutorial (C:\SIMPARK\TUTORIAL\RizzTut.exe). Check the ini file." The tutorial is a separate program the rip lacks |
| Exit | 355–500, 305–390 | (430, 347) | the game quits at once, no confirmation |

## 3. New park: name and difficulty

Same pebble frame, pale blue-green parchment background.

- Title "What is your name?" (centre ~(320, 102)).
- **Name field**: cyan bar 127–515 × 125–155 showing "Ranger _" with a text cursor. Typing
  appends letters after "Ranger " (upper case via Shift works), Backspace deletes. The name
  appears later as "Ranger <name>" (PDA welcome, park information). Whether "Ranger" itself
  can be deleted was not tried.
- "How hard do you want your game to be?" (centre ~(320, 190)).
- Three rocks: **Easy** (215, 263), **Medium** (323, 263), **Hard** (427, 263). The selected
  one's label is dark red. On first start Easy is selected; after Park > New the previous choice
  (Medium) was still selected.
- **Back arrow** (left-pointing arrow on a stick, bottom left), centre (112, 377): back to the
  main menu.
- **Next arrow** (curved arrow, bottom right), centre (512, 388): to the location screen.

Medium starts the park with $10,000 (Easy and Hard not yet measured).

## 4. New park: "Choose a Park Location"

A map of the contiguous United States coloured by nine climate regions; title "Choose a Park
Location" at the top. Hovering does nothing; **clicking a region selects it**: its outline is
drawn, its name is written on it in black, and the gauges update. Semi-Arid is selected at
first.

Gauges at the right (x 500–560, y 180–290): **Rain** (blue bar, in/yr, value at its left) and
**Temp** (red bar between two values, °F: maximum on top, minimum below).

| Region (map colour) | Click point used | Rain (in/yr) | Temp max / min (°F) |
|---|---|---|---|
| Maritime (green, Pacific north-west coast) | (115, 170) | 60 | 75 / 30 |
| Mediterranean (yellow, California coast) | (120, 240) | 20 | 87 / 30 |
| Mountain (dark blue, Rockies and Sierra) | (175, 140) | 20 | 70 / -30 |
| Arid (orange, south-west) | (190, 280) | 10 | 95 / 10 |
| Semi-Arid (pale yellow-green, plains) | (283, 310) | 25 | 84 / -20 |
| Continental Cool (red, north and north-east) | (330, 140) | 30 | 70 / -20 |
| Continental Warm (pink/purple, middle band) | (330, 200) | 35 | 80 / -10 |
| Subtropical (green, south-east) | (400, 260) | 45 | 90 / 30 |
| Tropical (red, tip of Florida) | (466, 345) | 60 | 93 / 65 |

The Tropical label is drawn at the bottom right of the map (~(450, 375)) because the region is
tiny. Back arrow (112, 377) and next arrow (512, 388) as before.

## 5. New park: "Choose a Park Map"

Blue water background in the pebble frame, title "Choose a Park Map".

- **Map preview**: square 120–376 × 110–365 with a diamond-shaped (isometric) map inside: brown
  land, light blue water, yellow-green shore. Clicking the preview does nothing.
- **New map** rock, 442–565 × 207–290, centre (503, 247): generates a new random map (different
  lakes and coastlines each time, from almost none to large lakes).
- **Back arrow** (112, 377).
- **Start** (a bullseye: ring around a dot, bottom right), centre (515, 385): the park view
  appears about 1 s later.

## 6. Park view

The park fills the screen (isometric terrain; the new park is bare land and water). Controls
float over it:

### 6.1 Date and money panel (top left)

Framed panel 8–106 × 8–41: a square **season icon** at the left (12–38 × 12–38) and two boxes,
**date** (x 42–105, y 10–23; e.g. "May '00") and **money** (x 42–105, y 26–39; e.g.
"$10,000"), both right-aligned, pale yellow bitmap font. No tooltip, no click effect seen.

Season icons seen: green leaf with a pink bud (spring, e.g. May), sun (summer, e.g. Aug),
orange leaf (autumn, e.g. Oct–Nov), snowflake (winter, e.g. Dec–Feb). In winter, snow (white
and pale blue dots) is drawn over the ground and over the panel.

A new park started in May '00 with $10,000 (Medium). Money rose by $4,000 each January
($10,000 → $14,000 in Jan '01, then +$4,000 in Jan '02, '03, '04), shown in the budget as
"Tax Revenue".

### 6.2 Left column: object categories

Seven round buttons (radius ~20) at x = 32, each with a small **indicator light** to its left at
x ≈ 6:

| y | Button (tooltip) | Cards | Cursor |
|---|---|---|---|
| 101 | Trees | 20 (2 pages) | shovel |
| 147 | Shrubs | 19 (2 pages) | |
| 193 | Grasses and Flowers | 24 (3 pages) | |
| 239 | Mammals | 29 (3 pages) | |
| 285 | Birds | 25 (3 pages) | |
| 331 | Reptiles and Amphibians | 15 (2 pages) | |
| 377 | People Stuff | 16 (2 pages) | |

Clicking a button opens its **card strip** (§6.4) and selects its first card. The cursor for
the Trees tool is a shovel (others not checked).

**Indicator lights**: green = the category is shown in the park view (tooltip "Hide"), red =
hidden (tooltip "Show"). Clicking the light toggles it. The park map's category buttons (§6.5)
toggle the same state.

People Stuff cards seen: path, dirt/flat ground, water drop, trash can, swing set, gazebo, slide,
snack stand, outhouse, fountain, drinking fountain, fire hydrant, tent, bench, campfire, picnic
table. Names and prices of the other categories come from the hover tooltips (all trees seen
cost $50).

### 6.3 Right column

- **Compass rose** (top right, 548–630 × 8–92): four arrow petals and a centre eye.
  - Holding the mouse button on an arrow scrolls the view that way while held: north arrow
    (589, 22), east (617, 50), south (589, 78), west (561, 50). A short click does nothing
    visible.
  - The **eye** (589, 50) hides all other floating controls (only the rose stays); clicking it
    again brings them back.
- Five round buttons at x = 608:

| y | Tooltip | Click | Cursor |
|---|---|---|---|
| 147 | Net | selects the net tool | butterfly net |
| 193 | Bulldozer | selects the bulldozer; clicking a tree removed it at once, no money change | bulldozer |
| 239 | Microphone | selects the microphone; clicking a tree showed nothing (any effect is probably sound, not checked) | microphone |
| 285 | Park Map | opens the park map (§6.5) | |
| 331 | Computer | opens the computer/PDA (§7) | |

**Scrolling** also happens when the pointer rests at a screen edge (tested at the right edge,
x = 639). The arrow keys and right-click did nothing in the park view.

### 6.4 Card strip (bottom)

Appears when a category is chosen:

- **Page arrows** at the left: up (41, 431), down (41, 461). An active arrow is dark green, an
  inactive one pale. Each click moves one page of 10 cards.
- **Cards**: up to 10, each about 52 × 68, at x = 64 + 54·i … 117 + 54·i (i = 0–9), y 411–479.
  Each shows a picture of the plant, animal or object.
- Frames: the **selected card** has a magenta frame; others have green or yellow frames, and one
  reptile card had a red frame. What yellow and red mean was not determined (yellow ones in
  Continental Warm: Alder, Black Spruce, Cottonwood on the first tree page).
- **Hover** shows a tooltip "Name ($price)", e.g. "American Elm ($50)".
- **Click** selects the card; then clicking in the park places one (a tree appeared as a
  sapling where clicked, and $50 was deducted at once). A yellow diamond outline marks the tile
  under the pointer while placing.

Tree cards on page 1, in order: Alder, American Elm, Beech, Bitternut Hickory, Black Cherry,
Black Spruce, Black Walnut, Cottonwood, Joshua Tree, Juniper (alphabetical).

### 6.5 Park map

A parchment panel 156–485 × 50–430 replaces the floating controls:

- The whole park as a diamond (x 160–480, y 55–375): land brown, water light blue, shore
  yellow-green; a small **magenta rectangle** shows the area in view.
- **Clicking the map** moves the view there (the rectangle jumps to the click point).
- Seven category buttons along the bottom at y = 405, x = 187, 233, 278, 322, 367, 413, 458
  (trees, shrubs, flowers, mammals, birds, reptiles, people stuff). Clicking one darkens it and
  toggles that category's visibility (the light in §6.2 turns red).
- **Clicking outside the panel** closes the map.

## 7. Computer (PDA)

Opened with the Computer button. A dark grey handheld frame fills the screen (bezel ~35–605 ×
5–475); the screen area is ~68–572 × 62–410, with a slot below it (~152–492 × 412–462). The
park view stays visible at the left and right edges.

- **Closing**: click outside the device (e.g. (10, 400)). Escape does nothing.
- **Icon bar** across the top (green strip 70–570 × 32–56), seven icons at y = 44:

| x | Icon | Screen |
|---|---|---|
| 98 | magnifier with ladybug | What Is It? (species identifier, §7.2) |
| 170 | clipboard with tick | Species Checklist (§7.3) |
| 242 | book with ladybug | field guide / encyclopedia (§7.4) |
| 320 | envelope with "E" | email (§7.5) |
| 393 | red "$" | budget (§7.6) |
| 467 | book with "i" | Park Information (§7.7) |
| 540 | musical note and red bird | Name That Song (§7.8) |

- **Menu bar** (white strip, y 0–18): shown on opening, and when the pointer moves to the top
  edge. Titles: **Park** (18, 8), **Disasters** (66, 8), **Options** (129, 8), **About**
  (181, 8). See §8.

### 7.1 Welcome screen

On opening: night forest picture with a moon and a tree inside a triangle; white text
"Welcome, Ranger <name>." and "Select a menu function." Later openings return to the last
screen used.

### 7.2 What Is It?

- Large picture top left (78–388 × 78–278), starts with a leaf; title "What Is It?".
- **Possible Species** list (397–565 × 62–278) with a scroll bar at the right: starts with all
  species of the category (trees: Alder, Aspen, Beech, Cherry, Cottonwood, Date Palm, Elm, Fir,
  Hickory, Joshua Tree, Juniper, Loblolly Pine, Magnolia, ...).
- **Question** in the middle (centre ~(320, 320)), with two **answer buttons** showing pictures:
  left 83–233 × 290–350, right 405–555 × 290–350. First tree question: "Does it have needles or
  leaves?" (needles left, leaf right). Clicking leaves led to "Are the leaves simple or
  compound?" and the list shrank to broadleaf trees.
- **Status line** (75–565 × 362–405): "It is a tree.", then "It is a tree with leaves."
- Six category buttons below the screen at y ≈ 438, x ≈ 187, 240, 293, 346, 399, 452 (trees,
  shrubs, flowers, mammals, birds, reptiles); the active one has a red ring.

### 7.3 Species Checklist

Title "Ranger <name>'s Species Checklist", two lists with headers **Plants** (108–310 ×
96–375) and **Animals** (330–532 × 96–375), each with a scroll bar. They listed what lives in
the park (American Elm after planting; a Tree Squirrel that arrived by itself). A printer/tray
icon at the top right (548, 77) (not clicked). Animal and plant silhouettes decorate the border.

### 7.4 Field guide (encyclopedia)

- Index page per category: pebble-and-leaves frame, title (e.g. "Trees"), names in two columns
  (trees: Alder ... Juniper on the left, Loblolly Pine ... White Pine on the right, 20 in all),
  at x ≈ 190 and 380 from y ≈ 151 in steps of 14.
- Clicking a name (Alder at (210, 151)) opens its page: name and Latin name at the top ("Alder",
  "Alnus rubra"), a description, likes and threats, an "I Attract" list (Mice, Deer, Birds),
  a leaf picture at the left and the whole plant at the right. Red arrows at the bottom left
  (~(90, 388)) and right (~(545, 388)) page through entries (not clicked).
- Six category buttons below the screen as in §7.2.

### 7.5 Email

A table with columns **From**, **Subject**, **Date**, **Read** (headers at y ≈ 78), striped
green rows (y 90–370) with a scroll bar at the right, and a text strip below (87–553 ×
375–395). Empty during the tour (no email arrived in about four game years).

### 7.6 Budget

"Budget For Year N" (N = 2 in the second year), "Balance from last year $13,950". Two columns:
**What you've spent** (Plants, Animals, People Stuff, Total Spent) and **What you've earned**
(Tax Revenue $4,000, Park Revenue, Eco Awards, Total Earned). Bottom bar: "Current Money
Available $17,950". No controls seen.

### 7.7 Park Information

Leaf background. Fields: Name ("Ranger Tes"), Level ("Skink Class"), Climate Type ("Continental
Warm"), Minimum Temperature (-10), Annual Rainfall (35). Three buttons:

| Button | Rectangle | Centre |
|---|---|---|
| Population Graphs | 102–240 × 298–362 | (170, 330) |
| Park Census | 262–376 × 298–362 | (318, 330) |
| Change Park Location | 396–533 × 298–362 | (464, 330) |

**Population Graphs**: five slot buttons "Species 1" … "Species 5" with colour tabs (red,
orange, yellow, green, blue) at x 88–235, centres y = 151, 194, 237, 280, 323; a black graph
(268–525 × 130–328) with green grid, y axis 0–10, x axis "12 Mo. ago … Now"; "Select the number
of years to graph" buttons **1** (288, 377, selected, red frame), **5** (346, 377), **10**
(404, 377), **50** (462, 377), **100** (517, 377). Clicking a slot opens a list over the graph
("(NONE)", then the species in the park); picking one puts its name on the slot. A back button
(blue book) at the bottom left (110, 374) returns to Park Information; a printer icon at the top
right (530, 93) (not clicked).

**Park Census**: lists **Plants** and **Animals** with counts ("American Elm (1)", "Tree
Squirrel (1)"), each with a scroll bar; legend at the bottom: skull "I'm starving", red mouth
"I'm being overeaten". Back (110, 374) and printer (530, 93) as above.

**Change Park Location**: the climate map of §4 with gauges, current region highlighted; back
(107, 371) and a **Change** button (525, 371) (not clicked).

### 7.8 Name That Song

Set-up page: "Number of players: 1" with a one-bird button (210, 222) and two-bird button
(210, 292); "Difficulty Selected Easy" with a two-note button (425, 222) and four-note button
(425, 292); selected options are red, others blue; **Play** (318, 357).

A round: "Round 1", "Max Score This Round: 6", "Player 1 Score 0" (red, top right); a **Play
Song** button (bird silhouette with notes, (320, 160)); three bird cards with name plates and
**Hint** buttons below them: left (180, 265) / hint (180, 340), middle (320, 280) / hint
(320, 358), right (448, 265) / hint (448, 340). Clicking the right bird scored 6 and started
round 2 with three new birds.

## 8. Menus (computer screen)

| Menu | Items (y of each item; x ≈ title x + 10) |
|---|---|
| Park | Minimize (30), — , New (58), Open... (76), Save... (95), — , Page Setup... (121), Print... (139), — , Exit (166) |
| Disasters | Fire (31), Kudzu (49), Garbage Dump (67), Alien Invasion (85), — , No Disasters (112) |
| Options | Pause Simulation (31), — , Sound Off (58), Background Sounds Off (76), — , Rizzo Off (103) |
| About | About SimPark... (30) |

- **Park > New**: message box (§10.1); Yes goes to the name and difficulty screen (§3).
- **Park > Save...**: Save dialog (§10.2); saving "TOUR" wrote `C:\SIMPARK\TOUR.prk` (21,296
  bytes for a small park).
- **Park > Exit**: message box (§10.5); No quits the game.
- **Options > Pause Simulation**: the date stopped (stayed "Jul '04" for 90 s); choosing it
  again resumed. The item's text and check mark didn't change.
- **Disasters > Fire**: no dialog; effects not followed up. Other disasters, Minimize, Open,
  Page Setup, Print, Sound/Background/Rizzo Off: not tried.
- **About SimPark...**: §9.

## 9. About box

Over the computer screen: SimPark logo (wooden sign) top left, a campfire picture of animals
(bear, moose, deer, wolf) at the left, and a green panel at the right (315–560 × 60–420) where
"SimPark ©1996 Maxis, Inc." is followed by credits scrolling upward with fading ("Designed and
Produced by: Roxy Wolosenko and Claire Curtin", "Lead Windows Programming: Ed Nanale", ...).
**OK** rock (190, 385) closes it.

## 10. Dialogs

All are Windows-style dialogs placed at the top left of the screen with their title bars cut
off above the top edge.

1. **Give up?** "Are you sure you want to give up the current game?" **Yes** (147, 61), **No**
   (220, 61).
2. **Save**: "Save in: SIMPARK" folder list (shows DATA), File name field (200, 189), type
   "Saved Parks (*.prk)", **Save** (372, 189), **Cancel** (372, 218). Typing a name and Return
   saves.
3. **Open** (Play a Saved Park): "Look in: SIMPARK", lists DATA and the `.prk` files, File name
   field (~(210, 189)) pre-filled with the first park, **Open** (360, 189), **Cancel** (360,
   218). Return opens.
4. **Tutorial error**: warning icon, the message quoted in §2, **OK** (180, 70).
5. **Save before leaving?** "Do you want to save your game before leaving SimPark?" **Yes**
   (75, 61), **No** (172, 61), **Cancel** (270, 61).

## 11. Other things seen

- Time passes in the park view and in the computer. A game month took roughly 15–40 s (no speed
  setting found); the panel changed month on its own and the budget year started in January.
- An animal (Tree Squirrel) arrived in the park by itself within the first two years.
- Planted saplings grew visibly within a few game months.
- While the computer was open, an animated cartoon character (green, red shirt) slid in at the
  left edge (x 0–60, y 145–335) and disappeared within 2 s; not identified.

## Not reached yet

Email messages (none arrived), Rizzo's appearances, the net and microphone in use on animals,
People Stuff placement (paths), the other disasters, Easy/Hard starting money, negative money,
the certificate and promotions, Page Setup/Print, Minimize, and the "Rizzo Off" option.

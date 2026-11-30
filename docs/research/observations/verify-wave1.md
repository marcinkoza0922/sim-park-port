# Verification of the wave 1 specs (O2)

> Observed in the reference install (patched `SIMPARK.EXE` 1.0, windowed, Wine 11.22 in headless
> gamescope), task O2, 2026-11-30. Implementation-side observation only: nothing here comes from
> the game's code. Screenshots, recordings and extracted comparison sprites were kept outside the
> repository (`~/simpark-reference-o2/`) and deleted afterwards.

Checks the "How to verify" items of [`clock-and-money.md`](../behaviour/clock-and-money.md) (R1),
[`park-rendering.md`](../behaviour/park-rendering.md) (R2),
[`interface.md`](../behaviour/interface.md) (R3) and [`objects.md`](../behaviour/objects.md) (R4).
Each contradiction is also a question in the "Questions from implementation" section of the spec
concerned.

## Method

- **Install and sessions.** `SIMPARK_REF=~/simpark-reference-o2`, built with `ref-driver setup`.
  Two sessions, 41 minutes in all, under the single-instance lock then in force.
  - Run A: Easy, Continental Cool, a 340 s timed run from the park view opening, continued for
    about six game years of placement, removal and menu tests.
  - Run B: restarts for the start-up checks, then a Medium park (Mountain) and a Hard park.
- **Timing.** A background loop took a screenshot about every 0.37 s, named by its Unix time
  (run A, 815 shots). Each was read with `ref-driver read --image`, giving the date and money.
  Later checks used a loop calling `ref-driver read` every 0.25 s. Every `ref-driver` action was
  logged with its Unix time. Times below are seconds after the click on Start in the map-choice
  screen, unless stated.
- **Weeks.** The date shows only the month, so weeks were timed from things that change at known
  steps: the season icon, the vegetation look (mean colour of a box around each planted plant),
  and the snow on bare ground (share of near-white pixels in a 300 × 100 patch of bare land).
- **Sounds.** The game's null sink was recorded with `parec` (22,050 Hz mono) during the
  sessions. Each logged action was matched against every `SOUNDZ.SPD` sound, and against
  `RIZZO.SPD` voice clips for the microphone. The method is normalised cross-correlation of the
  sound's first 0.4 s over the 1.6 s after the action. Matches are reported as sound number and
  score; scores of 0.5–1.0 are clear, and other sounds score below 0.4.
- **Colours and sprites.** Pixel colours were read from screenshots. Sprites were compared by
  extracting them with `park-tool extract`, re-colouring them with the master palette read
  blue-green-red, and searching the screenshot for an exact match of every opaque pixel.
- **Origin readout.** The park map's magenta rectangle gives the view origin. From R2 §12, its
  top-left is at (320 + 1.25 (*ox* − *oy*), 55 + 1.25 (*ox* + *oy*)), which resolves the origin to
  about one tile. Scroll tests read the origin this way before and after a held compass press.

## R1: clock and money

| # | Item | Verdict | Evidence |
|---|---|---|---|
| 1 | Week length, 20 s month | **confirmed** (two exceptions, Q9) | Run A: 13 month changes. 11 months took 19.88–21.01 s, mean 20.39 s. The readings are 0.37 s apart, and frames are 125 ms, so a week of 5 s plus up to one frame fits. Later checks: Jan '06 20.3 s, Jun '00 (Hard) 20.5 s. Week boundaries: every icon, vegetation and snow change fell on a 5 s grid from the month change, within the sampling interval (items 9, 10). Exceptions: Apr '01 took 22.65 s and May '01 33.20 s, with no input. Rizzo was on screen in May '01 for about 10 s (252–262 s). |
| 2 | First date and first changes | **confirmed** | New parks showed `May '00`. `Jun` appeared 16.5 s (Easy) and 18.0 s (Hard) after the Start click, within 14.5–19.5 s; `Jan '01` at 159.4 s (expected 155–160 s). Only two samples of the start delay. |
| 3 | Starting money, year-0 panel | **confirmed** | Easy $15,000, Medium $10,000, Hard $5,000 on the first readings. Easy panel in Jul '00: "Budget For Year 0", Balance from last year $0, Tax $0, Park Revenue $15,000, Eco Awards $0, Plants $215 (what was bought), Total Earned $15,000, Current $14,785. O1's tour said the panel showed "Year 2" in the second year, which was wrong. |
| 4 | Year-end | **confirmed** | Easy, no visitors: $14,785 in Dec '00, $19,785 in `Jan '01`. The panel then read "Budget For Year 1", Balance $14,785, Tax $5,000, Park Revenue $0, and all spending lines $0. Later, with one visitor seen in the park, money rose by exactly $5,010 at Jan '04, Jan '05 and Jan '06. That is 5,000 + 10 × 1, but the head-count was inferred, not counted. |
| 5 | Spending lines, no refund | **confirmed** in part | Deducted at once: trees $50, Bluebell $15, Cattail and Water Lily $15, Mallard $50, Deer and Bison $100, Box Turtle $50, Swingset $100, paths $50, Water $100. The Plants line matched the plant spending. The Animals and People Stuff lines weren't read after buying. Bulldozing paths, flowers, a lily and a swingset, and netting a bison, changed no money. |
| 6 | Too little money | **confirmed** | Hard park drained to exactly $0 with paths; money never went below 0. At $0, a $50 tree click played 20065 (0.69–0.73) and placed nothing, on free land and on path tiles alike, so price is checked before the tile. A $50 path click was silent. A second 20065 within 1.6 s of the first was not heard. |
| 7 | WARBUCKS | **confirmed** | $38,175 → $100,000, $105,010 → $100,000, $0 → $100,000. No message box, on-screen text or sound was seen (the spec mentions "Wow! So much money!"). |
| 8 | Pause | **confirmed** | Options > Pause Simulation, 2 s into Dec '05, for 32.0 s: the date stayed `Dec '05`. While paused the menu item had a check mark (O1's tour said it didn't). Dec '05 lasted 57.2 s, which is 32.0 s paused plus 25.2 s running: 20 s plus a restart delay under 5.2 s. |
| 9 | Season icon | **confirmed** | Changes after the month change: Jun→sun 10.3 s, Sep→maple 11.0 s, Dec→snowflake 10.2 s, Mar→leaf 10.2 s. Steps *t* = 22, 34, 46, 10, shown with the date change of that step. |
| 10 | Vegetation, Continental Cool | **confirmed** | Predicted from the month changes, with a week's climate update about 0.5 s after the previous date change. Autumn (*t* = 30): predicted ≈67.5 s, seen 67.7–68.1 s. Winter (*t* = 35): ≈92.9 s, seen 93.3–93.6 s. Green (*t* = 17): ≈248.8 s, seen 250.7–251.1 s, inside the long month of item 1. |
| 11 | Free-unit quirk | **unreachable** | Needs a gift email. One email arrived (the mail flag flashed, sound 20084) but wasn't opened. Gifts can't be triggered. |
| 12 | Bonus timing | **unreachable** | Needs a promotion, and none happened in about six game years. |
| 13 | Clock with PDA, dialog, background | **answered in part** | **PDA open:** the clock runs. PDA open 45 s from 2 s into Feb '06: on closing it read `Apr '06`, and `May` came at the time the 20 s rhythm predicted (within 0.2 s). **Save dialog** (Park > Save..., 32 s, then cancelled): the clock stopped. Jun '06 lasted 52.4 s, which is 20.4 s running. Same for the first-week Exit box (Medium park). **Window in the background:** unreachable here, since headless gamescope had no second window to give focus to. *Later (task 2G, 2026-11-30), with `ref-driver focus-out`/`focus-in`:* the clock **stopped** while the game was in the background (May '00 held for 33 s) and resumed after `focus-in`. Wine's own traces confirmed the game was deactivated and reactivated. |

Also seen: money and date are redrawn at once when they change (the first reading after each
placement showed the new balance).

## R2: park view rendering

| # | Item | Verdict | Evidence |
|---|---|---|---|
| 1 | Palette order | **confirmed** | The planted American Elm sapling, re-coloured from sprites 5001 (summer), 6001 (autumn) and 7001 (winter) with the palette read blue-green-red, matched the screenshots on 100% of opaque pixels (2,702, 2,702 and 2,140). Read red-green-blue: 2–5%. The compass (sprite 8) and the PDA frame (`COMPUTER.SPD` sprite 300) also match exactly. |
| 2 | System colours | **confirmed** | Footprint outline pixels are exactly (255, 255, 0). The park map's rectangle is exactly (255, 0, 255). On the map, paths are (0, 0, 0) and a visitor (255, 255, 255). |
| 3 | Seasons | **confirmed** (evergreen part unchecked) | Elm sapling: autumn sprite from *t* = 30, bare winter sprite from *t* = 35, green again at *t* = 17. Alder sapling stayed green through autumn, as it has a winter sprite but no autumn one. Snow on bare ground came in three steps at 108.8 s, 123.9 s and 139.6 s (*t* = 38, 41, 44 by R1's cold-level formula: predicted 108.9, 124.3, 139.7 s). It went in three steps at 185.3 s, 200.8 s and 215.8 s (*t* = 5, 8, 11: predicted 185.3, 200.9, 215.9 s). Covered pixels: 2.4%, 4.3%, 10.7%. A dug pond had no snow in December. The Black Spruce died at *t* = 34 (drawn bare), so evergreens weren't checked. The "snow over the date panel" in O1's tour is bare ground showing through the panel's see-through pixels (ground colours appear inside the date box in summer too), not a separate overlay. |
| 4 | Tile geometry and speed | **contradicted** (speed, Q k) | Holding "up" for 500 ms moved the park content down 168 px, i.e. 4 steps of 42 px (shift found by exact matching of object pixels). Each step changed the origin by the table's amount in all 8 sectors (read from the map rectangle). The speed is **8 steps per second**, not 10. Read from the map rectangle: 1000 ms hold, 8 steps (3 times); 2000 ms, 16 steps; 500 ms, 4 steps (4 times, in 4 different sectors). |
| 5 | Scroll limits | **confirmed** | After holding "up": origin (−12, 0). Up-left (−1, 0) there: no movement at all. Up-right (0, −1): 2 steps to (−12, −2), then it stopped. Holding "down" for 18 s: stopped at (119, 129). So −12 ≤ *ox* ≤ 119 and −2 ≤ *oy* ≤ 129, and diagonals don't slide. "About 2 tiles outside the north corner" holds when the *oy* limit is the one reached; here *ox* bound first. |
| 6 | Depth sorting | **unreachable** in this run | Needs a frame-by-frame capture of an animal passing a tree. Animals crossed trees, but screenshots (about 6/s) didn't catch a clean pass. |
| 7 | Visitor mirroring | **unreachable** in this run | Only one or two visitors at a time, and none was caught walking both diagonals. |
| 8 | Visitor colours, BEAUREGARD | **unreachable** in this run | Not attempted for lack of visitors and time. Needs a park with many visitors (structures and paths) and close-up shots. |
| 9 | Hidden layers | **confirmed** | Trees switched off on the park map: in the view, the trees were replaced by sprite 3300 (exact match), and the overview's tree pixels (index 163) went from 13 to 0, with flowers unchanged at 170. |
| 10 | Overview colours | **confirmed** (by colour set, not pixel by pixel) | Every pixel in the 320 × 320 map area was one of the expected colours: background 93 (51,200 px), land 116, shallow 186, deep 212, flowers 227, trees 163, paths black, fire 143, mammal 39, bird 41, visitor white, rectangle 253. No model of the park was available to compare pixel by pixel. |
| 11 | Map edge | **confirmed** | At the scroll limits, off-map tiles matched sprites 3400, 3401 and 3402 exactly. Each was found both unmirrored and mirrored in different places. Which side each sat on wasn't tabulated. |
| 12 | Water edges | **confirmed** in part | The Water tool turned land to shallow, then deep (third click on deep: nothing, no charge). Deepening a tile turned its four edge-neighbours shallow, and bulldozing it back to land worked. The edge-mask sprite choice wasn't compared tile by tile. |

Also seen:

- **No edge scrolling** (R2 §11): the pointer held 3 s at x = 639, x = 0, y = 0 and y = 479 moved
  nothing. This contradicts O1's tour ("scrolling also happens when the pointer rests at a screen
  edge"); the spec is right.
- **Park map position:** the panel's border colours are exactly R3's: outer #2B1B13 at x = 155,
  inner #775343 at x = 156, fill #E7E3C3.
- **Rizzo's box:** when Rizzo appeared at the left edge, his rectangle had a noisy, wrongly
  coloured background. This may be a Wine or palette artefact; R10 should say what it should look
  like.

## R3: interface

| # | Item | Verdict | Evidence |
|---|---|---|---|
| 1 | Logo and skip | **confirmed** | Logo from window-up to 2.03–2.09 s; main menu at 2.25–2.35 s. A key (space) pressed 0.4 s in: menu at 0.81 s. A click 0.4 s in: menu at 2.25 s, so clicks don't skip. No title image was caught between logo and menu. |
| 2 | Main menu hover, silence | **confirmed** | The hovered label turns from #FFFF8F to #7B0707. Clicking "Start a New Park" produced no game sound; the first sounds came on the name screen. |
| 3 | Name screen | **confirmed**, one wording error (Q18) | Typing 20 letters stopped at "Ranger ABCDEFGHI", 16 characters including "Ranger ". Each typed key plays 20072 (0.98). Backspace deleted one character (deleting to empty wasn't tried). Enter did nothing. Easy/Medium/Hard play 20068 (0.92–0.98), and only the clicked label turns **dark red** (123, 7, 7), index 56. The item and the body text say "dark blue". After Park > New the name was reset to "Ranger " but the previous difficulty (Medium) stayed selected. |
| 4 | Location screen | **confirmed** | Semi-Arid preselected. A click in the ocean did nothing. A region click plays 20073 (0.79). Continental Cool: label near (400, 155), gauges 30 in/yr and 70/−20 °F. The other regions' labels and gauges are in O1's tour and agree. |
| 5 | Map choice | **confirmed** | New map gave a different terrain each time. Back returned to the location screen with Continental Cool still selected. Next and Start Game play 20043 (0.85–0.99), Back 20044 (0.93). The 20074 for New map wasn't captured: the recording was silent then (see Tooling). |
| 6 | Park view positions | **confirmed** | Exact sprite positions in the screenshot: compass (547, 8), panel (8, 8), season icon (11, 11), Trees button (11, 80), People Stuff button (11, 356), Net button (587, 126), Computer button (587, 310). First date `May '00`; season icon by month as R1 item 9. |
| 7 | Compass sectors and speed | **contradicted** (speed, Q15) | All 8 sectors step the origin as tabled (up, up-left, up-right, right, down-right, down, down-left, left). Speed is 8 steps/s, not 10 (R2 item 4). Holding plays 20001 (0.94–1.00). |
| 8 | Eye | **confirmed** | Click: both columns and the card strip vanish, and sprite 9 (an eye with closed lids) is drawn at (579, 39). Click again: everything returns and sprite 9 is gone. So sprite 9 shows while the panels are hidden, which settles that open question. Sound 20015 (0.95). |
| 9 | Cards | **confirmed**, with two contradictions (Q16, Q17) | 10 cards a page; page arrows dark green when active and pale when not; tooltip "Name ($price)". The tooltip appears at once, without O1's ~1 s delay. Page buttons play 20013, card clicks 20014. **Frames** are green, **yellow** and **red** on screen. Sprites 3101 and 3102 read blue-green-red are yellow (255, 231, 0) and red (215, 0, 0), not cyan and blue (Q16). **Order:** tree page 2 reads Loblolly Pine, Magnolia, Palm, Ponderosa Pine, Quaking Aspen, Red Maple, White Fir, White Oak, White Pine, **Sycamore**, so Sycamore isn't in name order (Q17). Birds and mammals seen were in name order; People Stuff in table order. |
| 10 | Tool sounds | **confirmed** | Category, Net, Bulldozer, Microphone, Park Map 20010 (0.6–0.98, also when re-clicked); Computer 20022 (0.86–0.99); PDA tab 20029; layer button 20011 (0.95); plant 20023; animal 20024; structure and path 20025; Net catch 20026 (0.79–0.88); bulldozer and water 20027; refused 20065; new mail 20084. The show/hide light makes no sound. Bulldozing a fire: fire stays, no sound. The Garbage Dump wasn't tried. |
| 11 | Menu bar, Print Certificate | **confirmed** | The menu bar appears with the pointer at y = 0–2. The Park menu at Skink Class: Minimize, New, Open..., Save..., Page Setup..., Print..., Exit, with no Print Certificate. |
| 12 | Park map | **confirmed**, one contradiction (Q19) | Map image at (160, 55)–(480, 375), panel border at x = 155, seven layer buttons, a click outside closes. A layer turned off on the map stays off in the view. **But** the left column follows it: its light turned red and its button image changed to the hidden one. The spec's "possible quirk" (left column not updated) doesn't happen. |
| 13 | PDA | **confirmed** | Frame sprite 300 matches exactly at (32, 2) (border pixels, 100%). First opening shows "Welcome, Ranger ABCDEFGH." / "Select a menu function." Reopening returns to the last page (Budget). A click outside closes it. The Budget (393, 44) and Park Information (467, 44) tabs work. |
| 14 | WARBUCKS | **confirmed** | See R1 item 7. |
| 15 | Ctrl+V | **confirmed** | A box "Version 1.0000" with OK at the top of the screen. |
| 16 | Indices 0, 253, 255 | **confirmed** | Black (paths on the map, tooltip text, text shadow), magenta (map rectangle, selected-card outline), white (tooltip box, visitor on the map). |
| 17 | Text shadow | **confirmed** | "What is your name?": all 498 label pixels whose up-left neighbour isn't text have black there. Down-right: 34 of 498. |
| 18 | Microphone, ambient calls | **confirmed** (calls not timed) | Microphone on a Bluebell: 20010 at 0.34 s, Rizzo clip 28077 (the Bluebell name, 0.74), then clip 2913 (group 2900, 0.88) at about 1.8 s. A first click on the same plant gave only 20010. Ambient calls heard: 21103, 21127 (Tree Squirrel), 21135, 21139, 21141, 21142, 21144, 21146. The interval between calls wasn't measured. |
| 19 | Map corners | **confirmed** | Clicks at the top (320, 60), left (165, 215), right (475, 215) and bottom (320, 370) of the diamond: the rectangle was centred on the pointer and hung outside the map image (e.g. y 47–73, x 156–174). There is no clamp, and the view showed the matching corner of the park. Only clicks were tried, not drags. |

Also seen:

- Exit during the first week shows "Are you sure you want to exit SimPark?" with Yes and No.
- The Park Census sub-page button plays 20047.
- Rizzo slid in at the left edge twice in about six years.

## R4: objects and placement

| # | Item | Verdict | Evidence |
|---|---|---|---|
| 1 | American Elm | **confirmed**, census name contradicted (Q18) | On land: −$50 and 20023, and the placed sprite is exactly 5001, the "Am Elm (sap)" image. The census (PDA > Park Information > Park Census) never listed "Am Elm (sap)", only "American Elm (n)". Elm on water wasn't tried; other refusals are in item 2. |
| 2 | Cattail, Water Lily | **confirmed** | Cattail on land: 20065 (0.68), no charge. Cattail on shallow water: placed, −$15, 20023. Water Lily on shallow water: 20065 (0.85), no charge. Water Lily on deep water: placed, −$15, 20023. |
| 3 | Mallard Duck | **confirmed**, census contradicted (Q18) | On land: a flying mallard. On deep water: a swimming duck (the water form), −$50 and 20024 each. The census showed only "Mallard Duck (3)", never "Mallard (water)". |
| 4 | Swingset footprint | **confirmed** | 2 × 2 yellow outline (x 240–399, y 147–230 for the pointer at (330, 200)): the pointer's tile is the bottom corner, and the footprint extends up-left (−*x*) and up-right (−*y*). Over a Bluebell patch: no placement, no sound, no charge. |
| 5 | Path to entrance; bridges | **confirmed** | Paths next to the swingset stayed unjoined until one was laid on the tile anchor + (0, 1) (the record's entrance offset). That tile drew a path joined toward the swingset and its path neighbours. Paths on shallow and deep water drew bridges: a junction platform where two joins meet at an angle, and planks along each axis. |
| 6 | Bulldozer | **confirmed** | Path, Bluebell, Water Lily and Swingset each disappeared with 20027 (0.67–0.97) and no refund. On the emptied deep tile: deep → shallow (20027), shallow → land (20027), then land: nothing and no sound. Fire: nothing, no sound. Dead tree and bench not tried. A bulldozer drag cleared plants along its path. |
| 7 | Net | **confirmed** | Net on a just-placed Bison: 20026 (0.79), and it was gone. Net clicks on a fast-moving deer also gave 20026. Net on a tree: nothing, no sound. |
| 8 | Water under a structure | **confirmed** | Swingset placed on cleared land, then Water on its pointer tile: the swingset vanished, the tile became shallow water, −$100. |
| 9 | Squirrel arrival | **unreachable** as specified | A Tree Squirrel appeared in the census within four years of planting an elm (also in O1's tour), but other plants and animals were around and the arrival wasn't timed. Needs a park with a single elm watched for weeks. |
| 10 | Elm growth timing | **unreachable** in this run | Needs a 5-year watch of one tree; about 4 minutes of real time per game year. |
| 11 | Tropical card ratings | **unreachable** in this run | Not run: the second instance slot was taken by other tasks when this was attempted. |
| 12 | Gift units | **unreachable** | As R1 item 11. |
| 13 | Re-clicking tools | **confirmed** | Re-clicking the active category button dropped the tool and closed the strip. Re-clicking the Bulldozer played 20010 again, and the next click still bulldozed. |

Also seen:

- Planting on a burnt tile (Charred Ground, a fixed object) failed silently.
- People Stuff cards are in table order with Merry-Go-Round absent at Skink Class.
- Paths laid next to each other join into continuous path sprites.

## Summary of contradictions

| Spec | Question | Contradiction |
|---|---|---|
| R2 | Q (k) | Compass scrolling is 8 steps per second, not 10. |
| R3 | 15 | Compass scrolling is 8 steps per second, not 10. |
| R3 | 16 | Card frames 3101 and 3102 are yellow and red on screen, not cyan and blue. |
| R3 | 17 | Sycamore is the last tree card, after White Pine, so the cards aren't in name order. |
| R3 | 18 | The selected difficulty label is dark red (index 56, #7B0707); the text says "dark blue". |
| R3 | 19 | Turning a layer off on the park map does update the left column (red light, hidden button image). |
| R4 | Q16 | Card frames are yellow and red, not cyan and blue. |
| R4 | Q17 | Sycamore is out of name order. |
| R4 | Q18 | The census lists "American Elm" and "Mallard Duck", never "Am Elm (sap)" or "Mallard (water)". |
| R1 | 9 | Two months ran long (22.7 s and 33.2 s) with no input; Rizzo was on screen for about 10 s in the longer one. |

O1's screen tour is also wrong on four points: edge scrolling, the tooltip delay, the pause check
mark and the budget year number.

## Tooling notes

- **Muted sink.** The null sink came up **muted**, apparently restored from an earlier sink of the
  same name. The monitor then records silence. Fixed with `pactl set-sink-mute <sink> 0`.
  `ref-driver start` should unmute its sink.
- **Stream moved off the sink.** During session 1 the game's audio stream was moved by PipeWire
  from the null sink to the desktop's HDMI output when the default sink changed. The game was
  audible on the speakers and the recording went silent until
  `pactl move-sink-input <id> <sink>`. Loading the null sink also made it the desktop's default
  sink while it existed. The game's stream should be pinned to its sink (for example a stream
  property that forbids moving it), and the default sink left alone.
- **Features worth adding to `ref-driver`:**
  - `record`: capture the sink to a WAV with a start timestamp, and match game sounds per action.
  - Interpolated `drag`: today a drag sends few motion events, so a path drag across the screen
    lays about 5 tiles.
  - Reading the view origin from the park map rectangle.
  - A burst screenshot mode (≥ 8/s) for animation, depth-order and mirroring checks.
  - A way to take focus away from the game window, for R1 item 13.

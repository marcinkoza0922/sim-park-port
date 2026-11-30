# M4 side-by-side comparison (O3a)

> Observed 2026-11-30 by task O3a (wave 2), on the implementation side: both games were run and
> compared, nothing comes from the original's code. Reference install
> `SIMPARK_REF=~/simpark-reference-o3a` (patched `SIMPARK.EXE` 1.0, windowed, Wine in headless
> gamescope); the port at commit `8e73980` (`park-game`, `park-sim`, `park-render` of wave 2).
> Screenshots, recordings and extracted sounds were kept in `~/simpark-reference-o3a/work/`,
> outside the repository, and deleted once described.

Compares the M4 scenario of [`parallel-work.md`](../../design/parallel-work.md) ("Wave 2",
"Goal (M4 exit)") in `park-game` and in the original, and checks `sim-harness`'s M4 script.
It builds on [`verify-wave1.md`](verify-wave1.md) (O2) and doesn't repeat its checks.

## Method

- **One scenario, two drivers.** The same inputs, in `ref-driver`'s verbs, were sent to the
  original live and to `park-game --script FILE --out DIR` (headless, seed 1). The port's script
  was generated from the reference's action log, so each click happens at about the same time
  after the click on Start Game in both games (within about 1.5 s: a headless click takes
  120 ms of shell time, move + press + release, which the generator counted as 80 ms).
- **Date and money.** Reference: `ref-driver sample --every 1 --duration 420 --shots`, started
  4 s after the Start click. Port: a `shot` every second of shell time from 4 s to 424 s. The
  port's panel uses another font (Liberation Sans), so its frames were read with a second
  `ref-driver` root holding templates learned from the port's own frames (`learn --labels`),
  and by eye where snow speckles merged glyphs. A second port run without clicks gave the exact
  month boundaries.
- **Seasons and snow.** For every frame of both runs: green and orange pixel counts in a box
  around one American Elm sapling (both games put it on the same screen pixels), the share of
  near-white pixels in a strip of bare land (x 80–540, y 360–405), and a checksum of the season
  icon.
- **Pixels.** `park-game`'s `shot_diff` example on frames taken at the same second of both runs.
- **Sounds.** The reference's null sink recorded with `parec` (22,050 Hz mono) around single
  clicks, 2 s apart, and matched against every sound of `SOUNDZ.SPD` group 20022 (extracted
  with `park-tool extract sounds`) by normalised cross-correlation, as O2 did. Scores 0.6–0.96
  are clear matches, unrelated sounds score below 0.25. The port's sounds come from
  `--trace` (every sound started, by number).
- **View origin.** Read from the park map's magenta rectangle: its top-left is at
  (320 + 1.25 (*ox* − *oy*), 55 + 1.25 (*ox* + *oy*)), the diamond's top corner being (320, 55).
  (`verify-wave1.md` gives 160 for the first constant, which doesn't fit these readings.)
- **Maps.** Both games draw their own random map; at their start origins both views were all
  land, so the same screen points could be used for every placement.

## Scenario

Times are seconds after the click on Start Game in the reference (the port's are the same
within about 1.5 s).

| Time | Action (screen point) |
|---|---|
| — | Start a New Park, name "M4", **Easy**, **Continental Cool**, the first generated map, Start Game |
| 8.6 | Trees category (32, 101) |
| 22.5–23.6 | American Elm card, then planted at (300, 200), (360, 230), (250, 260) |
| 27.1–39.2 | People Stuff, page down, Bench card, Bench at (450, 300) |
| 47.0–47.4 | page up, Dirt Path card, paths at (480, 335) and (520, 356) (the bench's entrance side, +*x*) and (400, 335) (its +*y* side) |
| 56.4–66.4 | Bulldozer; the +*y* path; an elm at (305, 195) and, after that did nothing, at (306, 170) |
| 81.0 | Bulldozer on the elm planted at (250, 260), clicked at (255, 255) |
| 97.5–99.8 | three more elms; an elm on the path tile (520, 356) and on the bench's tile (440, 314) |
| 115–162 | more elms on land, on the path tile and on the bench's tile, with sound recording |
| 182–206 | Bulldozer: two elms 125 ms apart, bare land, an elm |
| 224–227 | Computer, Budget tab, close |
| to 424 | no input: the year passes (the sampler runs throughout) |
| later | compass to both scroll limits, origin read from the park map; elm on water and elm on elm with sound recording (reference only) |

## Results

| Item | Reference | Port | Verdict |
|---|---|---|---|
| Starting date, money | May '00, $15,000 | May '00, $15,000 | same |
| First month change | `Jun` 19.2–20.2 s | 15.0 s | explained (1) |
| Month length | 20–21 s at 1 s sampling; Jun '00 → Mar '01 averages 20.33 s | 20.0 s exactly | explained (2) |
| May '01 | 31 s, while Rizzo peeked from the bottom edge | 20 s | explained (3) |
| Year-end | Jan '01 at 161.2–162.2 s | 155 s | explained (1) |
| Elm, Bench, Dirt Path prices | $50, $100, $50, charged at once | same | same |
| Money after the first year-end | $19,310: balance $14,300 + tax $5,000 + park revenue $10 | $19,300 for the same purchases (`sim-harness`, below) | explained (4) |
| Budget page, year 1 | "Budget For Year 1": balance $14,300, tax $5,000, park revenue $10, eco $0, all spending $0, total earned $5,010, current $19,310 | no Budget page yet; the sim's `YearEnd` budget has the same lines with park revenue $0 | explained (5) |
| Second year-end | Jan '02 at ≈420 s: $24,320 (+$5,010) | Jan '02 at 395 s: $24,300 (+$5,000) | explained (1, 4) |
| Placed object | the sapling (sprite pixels identical to the port's) | `Am Elm (sap)` | same |
| Bench and paths | entrance on +*x*: the two +*x* paths join each other and the bench; the +*y* path stays a lone patch | the same picture: frames at 75, 100 and 120 s differ only in the date and money glyphs | same |
| Bulldozer | path and elms removed, no refund, 20027 each (two clicks 125 ms apart both work); bare land: nothing, silent | same objects removed, 20027 each, no refund | same |
| Bulldozer at (305, 195) | did nothing (a point just above the elm's base) | did nothing | same |
| Elm on the bench's tile | refused, no charge, **20065** (0.94, 0.96) | refused, no charge, **silent** | **unexplained (A)** |
| Elm on a path tile, elm on an elm | refused, no charge, silent | refused, no charge, silent | same |
| Elm on deep water | 20065 (0.61, 0.73), no charge | 20065 (`Refused(Terrain)`) | same |
| Sounds of the scenario | plant 20023, bulldozer 20027 recorded; structure, path and tool sounds as O2 | 20010 tools, 20014 cards, 20013 pages, 20023 plants, 20025 bench and paths, 20027 bulldozer, 20022/20029 PDA | same |
| Seasonal sprites | sapling summer, autumn and bare winter images | the same images (same pixel counts, frame diffs only in the panel) | same |
| Season icon | sun, maple, snowflake, leaf 10 s after the Jun, Sep, Dec, Mar changes | 10 s after the same changes | same |
| Vegetation and snow vs. the date | autumn at *t* = 30, bare at 35, snow 1–3 at 38, 41, 44, snow off at 5, 8, 11, green at 17; each appears with the date of that step | the same steps, but each appears one week later, with the next step's date | **unexplained (B)** |
| Snow look | 0.3 %, 0.7 %, 2.1 % of the strip at levels 1–3, also in the panel's see-through pixels | identical pixels at each level (frame at 160 s differs only in the panel text) | same |
| Scroll limits | −12 ≤ *ox* ≤ 119, −2 ≤ *oy* ≤ 129; a blocked diagonal doesn't slide | the same, by reading the map rectangle at both corners | same |
| Corner views | map edge sprites at the top and bottom corners | identical edge sprites (the land differs: different maps) | same |
| Scroll speed | 8 steps per 1 s hold (up-left, from the map rectangle) | 10 steps per second | **unexplained (C)**, known |
| Park map view rectangle at the map's corner | drawn past the map image, over the panel and under the layer buttons | clipped to the map image, closed along its edge | **unexplained (D)** |
| Visitors | one visitor walked in July '00 (bench + path); $10 at each year-end | none | explained (4) |
| Rizzo | peeked (green hand from the bottom edge, `WAVBOT1`) at 241, 247, 259 and 265 s | none | explained (3) |

## Differences

### Explained

1. **Start delay and date change within the week.** The port starts the first week when the
   park view opens and changes the date at the end of each week; the original has a 0–5 s
   start jitter and changes the date about 4.5 s into the week (`clock-and-money.md`, "Real-time
   pacing" and "Starting and resuming the clock"; decision in `sim.md`, "Tick and week"). The
   port's dates run about 5 s ahead of the reference's: `Jun` at 15 s against 19–20 s, and
   about 7 s at the first year-end. The date sequence itself is the same.
2. **Month length.** The reference's months average 20.3–20.4 s (O2: 20.39 s), the port's 20.0 s.
   R1 gives one week as max(5 s, work time) ≈ 5 s and lets a port run each week's work at once
   (`sim.md`, "Tick and week"). A likely source of the extra 0.3 s a month is that a week can
   only start on a 125 ms frame after its 5000 ms are up; not worth reproducing for now.
3. **The long May '01 is Rizzo.** The reference's May '01 lasted 31 s, as in O2's run (33 s).
   The bottom-edge peek (`WAVBOT1`, 64 × 84 at (288, 396), a green hand on a speckled
   background in this rip) showed at 241, 247, 259 and 265 s, about 6 s apart as
   [`rizzo.md`](../behaviour/rizzo.md) §1–§2 describes for an ignored try, and the greening at
   *t* = 17 came 5 s late. `rizzo.md` §2 and `events.md` §1 say the simulation doesn't advance
   during a peek; this answers `clock-and-money.md` question 9. Rizzo is wave 3 (3G).
4. **Visitors are wave 3 (3C).** The reference had one visitor from July '00, worth $10 at each
   year-end (`clock-and-money.md`, year-end budget; `visitors.md` §10). The port has none, so
   its year-ends add $5,000 instead of $5,010.
5. **Budget page.** The PDA pages are wave 3 (3F, `pda.md`); the port's PDA opens an empty
   frame. The sim's budget lines match the reference's page (below).

### Unexplained

**A. A plant on a structure's tile is refused silently** (`park-sim`, placement). In the
reference, an elm clicked on the Bench's tile was refused three times with no charge; the two
recorded attempts both played sound 20065 (0.96, 0.94). On a path tile or on another elm it was
refused silently. The port refuses all three
silently (`Refused(Occupied)`). [`objects.md`](../behaviour/objects.md) ("Terrain and tile
states") says a tile **accepts** a type only if its level is allowed and it is not occupied land
(inside a structure's footprint), and step 4 of "Natural species" plays 20065 when the tile
doesn't accept the card; the silent refusal is for a fixed object on an accepting tile. The
port checks the level only (`place.rs`, `terrain_allows`) and treats occupied land as
`Occupied`. By the spec it should be `Terrain`: sound 20065 and a count toward the hint. The
same rule applies to animals on occupied land. To reproduce: Easy park, place a Bench, then an
American Elm on the Bench's tile.

*Resolved by 2H:* natural species now need a tile that accepts them (level allowed, not
occupied land), so an elm or an animal on a structure's tile is `Refused(Terrain)`: 20065
and a count toward the hint. A plant on a path or another plant stays a silent `Occupied`.

**B. Vegetation and snow change one week later than the date** (`park-sim`, the week). The
original runs a week's climate update at the start of the week, about 0.5 s after the previous
date change, and the step increment at its end (`clock-and-money.md`, "Order of events in one
week"; O2 items 9–10). So the look for step *t* shows while the date is still *t*. The port
runs the whole week, climate update included, on the week's last tick together with the
increment, so the look for *t* first shows with the date of *t* + 1, and for the 40 ticks of
step *t* the sim still holds the *t* − 1 state (`sim-harness` shows `step 35 Sep '00 w3 veg
Autumn`, `step 36 Oct '00 w0 veg Winter`). Visible effect in Continental Cool: the trees go
bare while the panel says Sep '00 in the original and Oct '00 in the port; snow level 3
arrives with Dec in the original and a week into Dec in the port. `sim.md` lets the date
change timing differ, but this shifts the state itself against the calendar. A fix that keeps
"all at once": at the end of week *t* − 1, increment the step, then run week *t*'s climate
update at once (the rest of the week's work stays at its end).

*Resolved by 2H:* the week's last tick now runs the passes, the step increment and the
year-end, then the next week's climate update at once; a new park runs its first climate
update when it starts. A headless `park-game` run of a Continental Cool park (trace lines,
and a frame) shows autumn from Aug '00 week 2 (step 30) and bare trees from Sep '00 week 3
(step 35), each with its own date (`sim.md`, "Tick and week"). `M4_HASH` was re-recorded as
`0xaf94_1d4e_2d6e_c616`. (Since re-recorded by 2I as `0x083f_443a_60b9_eabc`: save version 3 and the final weekly pass visiting every type; the scenario's money, objects and dates are unchanged.)

**C. Compass speed** (`park-game`, compass). The port scrolls 10 steps a second (a step on the
press, then one every 100 ms, as `park-rendering.md` §11 and `interface.md` say); the
reference scrolled 8 steps in a 1 s hold, as O2 measured. Already open as
`park-rendering.md` Q (k) and `interface.md` question 15.

*Resolved by 2H:* one step per 125 ms frame (8 a second), the first still on the press
(`game-shell.md`, Other decisions).

**D. The park map's view rectangle is clipped to the map image** (`park-game`, map window).
With the view at the bottom corner (origin (119, 129)), the reference drew the magenta
rectangle at y 365–387, past the map image's bottom (row 374) and under the layer buttons,
open where the buttons cover it; at the top corner it reached y 38, above the panel. The port
draws `view_rect(...).intersect(map)`: a closed rectangle cut at the image's edge (y 365–374).
O2 saw the same overhang (`verify-wave1.md`, R3 item 19). To reproduce: scroll to a corner
and open the park map.

*Resolved by 2H:* the rectangle is clipped to the park view, not the map image; the layer
buttons are drawn over it (it shows only through their see-through pixels). At (119, 129)
it starts on row 365 and runs on past row 374 under the buttons.

## sim-harness M4

`sim-harness m4` (seed 1996, Easy, Continental Warm; `crates/sim-harness/scripts/m4.sim`) was
run twice with `--out`: the two outputs are byte-identical, and the final hash is
`e3a874fb87307abd` both times, equal to `M4_HASH` in `tests/m4.rs`. `--record` then `replay`
of the log gave the same hash.

A `sim-harness` script with the reference's purchases (9 elms, the bench, 3 paths, one path and
two elms bulldozed, all before Jan '01, Easy, Continental Cool) gives `money 14300` in Dec '00,
budget `last-year 0 tax 0 park 15000 eco 0 plants 450 animals 0 people 250` (year 0, as O2's
year-0 panel), then `YearEnd` with balance $14,300, tax $5,000, park revenue $0 and money
$19,300: the reference's Year 1 page less the visitor's $10. It also places `Am Elm (sap)`,
joins the entrance path toward the bench (joins `0xa`), and refuses the elms on the path and
the bench `Occupied` (difference A).

## Tooling notes

- **The port's date and money in headless runs.** `park-game --script` has no way to print
  the date, money or sim events at a point of the script, so the panel had to be read from
  frames with a second set of `ref-driver` templates (learned from the port's own frames; in
  winter the snow speckles merge glyphs and `learn` refuses). A script verb that prints the
  sim's date, money and the events since the last call (or `--trace` with shell times) would
  make the port's side exact. *Resolved by 2H:* `trace [LABEL]` script lines and
  `--trace-every MS` (`game-shell.md`, Testing).
- **Headless click timing.** A headless `click` takes 120 ms of shell time (move, press and
  hold, release, each followed by 40 ms); the table in `headless.rs` says press, hold,
  release, then 40 ms. *Resolved by 2H:* the table now says 120 ms (the code was right).
- **Sounds.** `ref-driver` still has no `record` (O2 asked for it); this run used `parec` and
  a throwaway correlator. Killing `parec` loses the last second or so of audio, so the last
  click of a recording needs 2–3 s of slack.
- **Origin readout.** Reading the view origin from the park map rectangle (O2's request) would
  have saved the manual formula; note the constant above.

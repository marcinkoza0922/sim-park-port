# The PDA (`park-game/src/pda`)

The PDA of `pda.md` (R11) and `interface.md` (R3): the frame with its seven tabs over the park
view, every page, and the About box with the credits. Task 3F of wave 3. The shell around it is
in [`game-shell.md`](game-shell.md).

## Requirements

- Every page of `pda.md` §1–§12, laid out at the original's absolute coordinates, with its
  sounds.
- The simulation keeps running while the PDA (or the About box) is open; pages are snapshots
  rebuilt whenever shown, except Population Graphs, which follows the game week.
- What the original keeps for the session survives new and opened parks: the page shown last,
  Identa-Species' place, the graph scale.
- Randomness (Identa-Species scans, Name That Song) never touches the sim's generator.
- Testable without game data (page logic on synthetic data) and with it (a headless flow).

## Structure

| File | What |
|---|---|
| `pda.rs` | `Pda` (the open PDA: frame, tabs, the current `Page`, the weekly refresh), `PageId`, `Session` (in `Common::pda`), `Go` (what a page asks the frame), the sound numbers. |
| `pda/adapter.rs` | Every sim read and write the pages make: `Species`/`Catalogue` (one snapshot of every type), the mailbox, `identify`, graph values and slots, `set_climate`, over the wave 3 contract, and two helpers (below). |
| `pda/widgets.rs` | PDA font numbers → the shell's fonts, `Text` (labels with word wrap and line spacing), the category bar, tooltips, the welcome page. |
| `pda/list.rs` | The scrolling list: rows, stripes, hover, scroll bar with repeating arrows. |
| `pda/rng.rs` | The PDA's generator and the random scan of `pda.md` §4. |
| `pda/identa.rs`, `pda/statement.rs` | Identa-Species: species choice, tree walking, the list and the guess, the result box; the statement's word layout and clickable phrases. |
| `pda/checklist.rs`, `pda/field_guide.rs`, `pda/email.rs`, `pda/budget.rs` | The pages of those tabs. |
| `pda/info.rs`, `pda/census.rs`, `pda/graphs.rs` | Park Information with Change Park Location; Park Census; Population Graphs. |
| `pda/song.rs`, `pda/song_page.rs` | Name That Song's rules (dealing, scoring, turns) and its page. |
| `pda/about.rs` | The About box and the scrolling, fading credits. |

`ParkScreen` holds `pda: Option<Pda>` (with `Overlay::Pda`) and `about: Option<About>`; it
routes presses, releases (Identa's answer buttons act on release; list arrows stop), updates
and tooltips to them. Each page is a struct with `press`, `draw` and, where needed, `release`,
`update`, `tip`, `week` and `leave`; `Pda` dispatches with a `match`, as `Screen` does.

## Decisions

- **Coordinates are absolute** on the 640 × 480 panel, as in the spec. In larger park views
  (D6, wave 4C), `Pda` and `About` are centred inside `Common::size` by
  `widgets::panel_offset` / `widgets::draw_centred_panel`, which translates pointer input,
  hover coordinates, drawing and returned tooltip anchors without changing page coordinates.
- **Fonts.** The PDA's numbered fonts map to the shell's Liberation Sans faces (`widgets::font`):
  0 and 3 (semibold 12) → A; 2 → B; 4 → a new regular 16; 5 and 14 (black and bold 16) → E;
  6 → C; 7 → D; 15 → F; 16 and 17 → new bold 14 and 22 (`text.rs` gained `Pda4`, `Pda16`,
  `Pda17`). Times New Roman (8–13) isn't used by any page.
- **Labels** (`widgets::Text`) follow R12's alignment rule (inset only at the aligned edges),
  split at "|", and word-wrap multi-line labels to the width − 4, keeping leading spaces and
  dropping the space at a break. Line spacing is the font height plus the label's extra.
- **Randomness**: `pda::rng::Rng`, a 15-bit LCG seeded from the sim seed, kept in the session.
  Identa-Species and Name That Song run the spec's random scan on it (same draw pattern, so
  each type is equally likely); the right guess's extra scan is kept for fidelity. The Field
  Guide's per-click draw isn't reproduced: with its own generator it has no effect.
- **Sim state the PDA reads** comes from one `Catalogue` snapshot per page build (or per
  search), built by the adapter: per type, name, category, availability, identified mark,
  graph population, own live count, max health, cause tallies, call. The email page drives
  only the `Mail` commands; what a message does (money, gifts, rentals) is the sim's.
- **Lists** (observed, see Comparison; confirmed by R13, `pda.md` questions 1–3 and 9):
  rows are filled only where complete; the track between the arrows is filled in colour *A*;
  the thumb shows only when the list scrolls. Items alternate by item index, empty rows by
  row. The checklist's items start with *B* (R13: its rows are coloured by screen position,
  which for its two lists at *y* 118 is exactly that swap). An arrow press scrolls one row at
  once; while held, the arrow gets one tick per 125 ms frame, at least 30 ms after the last
  tick or the press, and the sixth and later ticks scroll a row (a first repeat 0.65–0.78 s
  after the press, then 8 rows a second). The port takes its frames on a 125 ms grid of
  shell time: the original's frames have a phase of their own that a press can't see. A
  press on the track above or below the thumb scrolls one row, without repeating. Pressing
  inside the thumb starts a drag (recording the vertical grab offset) and pointer moves map
  smoothly across `0..=max_top` until release (wave 4C). Mouse-wheel scrolling also scrolls
  open lists (on single-list pages anywhere inside the PDA body; on Checklist and Census
  whichever column is under the pointer; and in the Save/Open file picker list).
- **Name That Song**: Play Again builds a fresh set-up, one player, Easy, as when the page
  is first built (R13, `pda.md` §10 and question 8; before 3H the port kept the choices).
- **Park Census order** (R13, `pda.md` Park Census and question 4): plants and animals are
  sorted together in type order by the census's own procedure (`census::census_order`): walk
  from the head, moving a species with a smaller count than the one after it to the end and
  carrying on from that successor, each walk to the list's current end, until a walk moves
  nothing; then the list is split into the two columns. Highest count first, ties in the order
  the moves leave them; this reproduces the reference's observed columns (a unit test).
  Before 3H the port kept equal counts in type order.
- **Census marks after a load**: the tallies' running total *U* isn't saved (R13,
  `animals.md` §13), so a census opened after a load and before the next weekly final pass
  shows no marks; the page needs nothing for it.
- **The About box** is a field of the park view, drawn over everything (the PDA included),
  with its own 100 ms scroll timer on shell time. While it is up, only OK and the menu bar
  react and typed characters are ignored; the sim keeps ticking. The credits' top line, partly
  above the panel, is in the panel's fill colour, so it isn't drawn at all.
- **Park-view timers**: the new-mail check and the ambient calls run only while neither the
  PDA, the park map nor the About box is up (`events.md` §5, `pda.md` §2). The mail flag's
  5 s check therefore runs at the first update after returning.

## Sim API

`pda/adapter.rs` is the only file that touches the sim for the PDA, over the wave 3 contract
(`sim.md`): `graph_population`, `population` (live), `tally` (*U*, predation, starvation),
`is_identified`, `is_available`, `graph_values(t, GraphYears)`, `graph_slots`, `mailbox`, and
the commands `Identify`, `Mail { id, action }`, `SetGraphSlots`, `SetClimate`. The park view
sends `SetScreen` (`Pda` when the PDA opens, `ParkView` when it closes, `Other` while the
About box is up and back to `Pda` or `ParkView` after).

Which messages ask Yes/No and their date text come from the sim (`park_sim::events::asks`,
`events::mail_date`, 3D), replacing two local helpers. Tests deliver a message with
`Sim::deliver_mail(entry)`: `tests/pda.rs` delivers "Overnight camping" (entry 72), opens
it, answers Yes ($80 into Park Revenue, the buttons go) and goes Back.

## Testing

- Unit tests on synthetic data: labels (wrap, spacing, alignment), list geometry, scrolling and
  repeat, the random scan (draw count, uniformity), the statement layout and going back by a
  phrase's level, the possible-species list, the species choice rules, checklist rows and
  order, field guide index columns and previous/next wrapping, budget lines, Park Information
  values, census order and warning marks, graph scale, points, grid, axis labels and the
  picker, Name That Song's dealing (distinct birds, no repeated answers), costs, turns and
  winner text, credits scrolling, wrapping and fading, the email date text.
- `tests/pda.rs` (player's files): into a park, a few Alders and Armadillos, then every page
  from its tab or button: Identa-Species (wrong guess, Try Again, scrolling, right guess, the
  book to the Field Guide; `Identify` reaches the sim), Field Guide next/previous, checklist,
  budget, Email (a delivered camping permit: opening it, Yes, Back),
  Park Information, Census, Population Graphs (picker, scale), Change Park Location (region,
  confirmation, a click outside the box, OK), Name That Song (a round won), closing and
  reopening on the last page, the About box (only OK closes it, the sim runs on). Sounds are
  checked against `pda.md` §12.

## Comparison with the original

Method as in `game-shell.md`: one tour (new park, WARBUCKS, two cards of every living
category planted, then every page), run by `park-game --script` and by `ref-driver` on
`~/simpark-reference-3f`, compared with `shot_diff` over the PDA body (32, 2)–(608, 477).
Results (2026-11-30):

| Page | Differing | Verdict |
|---|---|---|
| Welcome | 2.6 % | text glyphs only |
| Identa-Species, nothing to identify | 3.0 % | the message wraps one word later (font width, below) |
| Identa-Species, a tree | 3.9 % | background, picture, buttons (sprite 319 exact), list, statement, bar in place; the question wraps differently |
| Species Checklist | 1.6 % empty, 6.8 % filled | layout exact; the reference park had more animals alive |
| Field Guide index (Trees, Mammals, Birds) | 1.9–2.5 % | entry positions exact |
| Field Guide pages (Alder, Armadillo) | 3.8–4.3 % | positions exact; the reference wraps the paragraphs narrower |
| Email list | 0.8 % | the reference park had a first message (`events.md`: may arrive within seconds) |
| Email message ("Your Mother", entry 88), read list | 2.0 %, 0.5 % | header, body, buttons, tick in place; glyphs only |
| Budget | 4.1 % | text glyphs (black 24 and 16 are wider in the reference) |
| Park Information | 2.7 % | text glyphs |
| Park Census | 2.3 % | layout, stripes and track exact; a skull in the reference (no tallies here) |
| Population Graphs, picker | 3.0–3.9 % | grid, labels, slots, picker exact; data differs |
| Change Park Location, confirmation | 0.9 %, 3.1 % | map, highlight, gauges exact |
| Name That Song set-up, round | 1.8 %, 4.2 % | layout exact; the birds dealt differ |
| About box | 3.8 % | box and panel exact; the scroll phase differs |

The remaining differences are fonts: the reference runs under Wine, whose rendering of Arial
at weights 600 and 900 is wider and heavier than Liberation Sans Bold (and, by its metrics,
than Arial Bold), so its multi-line labels break earlier. Positions and line heights agree.

Found by the comparison and adopted (also put to research in `pda.md`, Questions from
implementation, and confirmed by R13): the list track fill, the unfilled partial row, the
checklist's item colours, Identa's empty list, the budget balance's vertical centring (R13:
every budget label and value is vertically centred, as the port draws them), the graph x
labels' top alignment, the years frame under its number, the email header's word positions
(91, 237, 391, 494; the original draws one string with 21, 19 and 13 spaces between the
words, which gives those positions with its font; the port keeps the four positions so its
own font's widths don't move them).

Not compared yet (need states the tour doesn't reach): the Identa result boxes, a Yes/No
message, Name That Song's game-over page.

## Open questions

- None currently open: all three PDA print buttons (*Species Checklist*, *Park Census*, *Population
  Graphs*) now emit `Go::Print` / `PdaAction::Print`, which renders the page via `Pda::draw_panel`,
  crops the 576 × 475 PDA body at `(32, 2)`, exports `<sanitised name> - <Page>.png` into
  `save_dir` (`export::pda_page`), and shows a confirmation dialog (wave 5C). Elk Ranger
  Certificate export lives in Park › Print Certificate, see [`game-shell.md`](game-shell.md).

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
| `pda/adapter.rs` | Every sim read and write the pages make: `Species`/`Catalogue` (one snapshot of every type), the mailbox, `identify`, graph values and slots, `set_climate`, `set_screen`. Stand-ins until 3S (below). |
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

- **Coordinates are absolute** on the 640 × 480 panel, as in the spec. The PDA body is centred
  in the screen, which is the panel this wave; a larger park view (D6) will need the PDA's
  input and drawing offset, not new numbers.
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
  graph population, own live count, max health, cause tallies, call.
- **Lists** (observed, see Comparison): rows are filled only where complete; the track between
  the arrows is filled in colour *A*; the thumb shows only when the list scrolls. Items
  alternate by item index, empty rows by row. The checklist's items start with *B*.
  Held arrows repeat after 300 ms, then every 100 ms (not specified); a press on the track
  pages towards it.
- **Name That Song**: Play Again returns to the set-up keeping the player count and the
  difficulty (the spec says only "back to the set-up screen"; leaving and reopening the page
  gives the defaults, as specified).
- **The About box** is a field of the park view, drawn over everything (the PDA included),
  with its own 100 ms scroll timer on shell time. While it is up, only OK and the menu bar
  react and typed characters are ignored; the sim keeps ticking. The credits' top line, partly
  above the panel, is in the panel's fill colour, so it isn't drawn at all.
- **Park-view timers**: the new-mail check and the ambient calls run only while neither the
  PDA, the park map nor the About box is up (`events.md` §5, `pda.md` §2). The mail flag's
  5 s check therefore runs at the first update after returning.

## Local adapters (until 3S merges)

`pda/adapter.rs` is the only file that touches the sim for the PDA. Stand-ins today:

| Needs (wave 3 step 0) | Stand-in |
|---|---|
| graph population (last weekly sample, stage and form sums) | live count with the same sums |
| graph values at a scale, 50 newest first | the population as the newest value, zeros |
| cause tallies (*U*, predation, starvation) | zero: no census warning marks |
| identified marks, `Identify(type)`, the identification count *I* | `Local::identified`, `identifications` (session) |
| graph slots, `SetGraphSlots` | `Local::slots` (session, not saved) |
| mailbox (id, entry, date, read, answered; asks Yes/No), `Mail { id, action }` | `Local::mail` with the flag rules of `events.md` §4.3; no money, gifts or rentals; `adapter::asks` has §4.4's Yes/No entries |
| `SetClimate(climate)` | `sim.view_mut().climate` (not a recorded command) |
| `SetScreen` | nothing |

The API the PDA needs from `park-sim` (to check against 3S):

```rust
// reads
fn graph_population(&self, t: ObjectType) -> u32;          // A[0] with stage/form sums
fn graph_values(&self, t: ObjectType, years: u32) -> [u32; 50]; // pda.md §9 table, sums
fn tallies(&self, t: ObjectType) -> (f32 /*U*/, f32 /*predation*/, f32 /*starvation*/);
fn is_identified(&self, t: ObjectType) -> bool;
fn identifications(&self) -> u32;                          // I, events.md §2 (session)
fn graph_slots(&self) -> [Option<ObjectType>; 5];
fn mailbox(&self) -> Vec<Message>;  // newest first, trimmed: id, entry, date text, read,
                                    // answered, asks (Yes/No per entry)
// commands
Command::Identify(ObjectType)
Command::Mail { id: u32, action: MailAction /* Leave, Back, Delete, Yes, No */ }
Command::SetClimate(Climate)        // the new-park climate set-up, nothing else reset
Command::SetGraphSlots([Option<ObjectType>; 5])
Command::SetScreen(..)              // PDA or About box up / park view back
```

The own live count per type, availability (`Sim::is_available`), names, categories, max
health and calls are already available.

## Testing

- Unit tests on synthetic data: labels (wrap, spacing, alignment), list geometry, scrolling and
  repeat, the random scan (draw count, uniformity), the statement layout and going back by a
  phrase's level, the possible-species list, the species choice rules, checklist rows and
  order, field guide index columns and previous/next wrapping, budget lines, Park Information
  values, census order and warning marks, graph scale, points, grid, axis labels and the
  picker, Name That Song's dealing (distinct birds, no repeated answers), costs, turns and
  winner text, credits scrolling, wrapping and fading, the stand-in mailbox flags.
- `tests/pda.rs` (player's files): into a park, a few Alders and Armadillos, then every page
  from its tab or button: Identa-Species (wrong guess, Try Again, scrolling, right guess, the
  book to the Field Guide), Field Guide next/previous, checklist, budget, Email (Yes, Back),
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
implementation): the list track fill, the unfilled partial row, the checklist's item colours,
Identa's empty list, the budget balance's vertical centring, the graph x labels' top
alignment, the years frame under its number, the email header's word positions
(91, 237, 391, 494; the original pads one label with spaces).

Not compared yet (need states the tour doesn't reach): the Identa result boxes, an open email
message, Name That Song's game-over page.

## Open questions

- Census order of equal counts (`pda.md` question): the reference shows them neither in type
  nor in name order; the port keeps type order.
- Printing (the three print buttons show their tooltips and do nothing).

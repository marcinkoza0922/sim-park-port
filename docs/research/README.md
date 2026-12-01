# Research

Knowledge about how the original game behaves, written so the implementation side can use it.
The rules are in [`../design/goals-and-constraints.md`](../design/goals-and-constraints.md#clean-room-policy);
read them before adding anything here.

- `behaviour/`: **behaviour specs** produced by research-role tasks (which may study the
  original executables). Plain-language descriptions only: no code, no internal names, no
  addresses.
- `observations/`: notes from **running the original game**: measured speeds, timings,
  reactions, reference screenshots (described, or captured by the player and kept outside the
  repo). Anyone may write these.

Research scratch material (Ghidra projects, decompiler output, addresses, notebooks, patches to
the original executable) never lives in this repository. It goes under
`~/simpark-research/<subsystem>/`.

## Research log

Every research-role task gets a row, including ones that produced no spec.

| Task | Subsystem | Binaries examined (version) | Date | Spec | Reviewed by |
|---|---|---|---|---|---|
| R0 | Display start-up (colour-depth check, palette setup); compatibility patch for the original, not a port spec | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-29 | none (patcher and README in `~/simpark-research/display-patch/`) | n/a |
| R1 | Clock and money: calendar, real-time pacing, pause, seasons and climate temperature, budget (starting money, year-end income, purchases, email money) | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-29 | [`behaviour/clock-and-money.md`](behaviour/clock-and-money.md) | spec review 2026-11-29 |
| R2 | Park view rendering: isometric grid and coordinates, terrain and edges, seasons on screen, sprite placement and depth order, visitor colours, scrolling, overview map, palette (byte order, system colours, no runtime changes), random terrain | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-29 | [`behaviour/park-rendering.md`](behaviour/park-rendering.md) | spec review 2026-11-29 |
| R3 | Interface flow and layout: start-up, main menu, new-park setup, park view controls, park map, menu bar, PDA frame | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-29 | [`behaviour/interface.md`](behaviour/interface.md) | spec review 2026-11-29 |
| R4 | Objects and placement: object-table fields, categories, art/animation/sound resolution, placement rules, costs, removal, field use in the weekly simulation | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-29 | [`behaviour/objects.md`](behaviour/objects.md) | spec review 2026-11-29 |
| R5 | Plants: health, growth, seeding, aging, death and dead-plant revival/removal, moisture, kudzu spread and start, plant contribution to the food census and insect pool | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | [`behaviour/plants.md`](behaviour/plants.md) | spec review 2026-11-30 |
| R6 | Animals: movement and turning, frame selection (`Toward`/`Away`/`Turn`/`Loop`/`Speed`/`Simple`), local foraging, insect and fish pools, fights, overpopulation, death, unhappiness record, microphone report, Net, jumping fish | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | [`behaviour/animals.md`](behaviour/animals.md) | spec review 2026-11-30 |
| R7 | Visitors and structures: arrival and arrival queue, colour sets, movement and path following, facility use (Toward/Loop/Away, EntryTile/ExitTile, LLinger), litter and trash cans, garbage and the dump link, visitor-driven disasters, microphone remarks, year-end visitor count | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | [`behaviour/visitors.md`](behaviour/visitors.md) | spec review 2026-11-30 |
| R9 | Hazards and specials: disaster scheduler and pressures, No Disasters option, fire (ignition, spread, hydrants, burn-out, Charred Ground, ambience), Garbage Dump and rats, UberGarbage, alien invasion pictures, kudzu cross-check, cheat words, disaster email links | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | [`behaviour/hazards.md`](behaviour/hazards.md) | spec review 2026-11-30 |
| R10 | Rizzo: appearance scheduler, peeks and click-to-summon, line sources and ratings, usage records, appearance sequence, dismissal, lip-sync tokens and video composition, microphone report chain, the game-clock stall, RIZME | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | [`behaviour/rizzo.md`](behaviour/rizzo.md) | spec review 2026-11-30 |
| R8 | Email, events and promotions: the two-minute evaluation and its sources, every email's trigger, Yes/No and paying messages, mailbox rules, ranger promotion criteria, new-mail flag, certificate printing | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | [`behaviour/events.md`](behaviour/events.md) | spec review 2026-11-30 |
| R11 | PDA screens: frame navigation, welcome, Identa-Species, Species Checklist, Field Guide, Email, Budget, Park Information and sub-pages (change location, census, population graphs and the population history), Name That Song, About/credits, PDA sounds | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | [`behaviour/pda.md`](behaviour/pda.md) | spec review 2026-11-30 |
| R12 | Questions from implementation, wave 2: renderer, sim core, game shell and saved parks; O2's contradictions; window focus and modal dialogs | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | answers and corrections in [`objects.md`](behaviour/objects.md), [`clock-and-money.md`](behaviour/clock-and-money.md), [`park-rendering.md`](behaviour/park-rendering.md), [`interface.md`](behaviour/interface.md), [`plants.md`](behaviour/plants.md), [`visitors.md`](behaviour/visitors.md) | spec review 2026-11-30 |
| R13 | Questions from implementation, wave 3: developed land and elm growth (plants), food-shortage halving and the saved cause tallies (animals), stale mail ratings and failed rentals (events), kudzu note and rat placement (hazards), PDA lists, census order, alignments, email header, Play Again, arrow repeat (PDA); promotion rating at *N* = 0, terrain hint after RIZME, screen between appearance steps, dismissal during the snack scene (Rizzo) | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | answers and corrections in [`plants.md`](behaviour/plants.md), [`animals.md`](behaviour/animals.md), [`events.md`](behaviour/events.md), [`hazards.md`](behaviour/hazards.md), [`pda.md`](behaviour/pda.md), [`rizzo.md`](behaviour/rizzo.md); cross-corrections in [`objects.md`](behaviour/objects.md), [`visitors.md`](behaviour/visitors.md) | spec review 2026-11-30 |
| R14 | Wave 4 observation questions: Garbage Dump and Garbage removal at health 0, pass A random-order health recovery, anchor-only dump food mark and rat attrition (hazards/animals/visitors); dismissed snack scene post-step voice wait for clip 2703 and teardown full-screen redraw (Rizzo) | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes) | 2026-11-30 | answers and corrections in [`hazards.md`](behaviour/hazards.md), [`rizzo.md`](behaviour/rizzo.md); cross-corrections in [`animals.md`](behaviour/animals.md), [`visitors.md`](behaviour/visitors.md) | spec review 2026-11-30 |
| R15 | Minor open research questions: keyboard input audit, hard-coded Park Location climate gauge layout and scaling, remaining `.PRK` fields (`EML` deleted flag, `NSPC` species flags, `CRET`/`PERS` motion/turning codes, `STAT` weekly pass phase 0–7) and load view origin, audio playback concurrency/retriggering/volumes/mono, PDA and `Park > Print...` printing | `SIMPARK.EXE` (Version 1.0000, 645,632 bytes), `DWSW32.DLL` (51,200 bytes) | 2026-11-30 | updates in [`interface.md`](behaviour/interface.md), [`pda.md`](behaviour/pda.md), [`events.md`](behaviour/events.md), [`objects.md`](behaviour/objects.md), [`clock-and-money.md`](behaviour/clock-and-money.md), [`park-rendering.md`](behaviour/park-rendering.md) | spec review 2026-12-01 |

## Behaviour spec template

Copy into `behaviour/<subsystem>.md`.

```markdown
# <Subsystem>: behaviour spec

> Provenance: research task <ID>; binaries <e.g. SIMPARK.EXE 1.0>; <date>.
> Written under the clean-room policy: describes behaviour, contains no original code.
> Review: <reviewer task ID, date> / pending.

## Summary
What this subsystem does, in two or three sentences.

## Data it reads
Archive resources (by file, type and ID), INI keys, saved-park fields, and how each is
interpreted (units, ranges, defaults when absent).

## Behaviour
Rules, conditions, state machines (states, transitions, triggers), order of events and timing.
Formulas in mathematical notation, with every term defined.

## Constants
| Meaning | Value | Hard-coded or data (location) | Confidence |
|---|---|---|---|

## Edge cases and quirks
Behaviour worth reproducing even if it looks like a bug, with the conditions that trigger it.

## How to verify
Observable checks in the running game (or `docs/research/observations/`) that confirm the
spec.

## Confidence and open questions
Per-claim confidence (high/medium/low) and what is still unknown.

## Questions from implementation
Added by implementation-role sessions; answered below each question by research, under the same
rules.
```

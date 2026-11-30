# Structured text resources

The text entries of the `.SPD` archives (resource types 1, 2, 6, 7, 8 and 9; see
[spd.md](spd.md#resource-types)), written from observation of the retail data. Behaviour specs
that use these resources are cited where they name a field; where the survey and a spec
disagree, this document keeps the survey's result and says so.

Parsers: `park_formats::{anim_def, call_text, call_text::identify, encyclopedia, email,
rizzo_script}`. `park-tool text <archive> [type] [id]` pretty-prints them, `--check` parses all
of them and lists failures and unusual keys.

## Common to all text types

- **Encoding**: Windows-1252 (`park_formats::text::decode`). Only the credits use bytes above
  0x7F in the retail data (©, ‘ and ’).
- **Lines**: CRLF everywhere. No lone CR or LF, no NUL or other control bytes except TAB
  (types 2 and 7). One type-1 entry (group 35850) has no line ending after its last line;
  every other entry ends with CRLF, often followed by blank lines.
- Parsers accept LF-only text too, and ignore trailing whitespace on a line unless a section
  says otherwise.
- **Flat IDs.** Several formats point at other resources by a *flat ID*: group ID + slot index
  within the group (sprite 35066 is group 35051, slot 15). Every cross-reference below was
  checked against the data this way (`crates/park-formats/tests/text_resources.rs`).

## Survey

All instances, all parsed without error:

| Type | Archive | Groups (slots filled / total) | Entries | Bytes |
|---|---|---|---|---|
| 1 animation definitions | `SIMPARK.SPD` | 90 groups of 1 | 90 | 7,606 |
| 2 credits | `COMPUTER.SPD` | 0 (1/1) | 1 | 2,409 |
| 2 identifier trees | `COMPUTER.SPD` | 14000 (6/6) | 6 | 42,569 |
| 2 call text | `COMPUTER.SPD` | 15130 (25/27) | 25 | 625 |
| 6 encyclopedia | `COMPUTER.SPD` | 13003 (132/170) | 132 | 57,108 |
| 7 email | `COMPUTER.SPD` | 1 (1/1), 16000 (103/103) | 104 | 19,525 |
| 8 Rizzo mouth scripts | `RIZZO.SPD` | 18 groups | 135 | 21,958 |
| 9 Rizzo gesture scripts | `RIZZO.SPD` | the same 18 groups and slots | 135 | 6,610 |

## Animation definitions (type 1)

One definition per group. Group ID = 30000 + 50 · *N* for object type *N* (behaviour spec
`objects.md`; all 90 groups fit: 30000, then 35050 to 40350). Group 30000 is the visitor.

```
Animal
BaseID 35050
Speed  3
Toward 1..4
Away   5..8
;Turn   0,0,11,12,0,0,15,16
```

- `;` starts a comment that runs to the end of the line, also after content
  (`Building ; special case for path`). Comments hold authoring notes (compressor flags,
  commented-out keys).
- Blank lines anywhere.
- The first non-blank line is `Animal` (79 entries) or `Building` (11), alone.
- Every other line is `Key value`: a key, whitespace (spaces, observed 1–5), a value. Trailing
  spaces occur.
- **Key matching** (from `objects.md`): a line's key is read as a keyword when it starts with
  the keyword's first 8 letters, ignoring case. The data relies on this once: group 35750
  writes `Turner` for `Turn`. The parser follows the rule, lists such lines as *inexact*, and
  keeps lines matching no keyword as *unknown* (none in the retail data).
- A keyword given twice is rejected by the parser (not observed in the data). The original
  keeps the last occurrence (open question 5; corrected 2026-11-30, cross-check with R6).

| Key | Value | Count | Meaning (from `objects.md`) |
|---|---|---|---|
| `BaseID` | number | 90 | frame *f* is the sprite with flat ID `BaseID` + *f* |
| `Speed` | number (1–8) | 79 | progress step per movement tick; the frame advances once per tick while walking (`animals.md` §3, §6; corrected 2026-11-30, cross-check with R6) |
| `Simple` | number (always 1) | 25 | simplified animal drawing; any nonzero value (corrected 2026-11-30, cross-check with R6) |
| `Toward` | frame list | 82 | animals: moving toward the viewer; structures: a visitor arriving |
| `Away` | frame list | 67 | animals: moving away; structures: a visitor leaving |
| `Loop` | frame list | 11 | structures: a visitor using it |
| `Turn` | frame list (8 or 12 single numbers) | 10 (+1 as `Turner`) | turning frames |
| `EntryTile` | `x,y` | 9 | structure entrance tile offset |
| `ExitTile` | `x,y` | 1 | structure exit tile offset; defaults to the entrance |
| `LLinger` | number | 6 | a visitor leaves the loop with chance 1/*k* per pass; default 3 |
| `AltBase` | number | 2 | an absolute sprite ID (not added to `BaseID`), drawn under the in-use frames while a visitor uses the structure; idle, the structure shows its 5000 + *N* still. Both uses in the data give the `BaseID` value. (corrected 2026-11-30, cross-check with R12: was "the still image is the first animation frame"; see `research/behaviour/objects.md`) |

**Frame list**: comma-separated items, each a number or an inclusive range `a..b` (`1..4,4,5..7`).
Repeats are allowed and common; no descending range occurs (the parser rejects one). Numbers
may have leading zeros (`03060`). **`x,y`**: two signed integers (`1,-2`).

Observed cross-references:

- Every non-zero frame of every list names a non-empty sprite in `SIMPARK.SPD` (flat ID
  `BaseID` + frame). Usually the sprites are group `BaseID` + 1 from slot 0, so frame 1 is
  slot 0; with `AltBase` (groups 38850, 39050) they are group `BaseID` itself, frame 1 at slot 1.
- The path (group 38650) has `BaseID 0`: its lists are absolute sprite IDs (3060..3075 path
  tiles, 38651..38653 bridges).
- Group 39550 has `BaseID 39500`: it shares 39500's sprites and is otherwise identical.
- Frame 0 occurs as `Loop 0` (group 39300) and in the commented-out `Turn` of 35050, where the
  zeros line up with empty sprite slots. Sprite `BaseID` + 0 doesn't exist for 39300.
- `AltBase` always equals `BaseID` in the data.

`spd.md` used to say a type-1 group ID is "the sprite group they describe". The survey agrees
with `objects.md` instead: the group ID follows the object type, and the sprites are reached
only through `BaseID` (often, but not always, the next group up). `spd.md` is corrected.

## Type 2: call text, credits and identifier trees

Three unrelated formats share type 2 and are told apart by group ID.

### Credits (group 0)

Plain lines in display order (123 lines): role headings ending in `:`, names, and blank lines
for spacing, including 7 blank lines before the title. Some lines have trailing spaces. The
parser keeps every line (trailing whitespace trimmed) and drops trailing blank lines.

### Call text (group 15130)

One line per slot, how a bird's call sounds ("hoo-hoo-hoo-hoo"), sometimes followed by a blank
line. Runs of spaces inside the line occur and are kept. The 27 slots are consistent with flat
ID 15000 + object type for the birds (types 130–156, `objects.md`): the two empty slots, 3 and 8,
fall on 133 and 138, which are Sycamore stages, not birds.

### Identifier trees (group 14000)

The species identifier's decision trees, one per slot: 0 trees, 1 shrubs and cacti, 2 grasses
and flowers, 3 mammals, 4 birds, 5 reptiles and amphibians (from each root's statement).
29 to 57 nodes per tree, paths up to 13 levels deep.

```
IdentaTree

@
<TAB>It is a gadget.
<TAB>Does it beep?
<TAB><TAB>901/Beeps
<TAB><TAB>902/Silent

@0
<TAB>It is a <beeping/X/1> gadget.
<TAB>!Beeper/120
```

- Optional blank lines, then the header line `IdentaTree`.
- Nodes, each started by a line `@` + *path*, a string of `0`/`1` digits (empty for the root).
  The children of node *p* are *p*`0` and *p*`1`. Nodes are not in breadth-first order in four
  of the six trees.
- Body lines are indented with tabs (observed once with a space before the tab, twice
  with 8 spaces instead). The parser classifies trimmed lines: `!` starts a **species line**, *digits*`/`
  starts an **answer line**, anything else is **text**. Blank and whitespace-only lines are
  ignored.
- Every node is either
  - a statement, a question and exactly two answers (126 nodes), or
  - a statement and a species line (132 nodes).
- **Answer**: `picture/label`; *picture* is the flat ID of a non-empty sprite in
  `COMPUTER.SPD` (observed 11000–11298, groups 11000 and 11084). Answer *i* leads to child *i*.
  Labels sometimes have trailing spaces.
- **Species line**: `!name/number`. The number is written with or without leading zeros, once
  with a space after `/`. It's the object type: flat ID 13000 + number is always that species'
  encyclopedia page (`Juniper/030` → 13030), matching `objects.md`'s 13000 + *N* page scheme.
- Every question node has both children; no species node has children; paths are unique.
  The parser rejects trees that break any of these.
- **Statement markup**: `<phrase/X/level>` or `<phrase/x/level>`, observed 6 times with a
  trailing `/` (`<phrase/x/3/>`). *level* is 1–13 and, where checked, is the depth of the
  question whose answer the phrase restates. Marks don't nest.

## Encyclopedia pages (type 6)

Group 13003; the page for object type *N* is flat ID 13000 + *N* (`objects.md`), so trees appear
only at their mature stages (slots 0, 3, …, 54) and 38 slots are empty.

```
Common Name
*
Genus species
*
A paragraph of description.
*
A second, shorter paragraph.
*
I Attract
Item one
Item two
*
```

- Exactly five sections, each ended by a line holding only `*`; only blank lines (0–3) after
  the last `*`. No other line contains `*`.
- Sections 1–4 are one line each in every page: the common name, the scientific name, a
  description paragraph and a second paragraph (habitat and tolerance for plants, a fact for
  animals). The parser joins multi-line sections with `\n`.
- Section 5 is a list: a heading line, then 1–4 items one per line. Headings: `Favorite Foods`
  (67), `I Attract` (63), `Favorite Food` (2).

## Email (type 7)

Group 16000 holds the game's 103 messages (resource ID 16000 + slot, `clock-and-money.md`);
group 1 holds one developer test message.

```
?
Sender Name
Subject line
Body text in one line.|Next line.||A paragraph after a blank line.
```

- Line 1: a marker, `*` (83) or `?` (21). `?` messages are the ones the player accepts or
  declines (gazebo rentals, gifts; `clock-and-money.md`). (corrected 2026-11-30, cross-check
  with R8: the game skips this line; the Yes/No choice is fixed per entry in the executable and
  differs from the marker for entries 43, 59, 60, 65, 67 and 72, see `events.md` §4.4.)
- Line 2: sender (27 distinct; five have a trailing TAB, trimmed by the parser).
- Line 3: subject. Line 4: body, always a single line.
- In the body `|` is a line break (`||` leaves a blank line); the interface uses the same
  convention in its own strings (`interface.md`). Two bodies use `||`.
- After the body: blank lines, except in slot 10, which has one more non-blank line, an
  authoring note (`(script: "…")`). The parser keeps such lines as `extra`.
- Dates are not stored; money amounts in the text are flavour only (`clock-and-money.md`).

## Rizzo scripts (types 8 and 9)

Types 8 and 9 have exactly the same groups and slots, and every slot has a type-10 voice line
(DWD) at the same flat ID, so each voice line comes with one script of each type. Group 2202
has only slot 0, which pairs with voice 2200 slot 2.

```
R0,R1,W1,R4,W1,R3,E
```

- One line of comma-separated tokens; no spaces in the data. The parser allows whitespace
  (line breaks included) around tokens.
- A token is a capital letter followed by a decimal number, except the last, `E`, which ends
  the script. Every script ends with `E` and has nothing after it.
- Type 8 (inferred to drive the head): `R0`–`R14`, `W1`–`W7`, `W9`, `W11`, `W12`; 6–122 tokens
  before `E`. `R` is followed by `R` 2,771 times and by `W` 1,578 times; `W` is always
  followed by `R` or `E`.
- Type 9 (inferred to drive the body): `S0`–`S5`, `R1` only, and `W` with 1–32, 37, 70, 99;
  2–35 tokens before `E`. `R1` is followed by `W` 390 times, by `S` 11 times, by `E` 5 times.
- Token count against voice length: type 8 has 1.7–8.6 tokens per second of voice (median
  6.9), so tokens are not a fixed time step; the timing unit is unknown. (answered 2026-11-30,
  R10: `R` takes one 125 ms tick and `W`*n* takes *n* ticks; the summed ticks match the voice
  lengths, median ratio 1.01; see open question 1.)

## Open questions

1. **Rizzo tokens.** What `R`, `W`, `S` and their numbers mean in each script type, and what time
   unit `W` counts (R10 should answer). Is `R` in type 8 a mouth shape index (0–14) and `W` a
   hold? Is `R1 W n` in type 9 "repeat/rest for *n*"?
   *Answered (2026-11-30, R10; `rizzo.md` §8):* both scripts advance in 125 ms ticks. Type 8:
   `R`*n* shows `RIZHEAD` frame *n* (from 0) for one tick; `W`*n* waits *n* ticks. Type 9:
   `R` (any number) shows the rest frame 0 of `RIZBOD` for one tick; `W`*n* waits *n* ticks;
   `S`*n* plays one of six built-in gestures (frame runs of 2 or 4, lasting 3 or 5 ticks).
   `E` ends; the mouth script's end ends the line. So `R1 W n` in type 9 is "rest for
   *n* + 1 ticks".
2. **Identifier marks.** What distinguishes `X` from `x`. In most nodes `X` marks the phrase
   added by the latest answer, but not in all (`@01` of the tree group: the new phrase is `x`).
   Is the trailing `/` variant meaningful?
   *Answered (2026-11-30, R11; `pda.md` §4):* neither matters. `X` and `x` are displayed and
   behave the same; the level is read as a number, so a trailing `/` is ignored. A mark with a
   nonzero level is clickable on the Identa-Species statement line and returns to the question
   at depth *level* − 1 (the question the phrase answers).
3. **`Turn` lists.** 8 or 12 entries: one per direction pair? What does 0 mean, "no frame"?
   (`objects.md` gives medium confidence for `Turn`.)
   *Answered (R6, 2026-11-30; `animals.md` §5–§7):* the list is four equal blocks of
   ⌊*n*/4⌋ frames (2 or 3), one block per kind of quarter turn. In order the blocks pass
   through facing east, sweep south, face west and sweep north. The eight turning states use
   them as blocks 0, 1, 2, 3, 3, 0, 1, 2, mirrored for states 5–8. A turn shows one block
   entry per tick. `Turn` and `Loop` fill the same list. Frame 0 is `BaseID` + 0 like any
   other frame: it shows nothing when that sprite does not exist. It means "no frame" only
   with `BaseID 0`.
4. **`Loop 0`** in group 39300: no sprite exists at `BaseID` + 0. Is it "no loop" or does it
   show the still image?
   *Answered (R6):* neither. It is a one-frame loop whose frame is empty, so nothing is
   overlaid on the Tent's idle image while a visitor is inside.
5. **Duplicate keys** in a definition: the original's behaviour is unknown; the parser rejects
   them (none in the data).
   *Answered (R6):* the last occurrence wins; a later list replaces an earlier one.
6. **`Simple`** is always 1. Is any other value meaningful?
   *Answered (R6):* only zero versus nonzero matters (nonzero = drawn whole).
7. **Encyclopedia section 4** carries different content for plants and animals; whether the
   field guide shows it differently isn't known (field guide not yet specified).
   *Answered (2026-11-30, R11; `pda.md` §6):* no. Section 4 is drawn exactly like section 3
   (font, colour, wrapping) for plants and animals alike; only the Trees pages place sections
   3–5 differently, beside the tree picture. The field guide reads one line for each of
   sections 1–4, and for section 5 the heading line plus item lines up to the next `*` or blank
   line, shown as "  ·item" lines.
8. **Email group 1** (the test message): does the game ever send it?
   *Answered (2026-11-30, R8; `events.md`):* no. Every message the game creates is an entry of
   group 16000; nothing picks group 1, and no cheat creates messages. Only a saved park that
   names it could show it, which the port need not support. The game also ignores the `*`/`?`
   marker line: whether a message offers Yes/No is fixed per entry in the executable (e.g.
   entry 72 is `*` but asks Yes/No; 43, 59, 60, 65 and 67 are `?` but don't).
9. **Credits** layout: how the about screen scrolls and styles headings (`interface.md` lists
   the screen as not studied).
   *Answered (2026-11-30, R11; `pda.md` §11):* headings get no special styling. Every line
   (split at CR, the LF skipped) is centred in the credits panel in Arial 12, black, starting
   at the top of the panel (the 7 leading blank lines push the title down); the text scrolls up
   2 px every 100 ms, the five lines at each edge fade through the panel's green shades, and
   after the last line it starts again from the top.

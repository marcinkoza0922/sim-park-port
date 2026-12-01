# Rizzo and PDA side-by-side comparison (O3d)

> Observed 2026-11-30 by task O3d (wave 4), on the implementation side: both games were run and
> compared; nothing comes from the original's code. Reference install
> `SIMPARK_REF=~/simpark-reference-o3d` (patched `SIMPARK.EXE` 1.0, windowed, Wine in headless
> gamescope); port at commit `eb967b4` (`park-game`, `park-sim`, `park-render`). All temporary
> screenshots, bursts, audio recordings and `.prk` saves were kept in
> `~/simpark-reference-o3d/work/` outside the repository and deleted after inspection.

Follows up the reference comparisons left open by wave 3 tasks 3G/3H ([`game-shell.md`](../../design/game-shell.md), "Rizzo (3G)") and 3F ([`pda.md`](../../design/pda.md), "Comparison with the original").

## Method

- **Reference driver (`ref-driver`)**: started a Medium Continental Warm park named `O3d` on bare
  land (saved as `BASE.prk` for clean reloads between Rizzo trials). Peeks were triggered by three
  refused Cattail placements on land; `RIZME` trials used `Options › Rizzo Off` (suppressing
  stray peeks) plus three Cattail refusals (giving `u_max = 255` via Advice terrain mode) so
  every `RIZME` guaranteed a bottom appearance. Animations were captured with `ref-driver burst`
  at 50 ms (20 fps) and 125 ms (8 fps) alongside `ref-driver record --background` (22,050 Hz mono)
  correlated via `actions.log` timestamps.
- **Port (`park-game --script`)**: drove the same screens headless with deterministic `--seed`
  values (`seed 1–4` for peeks, left summon, and greeting `1103`; `seed 70` for `PICTEE`;
  `seed 225` for `CATFLY01`; `seed 39` for a Yes/No email).
- **Comparisons**: whole-rect diffs with `cargo run -p park-game --example shot_diff` (PDA body
  `(32, 2, 576, 475)` and sub-rectangles) plus foreground-only exact RGB checks on Rizzo's
  videos (masking to pixels where `park-game` drew non-transparent pixels over its park view,
  separating Wine's GDI screen-capture background noise from Rizzo's actual palette-mapped art).

## 1. Rizzo peeks and click-to-summon

### Video geometry, transparency and pixel match

| Clip | Observed ref rect | Size | Ref vs port fg RGB match | Timing & duration | Verdict |
|---|---|---|---|---|---|
| `WAVESI01` (left hand) | `(0, 162)–(79, 317)` | 80 × 156 | 930 / 930 (100.00%) | 8 fps | same |
| `WAVBOT1` (bottom hand) | `(288, 396)–(351, 479)` | 64 × 84 | 975 / 975 (100.00%) | 10 fps, 2.25 s (`f=285..302`) | same |
| `HEDAPS01` (left head) | `(0, 146)–(59, 333)` | 60 × 188 | 3,759 / 3,759 (100.00%) | 10 fps (100 ms steps), 2.25 s (`f=237..254`) | same |

- **Retry interval**: In a natural peek cycle captured at the end of `full_rizme`, peek 1
  (`HEDAPS01`) started at `t = 29,625.1 ms` and ended cleanly at `31,875.1 ms`; peek 2 (`WAVBOT1`)
  started at `t = 35,625.1 ms` — exactly **6,000.0 ms** after peek 1 began, matching `rizzo.md` §1.
- **Clock stall during peek**: `date_d = 0` throughout both natural peeks (`29.6–37.9 s`) and
  during the isolated `HEDAPS01` burst (`peek1`).
- **Click-to-summon**: Clicking `(30, 240)` inside `HEDAPS01` (`(0, 146)–(59, 333)`) ended the
  peek immediately and started a **left-side** appearance: `JIN` at `(0, 168)` (192 × 312,
  `x = 0..191`), followed by speaking in Rizzo's left area `(0, 168)` (196 × 312, `x = 0..195`),
  with head changes bounded to `x = 64..154, y = 211..272` (inside `(62, 210)–(157, 273)` =
  `origin + (62, 42)`).
- **First-load delay (explained)**: On that very first appearance of the Wine session, `JIN`
  frame 1 held for ~1.6 s before speaking began (`t = 100.1 ms` → `1,700.1 ms`), likely Wine
  opening/decoding `RIZBOD.SMK` and `RIZHEAD.SMK` for the first time. All subsequent appearances
  matched the 250 ms pause + 125 ms first tick (`375 ms`) exactly.
- **Tooltip captured into background**: Clicking `(30, 240)` over the Mammals button caused the
  `"Mammals"` tooltip to be captured into Rizzo's background rectangle and restored on every
  speaking tick (`summon_burst/0017.png`), confirming `rizzo.md` §6 step 1 and §8.

## 2. `RIZME` appearances, dismissal, snack scenes and clock stall

### Video geometry, transparency and pixel match

| Clip / part | Observed ref rect | Size | `shot_diff` (full rect) | Foreground-only exact RGB match | Verdict |
|---|---|---|---|---|---|
| `BHEAVE01` (bottom entry) | `(222, 396)–(417, 479)` | 196 × 84 | — | f1: 2,051/2,051; f2: 4,366/4,366; f3: 6,413/6,413 (100.00%) | same |
| `JIN` (left entry) | `(0, 168)–(191, 479)` | 192 × 312 | — | 600/647 (92.74%, `x = 68..191`; 47 px from placement outline) | same |
| `RIZBOD` + `RIZHEAD` (bottom speaking, `1103` t0) | body `(222, 168)–(417, 479)`, head `(284, 210)–(379, 273)` | 196 × 312 / 96 × 64 | 47,587 / 61,152 (77.82%) | **13,562 / 13,562 (100.00%)** (body 10,401; head 3,161; max ch diff 0) | **explained (1)** |
| `JUMPDIS1` (bottom exit) | `(138, 100)–(501, 479)` | 364 × 380 | — | f0: 9,910/9,910; f6: 10,079/10,079 (100.00%) | same |
| `PICTEE` (snack) | `(232, 326)–(391, 479)` | 160 × 154 visible (14 rows clipped) | — | 11,050 / 11,050 (100.00%) | same |
| `CATFLY01` (snack) | `(212, 276)–(455, 479)` | 244 × 204 visible (24 rows clipped) | — | 11,127 / 11,127 (100.00%) | same |

This settles `rizzo.md` Open Question 2: `park-game`'s nearest-RGB palette mapping and index 253
transparency key reproduce 100.00% of Rizzo's foreground pixels bit-for-bit across all nine
non-`JOUT` clips tested.

### Entry, pause, lip-sync, exit and dismissal timing

- **Entry and pause before speech** (`rizme2_entry`, 50 ms burst): `BHEAVE01` played frames 1, 2,
  3 at `t = 0.0`, `100.1`, `200.1 ms` (10 fps; frame 3 = `n - 2` is the last frame shown, frame 4
  never shown). Frame 3 stayed on screen during the 250 ms pause, and greeting `1103` tick 0
  (`R10`) appeared at `t = 600.1 ms` (`200 ms + 250 ms pause + 125 ms first tick = 575 ms`, exact
  match with `park-game`).
- **Lip-sync frame timing** (`rizme2_entry`): All transitions of greeting `1103`
  (`R10,R13,R14,W4,R3,R0,R3,W1,R4,R1,W1,R3,R4,R1,R2,W1,R3,W1,R0,R4,W1,E`, 24 ticks = 3,000 ms)
  landed on the 125 ms grid (`575, 700, 825, 1450, 1575, 1700, 1950, 2075, 2325, 2450, 2575, 2700,
  2950, 3200, 3325 ms`), followed by a 250 ms pause and line 1 at `3,950 ms`. Head changes in the
  bottom appearance spanned `x = 286..376, y = 211..272` — exactly `+222` in *x* from the left
  appearance (`x = 64..154, y = 211..272`), confirming `origin + (62, 42)` to the pixel.
- **Exit video and cleanup** (`full_rizme`, 125 ms burst): After the final speaking pause,
  `JUMPDIS1` played from `t = 29,000.1 ms` to `29,500.1 ms` (~600 ms, frames 0–6 at 10 fps) over
  `(138, 100)–(501, 479)`. Rizzo's speaking body was completely absent from frame 0, and the
  entire `364 × 380` rectangle cleared cleanly at `t = 29,625.1 ms` with 0 leftover pixels.
- **Click-to-dismiss during speech** (`rizme2_dismiss`, 50 ms burst): Clicking `(500, 100)` cut
  immediately to farewell `2203` (20 ticks = 2,500 ms), played it in full with no `JUMPDIS1` exit
  video, and redrew the clean park view at `t = 2,500.1 ms` (`0` differing pixels from baseline).

### Snack scenes and mid-scene dismissal

Across two hunts, 2 snack scenes occurred in 24 `RIZME` trials (`PICTEE` on trial 11/11;
`CATFLY01` on trial 13/13), consistent with the spec's 1/30 odds (`rizzo.md` §6 step 4).

- **Uninterrupted `PICTEE`** (`snack1_burst`): `BHEAVE01` was cleared before `PICTEE` started
  (confirming the pre-snack redraw). `PICTEE` ran at `(232, 326)–(391, 479)` for ~6.0 s (48 frames
  at 8 fps), followed by clip `2703` (3.625 s, `f=044..073`), 250 ms pause, greeting, line `2102`,
  `JUMPDIS1` (`f=127`), and a clean redraw (`f=131`). Because `PICTEE` (`x = 232..391`) lies
  wholly inside Rizzo's area (`x = 222..417`), it leaves no side strips during speech.
- **Mid-scene dismissal during `CATFLY01`** (`snack2_dismiss_burst` + `snack2_dismiss.wav`):
  1. `t = 0.000 s` (`f=000`): `CATFLY01` active over `(212, 276)–(455, 479)`; click sent at
     `(500, 100)`.
  2. `t = 0.250–2.125 s` (`f=002..017`): Farewell played in full inside Rizzo's area
     `(222, 168)–(417, 479)` while `CATFLY01`'s strips outside his area stayed visible
     (`x = 212..221`: 2,040 px; `x = 418..455`: 7,752 px). Audio peaked `0.375–2.625 s` (including
     ~0.3 s PipeWire buffering).
  3. `t = 2.250 s` (`f=018`): Farewell ended; the park view redrew at once, and `CATFLY01`
     resumed its remaining frames (`f=018..049`, `t = 2.250–6.125 s`). Because Smacker only blits
     dirty 4 × 4 blocks per delta frame, unchanged blocks stayed bare land (`n` grew from 6,408 px
     at `f=018` to 40,074 px at `f=049`; **explained (2)**).
  4. `t = 6.125 s` (`f=049`): `CATFLY01` finished. Clip `2703` audio (`3.8319 s` in `RIZZO.SPD`;
     29 mouth ticks = `3.625 s`) played from `t ≈ 6.375 s` to `10.375 s` in the recording (~0.3 s
     buffering → real `6.1–10.1 s`), with no speaking picture drawn.
  5. `t = 6.250–10.000 s` (`f=050..080`): The final `CATFLY01` frame (`40,074` px) stayed frozen
     on screen for **3.875 s** — matching `2703` (`3.625 s`) + `250 ms` pause.
  6. `t = 10.125 s` (`f=081`): The leftover frame **vanished completely by itself** (`0` px in
     `CATFLY01`'s rect; clean park view) with no input, no scrolling, no overlay, and no date
     change (`Aug '00` → `Sep '00` did not happen until `t = 21.875 s`, 11.75 s later).
  - **Port comparison (`seed 225`, `catfly_dismiss`)**: In `park-game`, `Step::Voice(2703)` takes
    0 ms (clock resumed at `12.400 s` instead of waiting for `2703`), and `RizzoShell::residue`
    kept the frozen `CATFLY01` frame (`11,080` px) **permanently stuck** on screen — still present
    at `t = 30.200 s` (17.8 s after the appearance ended, across three `DateChanged` ticks) with
    no automatic clearing. Classified below as **port bug (A)** and **spec question (1)**.

### Clock stall

- **`full_rizme`**: Across 39.875 s real time (29.6 s `RIZME` appearance + two 2.25 s peeks =
  34.1 s stalled, ~5.7 s running), the date stayed `Jun '00` (`date_d = 0` on every frame; without
  stalling, 40 s advances ~2 full months).
- **`snack1_burst`**: Date stayed `Oct '00` through the entire 16.4 s snack appearance and only
  changed to `Nov '00` at `t = 21.0 s` (4.6 s after `JUMPDIS1` ended).
- **`park-game` (`seed 4`)**: `RIZME` at `4.825 s` stalled the clock for the entire 35.55 s
  appearance; `DateChanged(step: 18)` did not fire until `45.375 s` (5.0 s after `RizzoDone`).
  Matches the reference.

## 3. Remaining PDA states

All `shot_diff` figures are over the PDA body `(32, 2, 576, 475)` (273,600 px) plus targeted
sub-rectangles.

| State | Region | Pixels differing | Bounding box | Verdict |
|---|---|---|---|---|
| Identa-Species wrong guess (sprite 317) | PDA body | 6,662 (2.43%) | `(82, 62)–(545, 457)` | **explained (3)**, **port bug (C)** |
| Identa-Species wrong guess | result box `(120, 106, 400, 258)` | 2,365 (2.29%) | `(153, 202)–(486, 331)` | **explained (3)** |
| Identa-Species right guess (sprite 316) | PDA body | 5,418 (1.98%) | `(82, 62)–(545, 457)` | **explained (3)**, **port bug (C)** |
| Identa-Species right guess | result box `(120, 106, 400, 258)` | 2,784 (2.70%) | `(153, 202)–(421, 331)` | **explained (3)** |
| Identa-Species right guess + book tooltip | PDA body | 5,613 (2.05%) | `(82, 62)–(575, 457)` | **explained (3)** |
| Yes/No email list (unread) | PDA body | 3,688 (1.35%) | `(32, 2)–(605, 476)` | **explained (4)** |
| Yes/No email unread envelope (sprite 312) | `(210, 90, 25, 18)` | **0 (0.00%)** | `None` | same |
| Yes/No email open (Yes/No + Back/Delete) | `(200, 325, 240, 80)` | 331 (1.72%) | `(225, 336)–(410, 388)` | **explained (3)** |
| Yes/No email after No (buttons gone) | `(200, 325, 240, 80)` | 244 (1.27%) | `(225, 379)–(410, 388)` | same |
| Yes/No email reopened after No (buttons back) | `(200, 325, 240, 80)` | 331 (1.72%) | `(225, 336)–(410, 388)` | same |
| Yes/No email reopened after Yes (buttons gone) | `(200, 325, 240, 80)` | 244 (1.27%) | `(225, 379)–(410, 388)` | same |
| Name That Song Game Over (1P) | PDA body | 2,294 (0.84%) | `(227, 105)–(384, 350)` | **port bug (B)** |
| Name That Song Game Over (2P) | PDA body | 5,140 (1.88%) | `(195, 105)–(398, 350)` | **port bug (B)** |

Notes on specific measurements:

- **Identa-Species**: Modal click inside `(69, 59)–(571, 412)` outside the box (`(100, 100)`) kept
  the result box open. `"Try Again"` is centred in `(424, 297)–(500, 342)` in both games: port
  `(434, 314)–(488, 324)` (centre 461.0) vs ref `(431, 313)–(488, 324)` (centre 459.5). The book
  button tooltip (`"Go to the field guide page for this species"`) appears below the button,
  right-clamped at `x = 570`, top `y = 347` in both games (0 px placement difference).
- **Yes/No email**: Verified full lifecycle on Gazebo rental ("Little boo-hoo Bobby") in the
  reference and Volunteers in `park-game`: unread envelope sprite 312 at `(213, 90)` is
  pixel-identical (`0.00%` diff); Yes/No sprites 333 at `(246, 331)` and `(343, 331)` are
  pixel-identical (only 87 px across `"Yes"`/`"No"` glyphs differ); clicking No removes the
  buttons, marks the message read (tick 313 replaces envelope 312), and reopening brings Yes/No
  back; clicking Yes removes them permanently on reopen.
- **Name That Song Game Over**: Clicking Play Again from 2-player Game Over resets to One Player
  + Easy in both games (confirming R13 Q8). `"Player 1 Score:"` in the reference spans
  `x = 227..346` (centre `286.5`, matching `(69 + 507) / 2 = 288`), settling `pda.md` §10's
  medium-confidence note on its horizontal centring. `"Congratulations Player n--|you won!"`
  spans `(195, 147)–(398, 179)` in the reference vs `(202, 146)–(398, 178)` in `park-game`
  (matching `ltrb(69, 144, 531, 179)` centre 300; Wine's font 5 is ~7 px wider).

## Classification of differences

### Port bugs

- **A. Dismissed snack-scene residue stays permanently stuck (`park-game/src/rizzo.rs`, `play.rs`)**:
  After clicking to dismiss during `CATFLY01`, `park-game`'s `RizzoShell::residue` keeps the last
  snack frame drawn over the park view indefinitely (verified still `11,080` px after 17.8 s and
  three `DateChanged` ticks) until the player scrolls or opens an overlay, and `Step::Voice(2703)`
  takes 0 ms. In the live original, the leftover frame remained for 3.875 s after `CATFLY01`
  ended (`t = 6.125–10.000 s`) and cleared completely by itself at `t = 10.125 s` with no player
  input. `RizzoShell::residue` should not persist across park-view ticks once the appearance
  ends (and see Spec question 1 on the 3.875 s delay).
- **B. Name That Song Game Over score rows vertically centred instead of top-aligned
  (`park-game/src/pda/song_page.rs`, lines 216–220)**:
  `song_page.rs` draws `"Player 1 Score:"` / `"Player 2 Score:"` and their values with
  `VAlign::Centre` inside `(69, 215)–(507, 259)` and `(69, 244)–(507, 299)`, placing them at
  `y = 231..244` (**13 px too low**) and `y = 266..279` (**19 px too low**). In the reference
  both rows are **top-aligned** (`VAlign::Top`): `y = 218..233` (`215 + 2` px inset) and
  `y = 247..262` (`244 + 2` px inset).
- **C. Identa-Species modal box clears Possible Species list hover (`park-game/src/pda/identa.rs`)**
  *(minor)*: In the reference, the clicked row ("Alder" / "Elm") retains its hover highlight behind
  the modal result box when the pointer moves elsewhere; in `park-game`, pointer moves continue to
  update the list hover behind the modal box.

### Spec questions

1. **`rizzo.md` R13 Question 4 (dismissed snack scene timing and redraw)**: R13 Q4 states that
   after the remaining snack frames finish, clip `2703` stops before its first frame (0 ms) and
   the appearance ends after the 250 ms pause without another redraw, leaving the last frame until
   the park view next draws over that area. In our `CATFLY01` dismissal burst, the frozen frame
   stayed for **3.875 s** after `CATFLY01`'s last frame (`f=049` `6.125 s` → `f=080` `10.000 s` —
   matching `2703`'s 29-tick / 3.625 s script or 3.83 s audio plus the 250 ms pause) and vanished
   on `f=081` (`10.125 s`) on bare land with no input or date change. Does `2703` still block for
   its script/sound duration while dismissed before returning to the park view (whose next 125 ms
   frame immediately redraws the screen), or does something else trigger the redraw at `10.125 s`?

### Explained

1. **Speckled background inside Rizzo's video rectangles (`77.82%` of `(222, 168, 196, 312)`)**:
   Under Wine's true-colour display, Smacker's GDI read-back of the screen behind transparent
   (index 253) pixels produces beige-and-black speckle (noted in `rizzo.md`, Notes). Excluding
   transparent pixels, 100.00% of Rizzo's foreground pixels match RGB-for-RGB.
2. **Smacker delta-block accumulation after mid-snack farewell redraw**: When `CATFLY01` resumes
   after the farewell redraw (`f=018`), the original's Smacker player blits only changed 4 × 4
   blocks per frame over the freshly redrawn park, whereas `park-game` draws complete decoded
   frames (with index 253 transparent).
3. **Font metrics (Wine Arial vs bundled Liberation Sans)**: Accounts for the ~1.7–2.7% pixel
   differences in Identa result boxes, tooltips, and Yes/No email button labels; all sprites,
   boxes, alignments (except Port bug B) and line breaks match.
4. **Different park/email/score contents**: Different RNG sequences produced Volunteers vs Gazebo
   rental in the email list, different scores on Name That Song Game Over, and an early squirrel
   lighting up the Mammals icon in `park-game`'s Identa-Species capture.

### Unexplained

None.

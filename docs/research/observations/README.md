# Observing the original game

Notes from running the original SimPark, and how to run it. Anyone may write here (see
[`../README.md`](../README.md)); nothing in this directory comes from the game's code.

- [`screen-tour.md`](screen-tour.md): every screen reached so far, with control positions.
- [`verify-wave1.md`](verify-wave1.md): the "How to verify" checks of the wave 1 specs (R1–R4),
  run against the reference game (task O2).
- [`m4-comparison.md`](m4-comparison.md): the M4 scenario run side by side in `park-game` and
  the reference game, with every difference classified (task O3a).

## The reference install

A copy of the game that agents can run and drive without touching the player's files or
desktop. It lives outside the repository, at `$SIMPARK_REF` (default `~/simpark-reference/`):

| Path | What |
|---|---|
| `prefix/` | its own Wine prefix (`WINEPREFIX`) |
| `prefix/drive_c/SIMPARK/` | the game (`C:\SIMPARK`): the player's files plus a patched `SIMPARK.EXE` |
| `prefix/drive_c/windows/simpark.ini` | the INI; the game only looks for it in the Windows directory |
| `font.txt`, `font-samples/` | glyph templates for reading the date and money, and the labelled screenshots they come from |
| `shots/` | default place for screenshots |
| `samples/<unix ms>/` | default place for `sample` runs: `samples.csv`, and the screenshots with `--shots` |
| `logs/session.log` | gamescope and Wine output of the last session |
| `session` | the running session (process, X display, sound sink); absent when stopped |

The executable is patched by research task R0's display patcher, run as a black box (no one on
the implementation side reads its source): it skips the start-up check for a 256-colour display
and fixes palette setup on true-colour displays. Without it the game refuses to start.

The player's INI points at `C:\WAREZ\...` (the copy is a rip). The generated INI uses absolute
`C:\SIMPARK\DATA\...` paths for the `[smacker]` and `[spud]` sections, sets
`[Options] RunInWindow=1`, and points `[TUTORIAL]` at `C:\SIMPARK\TUTORIAL\RizzTut.exe`, which
doesn't exist in the rip (the Tutorial button then shows an error; see the tour). The rip's
`INTRO.SMK` and `BOSS.SMK` are blank single frames, so the intro video is missing.

## Tool: `ref-driver`

`crates/ref-driver` is a command-line tool (and library) that sets up, runs and drives the
reference install. Build it once with `cargo build -p ref-driver` and run
`target/debug/ref-driver <command>`; `--help` on any command lists its options. Every command is
a separate process; the running session is remembered in `$SIMPARK_REF/session`.

### Requirements

Wine (tested: 11.22 staging), gamescope (tested: 3.16, headless backend), `pactl` (PulseAudio or
PipeWire's Pulse server), `python3` for the patcher, and the player's game files. No other
system packages: X11 is spoken directly (x11rb, pure Rust). No Windows-side helper is needed.

### Set up

```sh
SIMPARK_DIR=/path/to/SIMPARK ref-driver setup
```

Creates the prefix with `wineboot` (without a display, so no window appears), copies the game,
writes the patched executable and the INI. Safe to re-run: it refreshes the game files and the
executable, and keeps the INI (which holds the game's own option changes) unless `--reset-ini`
is given. `--patcher` overrides the patcher location
(default `~/simpark-research/display-patch/patch_simpark.py`).

### Start and stop

```sh
ref-driver start          # waits until the game window is up; prints the X display
ref-driver status         # running?, window position and size
ref-driver stop           # ends the game, gamescope, every Wine process of the prefix
```

`start` runs `gamescope --backend headless` with an 800×600 virtual screen and the game inside
it. gamescope brings its own Xwayland (`:2` or the next free number), so nothing appears on the
player's desktop and the player's input never reaches the game. The game's window sits at the
top-left of that screen, its 640×480 client area at (0, 0).

Sound: with Wine's audio driver disabled the game stalls on its first sound (clicking a main-menu
button does nothing), so it needs a real device. `start` loads a temporary PulseAudio null sink
and points the game at it with `PULSE_SINK`; `stop` unloads it. Each install root has its own
sink, named `simpark_ref_<root name>_<hash of the root path>` (for example
`simpark_ref_simpark_reference_2e_a_1a2b3c4d`); `status` prints it. A sink of the same root left
over from a crashed session is unloaded by the next `start` or `stop`. The sink runs in real
time, and `parec -d <sink>.monitor` would record what the game plays. `start --sound` plays on
the normal output instead.

`start --desktop` runs the game directly on `$DISPLAY` (the desktop's Xwayland) as a fallback.
It was not needed: headless works. In that mode menus and dialogs are not composited into
screenshots, and the player's mouse interferes. Only one desktop session can run (the game
window is found by its title), so `start --desktop` refuses when a SimPark window is already
on `$DISPLAY`.

### Two instances at once

Everything a session uses belongs to its install root: the Wine prefix (and so its wineserver),
the `session` file, `logs/`, the sound sink, and, headless, gamescope's own Xwayland display
(each gamescope takes the next free number). Two installs under different roots therefore run
side by side:

```sh
SIMPARK_REF=~/simpark-reference-a ref-driver setup     # once per root
SIMPARK_REF=~/simpark-reference-b ref-driver setup
SIMPARK_REF=~/simpark-reference-a ref-driver start
SIMPARK_REF=~/simpark-reference-b ref-driver start
SIMPARK_REF=~/simpark-reference-a ref-driver click 212 185   # each command acts on its root
```

Limits: at most **two** instances on the machine at a time, with no lock (memory is the limit).
Each running instance has one `simpark_ref_*` sink, so `pactl list short sinks | grep -c
simpark_ref_` counts them (instances started with `--sound` don't show up). Never start two
sessions on one root: `start` refuses while the root's session is alive. A new root needs its own
`font.txt` for `read` and `sample` (copy it from another root).

When the game exits by itself (Exit on the main menu, Park > Exit in the computer), gamescope
exits too; `status` then says the session is dead, and `stop` cleans up.

### Drive

All coordinates are game coordinates, 0–639 × 0–479, the same as the game's own screen.

```sh
ref-driver click 212 185                 # left click
ref-driver click 589 22 --hold 1500      # press and hold 1.5 s (scroll arrows)
ref-driver click 300 200 --button right
ref-driver click 300 200 --count 2       # double click
ref-driver move 639 240                  # pointer to the right edge (scrolls the park view)
ref-driver drag 100 100 200 150          # left-button drag
ref-driver key Return                    # key chords: Escape, BackSpace, F1, Up, ctrl+s, a, ...
ref-driver type "Tess"                   # ASCII text, one key at a time
ref-driver sleep 500                     # wait (for scripts)
ref-driver settle --quiet 800            # wait until the screen stops changing
```

Input goes through XTEST into gamescope's Xwayland. Each event is followed by a 40 ms pause so
the game sees separate messages. After a click that changes screens, wait (about 1–3 s; the
game plays a sound and fades) before the next action; `settle` can return too early when a
transition starts after a pause, so prefer a fixed wait plus a screenshot check.

### Screenshot

```sh
ref-driver shot out.png            # 640×480 PNG of what the player would see
ref-driver shot --cursor out.png   # with the mouse pointer drawn in
```

The game area is read with `GetImage`, and any windows on top of the game window (drop-down
menus, message boxes, file dialogs, which are separate windows) are composited in. The pointer
is never part of `GetImage`; `--cursor` draws it from XFIXES, which shows the active tool (the
game sets a different cursor per tool). Without a path, shots go to `$SIMPARK_REF/shots/`.
Screenshots are game-derived: keep them out of the repository.

### Read the date and money

```sh
ref-driver read                    # live screen
ref-driver read --image shot.png   # a saved screenshot
# date: May '00
# money: 10000
```

Works on the park view (the panel at the top left). Both fields are drawn in one bitmap font in
pale yellow `#FFFFBB`; the date box is x 42–105, y 10–23 and the money box x 42–105, y 26–39.
Text pixels are split into glyphs and matched against templates in `$SIMPARK_REF/font.txt`.
Unknown glyphs print as `?` (and money as `? (raw text)`). Where the panel is hidden (computer
open, map open) both fields come out empty.

The templates are the game's glyph shapes, so they are not in the repository; they are learned
from screenshots whose text is known:

```sh
ref-driver learn --date "May '00" --money '$10,000'           # from the live screen
ref-driver learn --image s.png --date "Jun '01" --money '$13,950'
ref-driver learn --labels ~/simpark-reference/font-samples/labels.txt   # rebuild from a list
```

`labels.txt` has one `screenshot|date|money` line per sample. The samples there cover every
month name, `'`, `$`, `,` and the digits 0–9, so all dates and non-negative amounts read. Not yet
seen: how negative money is shown. To rebuild on another machine: start a new park, take a
screenshot every ~15 s for a year of game time (about 6–12 minutes), plant a few $50 trees to
get the missing digits, label the shots by eye and run `learn --labels`.

### Sample over a long run

```sh
ref-driver sample --every 15 --duration 3600            # an hour, one row per 15 s
ref-driver sample --every 5 --count 100 --shots --out ~/runs/a
```

Every `--every` seconds (default 15, fractions allowed) `sample` captures the screen, reads the
date and money as `read` does, and appends a row to `<out>/samples.csv` (also echoed on
stdout):

```text
sample,unix_ms,elapsed_s,date,money,raw_date,raw_money,shot
0,1764500000000,0.000,May '00,10000,May '00,"$10,000",
```

`date` and `money` are empty when they don't read (screen not on the park view, unknown
glyphs); `raw_date` and `raw_money` keep the text with `?` for unknown glyphs. Samples follow a
fixed schedule (start + *k* × interval), so a slow capture doesn't shift later ones. Rows are
flushed as they are taken, so an interrupted run (Ctrl+C) keeps its log. Screenshots are
dropped unless `--shots` is given, which keeps each as `<out>/NNNNNN.png` (up to about 0.3 MB each)
and names it in the `shot` column. The run ends after `--count` samples or `--duration`
seconds, or when the game exits; without either it runs until the game exits or is
interrupted. `--out` defaults to `$SIMPARK_REF/samples/<unix ms>/`.

### Example session

```sh
ref-driver start
ref-driver sleep 4000            # Maxis logo, then the main menu
ref-driver click 212 185         # Start a New Park
ref-driver sleep 2500
ref-driver type Tess
ref-driver click 323 263         # Medium
ref-driver click 512 388         # next
ref-driver sleep 2500
ref-driver click 330 200         # Continental Warm
ref-driver click 512 388
ref-driver sleep 2500
ref-driver click 515 385         # start the park
ref-driver sleep 3000
ref-driver read                  # date: May '00 / money: 10000
ref-driver shot
ref-driver stop
```

## Running the game by hand

The same install can be played by a person on the desktop:

```sh
cd ~/simpark-reference/prefix/drive_c/SIMPARK
WINEPREFIX=~/simpark-reference/prefix wine SIMPARK.EXE
```

Don't do this while an agent session runs: they share the prefix.

## Known issues

- No game speed control was found (Options has only Pause), so long observations take real
  time: a game month took roughly 15–40 s of real time in a near-empty park.
- Drop-down menus and dialogs open at the top-left of gamescope's screen, partly above it
  (their title bars are cut off); they still work.
- The game exits after Exit/Park > Exit, which ends the gamescope session.

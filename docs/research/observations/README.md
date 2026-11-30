# Observing the original game

Notes from running the original SimPark, and how to run it. Anyone may write here (see
[`../README.md`](../README.md)); nothing in this directory comes from the game's code.

- [`screen-tour.md`](screen-tour.md): every screen reached so far, with control positions.
- [`verify-wave1.md`](verify-wave1.md): the "How to verify" checks of the wave 1 specs (R1–R4),
  run against the reference game (task O2).
- [`m4-comparison.md`](m4-comparison.md): the M4 scenario run side by side in `park-game` and
  the reference game, with every difference classified (task O3a).
- [`long-runs.md`](long-runs.md): long runs for what short sessions can't reach: mail odds,
  gifts and the free-unit quirk, a promotion, arrivals after planting, elm growth, Rizzo's
  peek cycles over an hour (task O4).
- [`ecology-comparison.md`](ecology-comparison.md): plants, animals, visitors and facilities
  (wave 3's 3A–3C) side by side with the reference game, using its saved parks as ground
  truth against 20 seeds of `sim-harness`; every difference classified (task O3b).
- [`hazards-mail-comparison.md`](hazards-mail-comparison.md): disasters (3E) and mail and
  promotions (3D) side by side (task O3c). Port side measured over 100 seeds (scripts in
  [`o3c/`](o3c/)); the reference side is still to run (the GPU driver failed), with its
  protocol written out.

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
| `bursts/<unix ms>/` | default place for `burst` series: `burst.csv` and `NNNN.png` |
| `recordings/<unix ms>.wav` | default place for `record` |
| `logs/session.log` | gamescope and Wine output of the last session |
| `logs/actions.log` | every action command of the last session, with start and end times |
| `logs/guard.log` | the sound guard: where the game's sound went, and anything it fixed |
| `logs/record.log` | output of the last background recording |
| `session` | the running session (process, X display, sound sink, default sink at start); absent when stopped |
| `recording` | the background recording (process, file) while it runs |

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

Wine (tested: 11.22 staging), gamescope (tested: 3.16, headless backend), `pactl` and `parec`
(PulseAudio's utilities, talking to PulseAudio or PipeWire's Pulse server; tested: PipeWire 1.6
with WirePlumber 0.5), `python3` for the patcher, and the player's game files. No other system
packages: X11 is spoken directly (x11rb, pure Rust). No Windows-side helper is needed.

`REF_DRIVER_WINEDEBUG` (e.g. `+event`) replaces the session's `WINEDEBUG=-all` at `start`, so
Wine's own traces land in `logs/session.log`. They can grow quickly; use them for short checks.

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
ref-driver status         # running?, window, where the sound goes, default sink, focus
ref-driver stop           # ends the game, gamescope, every Wine process of the prefix
```

`status` prints one line per fact:

```text
running: Headless, pid 3901475, display :2
window: 0xe00001 at (0, 0) size 640x480
sink: simpark_ref_simpark_reference_2g_b6ac44a3 (unmuted)
sound: stream #15037 -> simpark_ref_simpark_reference_2g_b6ac44a3, pinned
default sink: alsa_output.pci-0000_04_00.1.hdmi-stereo (as at start)
focus: game
```

`sound:` is where the game's playback stream actually goes, read from the sound server (a
stream belongs to the session when its process runs in the session's Wine prefix). The game
opens its stream at its first sound (the name screen), so before that it says `no game
stream`. Anything but the session's sink is flagged `NOT the session's sink`; `default sink`
says `CHANGED` when the desktop's default differs from what it was at `start`.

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
time, and `record` records what the game plays (see below). `start --sound` plays on the normal
output instead (no sink, no guard).

### Sound: keeping it off the speakers

`PULSE_SINK` alone isn't enough under PipeWire with WirePlumber. Three things went wrong in
wave 1 (see the tooling notes in [`verify-wave1.md`](verify-wave1.md)), and each has a fix:

- **Muted sink, silent recordings.** A sink can come up muted (its name was seen before).
  `start` unmutes it and sets it to 100 %, and the sink is created with
  `state.restore-props=false`.
- **The game's stream moved to the speakers.** When the desktop has no real output (an HDMI
  monitor asleep), WirePlumber removes its "Dummy Output" as soon as any other sink exists, so
  a null sink becomes the default. A stream that lands on the default sink is marked "follow
  the default", and when the real output comes back WirePlumber moves it there. Now the game's
  stream is pinned: `start` passes `PULSE_PROP` with `node.dont-reconnect`, `node.dont-move`,
  `node.dont-fallback`, `state.restore-target=false` and `state.restore-props=false`, which
  pipewire-pulse puts on the stream. WirePlumber then never re-links or moves it, and
  `pactl move-sink-input` on it fails with "Invalid argument". `status` says `pinned`.
- **The null sink became the default.** The sink has `priority.session=-1000`, below every
  other sink (real outputs, the dummy output, and sinks of older `ref-driver` builds, which
  have 0), so it doesn't take the default while any other sink exists. `start` also compares
  the default before and after loading the sink. When the only sinks are reference sinks (no
  real output), one of them is the default and desktop sounds (e.g. KWin's) play into it, so
  they can show up in recordings; nothing is audible then.

A **guard** process (`ref-driver guard`, started by `start` in the session's process group, so
`stop` ends it) watches `pactl subscribe` and checks once a second:

- a game stream on another sink is moved back, or muted if it can't be moved;
- a stream of another session that asked for its own sink (`target.object`) but plays on this
  one (an unpinned stream of an older build following the default) is moved back to its sink;
- if the default sink became a reference sink while the default from before `start` still
  exists, that default is set back with `pactl set-default-sink` (WirePlumber remembers that
  choice, so this only happens when something already went wrong).

Every change of routing goes to `logs/guard.log` with its Unix time. Check `pactl
get-default-sink` before and after a session anyway.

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
ref-driver drag 100 100 200 150          # left-button drag, 4 px steps 20 ms apart
ref-driver drag 90 150 560 150 --step 2 --delay 30 --button right
ref-driver key Return                    # key chords: Escape, BackSpace, F1, Up, ctrl+s, a, ...
ref-driver type "Tess"                   # ASCII text, one key at a time
ref-driver focus-out                     # the game goes to the background
ref-driver focus-in                      # and comes back
ref-driver sleep 500                     # wait (for scripts)
ref-driver settle --quiet 800            # wait until the screen stops changing
```

Input goes through XTEST into gamescope's Xwayland. Each event is followed by a 40 ms pause so
the game sees separate messages. After a click that changes screens, wait (about 1–3 s; the
game plays a sound and fades) before the next action; `settle` can return too early when a
transition starts after a pause, so prefer a fixed wait plus a screenshot check.

**Drag** presses at the start point, moves in steps of at most `--step` pixels (default 4)
with `--delay` ms after each (default 20), and releases at the end point: about 200 px/s, so a
640-pixel drag takes about 3 s. With the defaults a path drag across the park view lays a
continuous path; with `--step 16 --delay 40` it leaves gaps.

**Focus.** `focus-out` makes the game lose the input focus as if the player had switched to
another program; `focus-in` gives it back. Both print where the X input focus now is (`status`
shows it too). Wine 11 takes the foreground window from the root window's
`_NET_ACTIVE_WINDOW` property, which gamescope advertises but never sets, not from X focus
events. So `focus-out` sets the X focus to none and `_NET_ACTIVE_WINDOW` to the root window;
Wine then makes its desktop window the foreground and the game inactive (with
`REF_DRIVER_WINEDEBUG=+win` the session log shows a `set_foreground_window` to the desktop
window).
`focus-in` points both at the game window again, and Wine reactivates it. The state stays
until the next `focus-in`/`focus-out`: clicks and keys don't bring the focus back, and keys
typed while the focus is away go nowhere.

### Action log

Every command that acts on the game (`start`, `stop`, `click`, `move`, `drag`, `key`, `type`,
`focus-out`, `focus-in`, `record`, `burst`) appends a line to `$SIMPARK_REF/logs/actions.log`
(started afresh by `start`):

```text
# start_unix_ms	end_unix_ms	result	command
1796060280538	1796060281100	ok	type Ranger
1796060279566	-	note	recording target/scratch/rec2.wav starts (sample 0)
```

`record` adds a `note` line with the time of its first sample, so a sound at *t* seconds into a
recording happened at that time + 1000 *t* ms, comparable with the actions' times.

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

### Burst

```sh
ref-driver burst --count 16 --fps 8              # 2 s of animation at 8 frames a second
ref-driver burst --count 30 --interval 50 --cursor --out ~/runs/walk
```

Takes `--count` frames (at most 500) due at start + *k* × interval (`--fps`, default 8, or
`--interval` in ms), keeps them in memory and writes them afterwards as `<out>/NNNN.png`, so
encoding doesn't slow the series down. `<out>/burst.csv` has each frame's actual time:

```text
frame,unix_ms,offset_ms,late_ms,file
1,1796059668051,125.1,0.1,0001.png
```

A frame taken late (the previous capture took longer than the interval) is taken at once, not
skipped, and `late_ms` says by how much. One capture takes about 50 ms with a debug build, so
up to about 20 frames a second keep their schedule. `--out` defaults to
`$SIMPARK_REF/bursts/<unix ms>/`.

### Record sound

```sh
ref-driver record --duration 10                 # 10 s to recordings/<unix ms>.wav
ref-driver record --out a.wav                   # until Ctrl+C
ref-driver record --background --out b.wav      # returns at once ...
ref-driver click 212 185                        # ... act ...
ref-driver record --stop                        # ... and stop it
```

Records the session's sink monitor with `parec` into a 16-bit PCM WAV, by default at the game's
own format, 22,050 Hz mono (`--rate`, `--channels`). The WAV header is rewritten after every
chunk, so the file is valid at any moment, also after Ctrl+C or a kill. At the start it prints
`recording <file> from unix_ms <t> (...)`, where *t* is the estimated time of the first sample,
and adds the same to the action log; at the end it prints the length and the peak level
(`peak 29403 (-0.9 dBFS)`; silence is `peak 0 (-inf dBFS)`).

`--background` runs the recorder as its own process (output in `logs/record.log`) until
`record --stop`, `stop`, or `--duration`. One background recording at a time per root.

Sounds appear in a recording about 0.3 s after the action that caused them (typed keys on the
name screen: action log time + 0.3 s), which is the game's and the sound server's buffering.
Recordings are game-derived: keep them out of the repository.

### View origin

```sh
ref-driver click 608 285        # open the park map
ref-driver origin               # rectangle: (336, 111)-(355, 137) / origin: (29, 16)
ref-driver origin --image map.png --map-size 128
```

Reads the park view's origin tile from the open park map: it finds the magenta (palette 253)
rectangle that marks the area in view, and turns its top-left corner into (*ox*, *oy*) with the
map geometry of `docs/research/behaviour/park-rendering.md` (map image 320 px square at
(160, 55), *S*/(2*W*) = 1.25 px per step on a 128-tile park). The corner's position is rounded
down to whole pixels, so *ox* − *oy* and *ox* + *oy* are taken as the next whole numbers up;
if they come out with different parity the reading is off by one and it prints the unrounded
values instead. Checked against the compass: 8 steps up moved it from (29, 16) to (21, 8),
8 steps right from there to (29, 0). The map must be open (and not covered by a dialog).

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

**Watched regions** (added by O4). For runs of an hour or more, keeping every screenshot
costs about 1 GB an hour at one sample a second. Instead, watch the parts of the screen where
something is expected to happen:

```sh
ref-driver sample --every 1 --duration 6000 --changed-shots \
    --region mail=0,436,40,40 --region left=0,146,80,200 --region elm=340,66,90,145
```

Each `--region name=x,y,w,h` (repeatable; names are letters, digits, `_` and `-`) adds a
column `name` to `samples.csv`: the number of pixels in that rectangle that differ from the
previous sample (0 in the first row). `--changed-shots` keeps the first screenshot and every
one where some watched region changed, and nothing else. Examples from O4's runs: the
new-mail flag (`mail=0,436,40,40`, sprite 312 at (10, 450)), Rizzo's left-edge peeks
(`left=0,146,80,200`), his bottom peek (`bottom=288,396,64,84`), and a box around each
planted tree (a stage change shows up as a large change in one box, a season change in all of
them at once). Animals walking through a region also count, so expect some noise.

A capture that fails while the game is still running (for example a drop-down menu closing
mid-capture) doesn't end the run: that sample is skipped, a `# sample N skipped: …` line goes
to stdout, and its number is missing from `samples.csv`. The new-mail flag toggles every
500 ms, so an interval that is a multiple of 0.5 s can miss its flashing; use an odd interval
such as 0.3 s to watch it.

### Save and menus

```sh
ref-driver save P1 --copy-to ~/runs/saves   # Park > Save… as C:\SIMPARK\P1.prk, then close
ref-driver menu fire                        # Disasters > Fire from the park view
ref-driver menu pause --in-computer --stay  # the computer is already open; leave it open
```

`save` opens the computer (Computer button), picks Park > Save…, types the name, presses
Return and closes the computer again, then waits until the file is written and prints its
path (with `--copy-to`, the copy's). Names are 1–32 letters, digits, `_` or `-`; an existing
name is refused, since the game would ask to replace it. `menu` picks a Disasters or Options
item by name: `fire`, `kudzu`, `dump`, `aliens`, `no-disasters`, `pause`, `sound-off`,
`background-off`, `rizzo-off`. Both take `--in-computer` (don't press the Computer button)
and `--stay` (don't close it). The clicks are the coordinates of `screen-tour.md` §6.3 and §8.
A save stalls the clock briefly (O3b: about 10 s, two weeks of game time, for the manual
sequence).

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

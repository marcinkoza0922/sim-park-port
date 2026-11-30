# Game shell (`park-game`)

The `park-game` binary: the start-up sequence, the launch screens and the park view of the
original, on `park-platform`, driving `park-sim` and drawing the park with `park-render`.
Behaviour comes from the reviewed specs: `interface.md` (R3, the main one), the display parts
of `clock-and-money.md` (R1), §11–§12 of `park-rendering.md` (R2) and "Tools and cursor" and
"Sounds" of `objects.md` (R4), checked against the running original (`ref-driver`, O1's
screen tour). This note records how the shell is built, the decisions taken where the specs
are silent, and how each screen compares with the original.

Status: wave 2 (task 2C). `park-sim` and `park-render` are contract stubs while this is
written: the park view shows black, the map previews are blank, and the sim places nothing.
The shell only consumes their public API; the coordinator wires the real implementations in
when 2A and 2B merge.

## Requirements

- Every screen of R3 up to and including the park view, at 640 × 480, with the park view's
  size a parameter (roadmap D6 wants a larger view later).
- Every player action becomes a `park_sim::Command`; the sim ticks once per 125 ms while the
  park view is open and not paused; `Event`s come back and choose sounds.
- Portable: no paths in the code, no desktop assumptions, nothing OS-specific. The game data
  directory comes from the command line, then `$SIMPARK_DIR`, then `./SIMPARK`
  (`GameData::locate`).
- Never needs a window to be tested: a headless mode runs scripted input and writes frames.

## Structure

```
main.rs ── CLI ── Shell (impl park_platform::Game)
                    ├─ Common: GameData, Fonts, Sounds, Sim, ParkRenderer, Setup, clock, pointer
                    ├─ Screen (state machine) ─┬─ Startup: logo → INTRO.SMK → title → BOSS.SMK
                    │                          ├─ MainMenu ── Name ── Location ── MapChoice
                    │                          └─ ParkScreen: controls, map window, PDA frame,
                    │                                         menu bar, message boxes
                    └─ Tooltip
headless.rs ── Headless: the same Shell, a script of inputs, frames to PNG
```

| Module | What |
|---|---|
| `shell` | `Shell`: the `Game` impl. Converts platform events to `Input`, advances the clock by 25 ms per update, routes to the screen, switches screens on `Next`, keeps the tooltip. |
| `screen` | `Screen` (one variant per screen) and `Next` (where to go). Screens are plain structs with `input`, `update`, `draw` and `tip`; the enum dispatches, so tests can look inside (`Screen::Park(p)`). |
| `common` | `Common`: what every screen shares. `Common::apply` sends a command to the sim and logs it. |
| `launch/*` | Start-up sequence and the four launch screens. |
| `park` and `park/*` | The park view: `layout` (rectangles from the view's size), `tools` (tool and cursor rules), `compass`, `cards` (strip paging), `status` (date and money), `map_window`, `extras` (cheat buffer, mail flag, PDA frame), `menu` (menu commands, message boxes, tool actions), `reactions` (events to sounds, ambient calls, local adapters), `draw`. |
| `ui/*` | Labels, sprites, rectangles; `tooltip`, `dialog` (message boxes), `menubar`. |
| `text` | Fonts A–F (and one for the port's menus) rasterised once at start-up. |
| `sound` | Interface sounds by number, the scroll loop, the music, Sound Off / Background Sounds Off, the main-menu shutdown. |
| `video` | Full-screen Smacker playback for the start-up sequence. |
| `save` | Saving and opening parks in the port's format. |
| `headless` | Scripted runs and PNG frames. |

### Screens as a state machine

```
Startup ──> MainMenu ──New Park──> Name ──Next──> Location ──Next──> MapChoice ──Start──> Park
   │          │  ^  ^               │ Back          │ Back              │ Back            │
   │          │  │  └───────────────┘               v                   v                 │
   │          │  │                                  Name             Location             │
   │          │  └──── a saved park that doesn't load ───┐                                │
   │          └──Play a Saved Park──> LoadPark ──────────┴──> Park <──── Park > Open ──────┤
   │                                                                Park > New (Yes) ──> Name
   └── a saved park on the command line skips the start-up sequence (LoadPark)
Exit (menu), Park > Exit (Yes / No to saving) ──> Quit
```

Each screen is built fresh on entry (`Screen::enter`); what must survive a screen change
lives in `Common` (setup choices, the sim). Entering the main menu shuts the sound system
down and leaving it starts it again (R3, "Sound system around the menus").

### Time

- One `Game::update` is 25 ms of shell time (`Pacing::fixed(40.0)`). Every timer is in shell
  milliseconds: the 2 s logo, video frames, the 100 ms compass steps, the 125 ms sim tick, the
  5 s mail check and 500 ms flashes, the 10 s ambient calls.
- The sim ticks when 125 ms of shell time have passed in the park view, unless the park is
  paused (`Command::SetPaused`) or a message box is up (Windows message boxes are
  task-modal, so the original's clock stops behind them). The PDA and the map window don't
  stop the clock (O1 saw time pass in the PDA).
- The renderer's `RenderTime` is shell time since the park view opened, so idle animation
  runs while paused, as the contract allows.

### Input

The original reacts to the pointer, the left button and typed characters only. `input.rs`
reduces platform events to `Move`, `Press`, `Release` and `Char` (Backspace as `'\u{8}'`,
Enter as `'\r'`, Escape and Android's Back as `'\u{1b}'`, Ctrl+V as `'\u{16}'`). Touch is
the pointer plus the left button. Controls act on the press, as in the original.

### Drawing

Every frame is drawn in full: the park through `ParkRenderer::draw`, the footprint outline
through `draw_outline`, then the controls, the open window, the menu bar, a message box and
the tooltip. At 640 × 480 this is cheap; the renderer may later want dirty rectangles.
Interface sprites go through `park_render::blit` (top-left = position + hotspot).

### The park view's size

`ParkLayout` computes every rectangle from the park view's rectangle, following R3's
placement rules (compass 8 px from the top and right, tool column 10 px from the right and
centred, category column centred, card strip on the bottom edge, cards per page = slots − 1,
map window ⅔ of the smaller side). At 640 × 480 they equal R3's numbers (tested).
`Options::view_size` sets it; this wave always uses the framebuffer.

## Decisions

### Fonts

The original draws with Windows' Arial through GDI, without anti-aliasing (256 colours). The
port bundles **Liberation Sans** Regular and Bold (`crates/park-game/fonts/`, SIL OFL 1.1 with
Reserved Font Name, licence alongside): metric-compatible with Arial, so widths and line
breaks match. Glyphs are rasterised once at start-up with swash (hinting on) and thresholded
at 50 % coverage to one bit. Sizes are em sizes as R3 says; GDI's cell height is reproduced
by rounding the ascent up (Arial 16: cell 18). Weights 600 and 900 use Bold: Liberation has
no semibold or black, and GDI also falls back to Bold for Arial at those weights. The port's
own menu bar and message boxes use a regular 13 px face.

### Tooltips

R3's placement: font B, black on white, a box 4 px larger than the text, centred on the
control 5 px below it (cards: 19 px above), kept on screen. The port draws a one-pixel black
border. A press hides the tooltip until the pointer reaches another control.

### Menu bar and message boxes

The original shows its Windows menu bar while the pointer is in the top 10 px of an in-game
screen, and uses Windows message boxes. The port draws both itself in a Windows 95 style
(system colours 7, 248, 255, 0): the bar appears when the pointer enters the top 10 px and
stays while it is over the 19 px bar or a menu is open. Menus and items are R3's. Enabled
now: Park > New, Open..., Save..., Exit; Options > Pause Simulation, Sound Off, Background
Sounds Off (with check marks). Greyed: Minimize (no platform API), the Disasters menu (wave
3), Rizzo Off (3G), About (credits not specified). Message boxes are modal, centred, with the
original's texts; Enter picks the first button, Escape cancels, a button's initial letter
picks it.

### Cursors

`park-platform` has no cursor API, so the shell can't change the pointer. The rule is
implemented and tested (`Tool::cursor`: the tool's button number, 30–32 and 50–56; the arrow
over menus and windows; `ParkScreen::cursor`), ready for a platform call. The hourglass is
not needed: loading takes no visible time.

### Sounds and music

- Interface sounds by number from `SOUNDZ.SPD`, decoded on first use. Every sound started is
  logged by number (`Sounds::log`), which the tests and `--trace` use.
- The command events map to sounds as R3 and R4 say: plant, animal and structure placed
  (20023–20025), bulldozer and terrain changes (20027), the net (20026), refusals for natural
  species (20065; People Stuff refusals are silent), CATSNDOGS (4003), MERRYMERRY (20061).
  Each sound plays at most once per command.
- The scroll loop 20001 plays at high priority while the compass or the map is held.
- Music: `BACKGND.DWD` streams and loops from the name screen on, unless Background Sounds
  Off. R1 mentions separate ambience tracks for winter and disasters, but only one music file
  exists; which sounds those are is a question for research.
- Ambient calls every 10 s (R3): up to 20 random picks among all object types with the
  shell's own generator; the "has a call" flag is taken to be "sound 21000 + type exists".
- `--mute` and the headless mode open no device.

### Start-up videos

`INTRO.SMK` and `BOSS.SMK` are found through `[smacker] path` in `SIMPARK.INI` (falling back
to `DATA`), decoded by `park-smacker` and drawn centred with their own palette. A missing or
undecodable file counts as finished; the player's rip has 864-byte single blank frames, which
show black for one frame time. The title (sprite 2) stays 500 ms: the original shows it while
building its data, which the port has done before the logo.

### Saved parks

The original uses Windows file dialogs. This wave has none: Park > Save writes
`<park name>.spk` (the sim's own format) into the save directory (`--save-dir`, else the
current directory), Park > Open and Play a Saved Park open the newest `.spk` there, and a park
named on the command line opens straight away, skipping the start-up sequence as the original
does. A failed load returns to the main menu with a message.

### Exiting

Park > Exit follows R3: "Are you sure you want to exit SimPark?" in the first week of a new
park, otherwise "Do you want to save your game before leaving SimPark?" (Yes saves and quits,
No quits, Cancel stays). `park-platform` exits right after delivering `CloseRequested`, so
closing the window can't be cancelled; the shell starts the same question, but the window is
already gone. See the requests below.

### Other decisions

- The seed is taken from the clock, as the original seeds from uptime; `--seed` fixes it and
  the headless mode uses 1.
- The name field takes letters, digits, space and punctuation (and non-ASCII letters, which
  Windows-1252 has), up to 16 characters; each typed character, Backspace and Enter included,
  plays 20072.
- The climate gauges on the location screen: R3 leaves their drawing unstudied; the port draws
  the two tubes (sprites 88, 89) with a blue rain column and a red temperature span, and the
  values from R1's climate table.
- Tool buttons: Park Map and Computer leave the active tool as it is (only the strip closes).
- The PDA (task 3F fills it): the body, the welcome page with its text, the tab highlights and
  the page backgrounds that R3 names; clicking outside closes it (20022), tabs play 20029.
- The card strip asks `Sim::cards`; while that is the contract stub returning nothing, a local
  adapter lists the category's types with a card picture (natural types by name, People Stuff
  in table order, the three ranger-class cards left out), at full price and rated good.
- Microphone: the shell plays 20010 when something is under the pointer, and 4003 on Kudzu;
  the spoken report is wave 3.

## Testing

- Unit tests: R3's rectangles at 640 × 480 and their scaling to a larger view (`layout`), menu
  label hit areas, name typing rules, difficulty rectangles, tooltip placement and dismissal,
  tool and category click rules, cursor numbers, drag repeat, compass zones, sectors (around
  both boundary slopes), steps, limits and timing, card paging and memory, card frames and
  captions, date and money formatting, season icons, the map window's geometry, its diamond,
  the origin formula against the ideal inverse and a round trip, cheat words, the mail flag,
  the PDA frame and tabs, message boxes, the menu bar.
- `tests/flow.rs` (needs the player's files, skipped otherwise): a headless run from the logo
  through the menus into the park view checking screens, sounds and commands; a key during
  the logo skipping the intro; category tools, the strip, paging, card selection, planting by
  dragging (one `Place` per tile) and the bulldozer (one `Bulldoze` per move); a held compass,
  the eye, the map window moving the view and closing with `SetLayers`, WARBUCKS, and Park >
  Exit in the first week.
- `park-game --script FILE --out DIR [--trace]` runs a script headless and writes the `shot`
  frames (format in `headless.rs`).

## Comparison with the original

(See below; filled in from the comparison sessions.)

## Open questions

(See below.)

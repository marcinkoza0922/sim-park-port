# Game shell (`park-game`)

The `park-game` binary: the start-up sequence, the launch screens and the park view of the
original, on `park-platform`, driving `park-sim` and drawing the park with `park-render`.
Behaviour comes from the reviewed specs: `interface.md` (R3, the main one), the display parts
of `clock-and-money.md` (R1), §11–§12 of `park-rendering.md` (R2) and "Tools and cursor" and
"Sounds" of `objects.md` (R4), checked against the running original (`ref-driver`, O1's
screen tour). This note records how the shell is built, the decisions taken where the specs
are silent, and how each screen compares with the original.

Status: wave 4 complete (tasks 4A–4D) and wave 5 complete (tasks 5A–5D) on `park-sim`, `park-render` and `park-platform`. The
shell only consumes their public API. Wave 2I brought it in line with R12's answers; wave 3
added the PDA (3F), Disasters menu (3E) and Rizzo (3G); wave 4C added Elk Ranger Certificate PNG
export, the portable Save/Open file picker, persistent `config.ini` settings, D6 larger park
views and PDA scrollbar thumb dragging; wave 4D wired original `.PRK` import (`Sim::open_any`),
custom tool cursors (`GameData::cursor` → `Context::set_cursor`), `Park > Minimize`
(`Context::minimize`), and window close-request veto (`Config::exit_on_close = false`), and
exposed `park_game::cli::run()` for both `park-game` and the root `sim-park-port` binary; wave 5C
added menu bar hover & active highlighting, Arrow/WASD keyboard viewport scrolling, `Park > Print...`
and PDA print-button PNG exports, `Options > Settings...` overlay hooks, bus volume controls, and
extended `config.ini` settings (`scaling`, `wasd_scroll`, `effects_volume`, `music_volume`);
wave 5D added `park-platform`'s native-DPI `egui` overlay, the `SimPark Settings` window
(`settings_ui.rs`), `--scaling integer|fit`, and live scaling/fullscreen/D6 wiring in `Shell`.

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
                    │                          └─ ParkScreen: controls, map window, PDA, About box,
                    │                                         menu bar, message boxes
                    └─ Tooltip
headless.rs ── Headless: the same Shell, a script of inputs, frames to PNG
```

| Module | What |
|---|---|
| `shell` | `Shell`: the `Game` impl (`update`, `event`, `draw`, `overlay`). Converts platform events to `Input`, advances the clock by 25 ms per update, routes to the screen, switches screens on `Next`, keeps the tooltip, and flushes cursor/scaling/fullscreen/minimize/quit to `park-platform`. |
| `settings_ui` | Native-DPI `SimPark Settings` `egui` window (`Options > Settings...`): Display (scaling, fullscreen, D6), Controls (WASD), Audio (toggles & volume sliders), and Rizzo, persisting changes live to `config.ini`. |
| `screen` | `Screen` (one variant per screen) and `Next` (where to go). Screens are plain structs with `input`, `update`, `draw` and `tip`; the enum dispatches, so tests can look inside (`Screen::Park(p)`). |
| `common` | `Common`: what every screen shares. `Common::apply` sends a command to the sim and logs it. |
| `launch/*` | Start-up sequence and the four launch screens. |
| `park` and `park/*` | The park view: `layout` (rectangles from the view's size), `tools` (tool and cursor rules), `compass`, `kb_scroll` (Arrow/WASD viewport panning), `cards` (strip paging), `status` (date and money), `map_window`, `extras` (cheat buffer, mail flag), `menu` (menu commands, message boxes, tool actions), `reactions` (events to sounds, ambient calls, local adapters), `draw`. |
| `pda` and `pda/*` | The PDA: frame, tabs, every page and the About box, with their own design note, [`pda.md`](pda.md). |
| `ui/*` | Labels, sprites, rectangles; `tooltip`, `dialog` (message boxes), `file_dialog` (portable Save/Open file picker), `menubar`. |
| `text` | Fonts A–F, the port's menu/dialog face, PDA faces, and `Cert` (~8 pt Liberation Sans for the Ranger certificate), rasterised once at start-up; includes RGBA drawing for certificate export. |
| `sound` | Interface sounds by number, the scroll loop, the music, Sound Off / Background Sounds Off, per-bus effects/music volume, the main-menu shutdown. |
| `video` | Full-screen Smacker playback for the start-up sequence. |
| `cli` | CLI parsing (`clap`), `config.ini` + CLI resolution, windowed (`park_platform::run`) and headless (`--script`) entry point shared by `park-game` and `sim-park-port`. |
| `save` | Listing, saving (`.spk`) and opening (`.spk` and original `.PRK` via `Sim::open_any`) parks. |
| `certificate` | Elk-level Ranger Certificate PNG export (`events.md` §6): `SIMPARK.SMK` BMP decode, civil-date formatting, 10-character verification code, text overlay at `(45, H - 25)`. |
| `export` | PNG export for `Park > Print...` (`<name> - Park View.png`) and the three PDA print buttons (cropped 576 × 475 PDA body). |
| `config` | Persistent `config.ini` (`key = value`) settings with per-platform config-directory resolution and CLI override merging. |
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
  milliseconds: the 2 s logo, video frames, the 125 ms compass steps, the 125 ms sim tick, the
  5 s mail check and 500 ms flashes, the 10 s ambient calls.
- The park view runs a **frame** every 125 ms of shell time: the compass step, then the sim
  tick unless the park is paused (`Command::SetPaused`). The PDA and the map window don't
  stop it (O1 saw time pass in the PDA).
- **Frames stop** while the window isn't the active application or a message box is open
  (settled by R12, `clock-and-money.md` "Background and modal dialogs"): the date, the sim,
  the compass, the fires' animation, the mail check and the ambient calls all stand still,
  and the time isn't caught up: the next frame comes 125 ms after the return. "Active" is
  `park-platform`'s `Event::Focus` (and `Suspended`/`Resumed` on Android), kept in
  `Common::active`; those events already existed, so `park-platform` is unchanged. Headless
  scripts can say `focus out` and `focus in`, like `ref-driver`.
- The time that passes with the park open but no ticks (paused, in the background, behind
  a message box) goes to the sim's session clock as one `Command::Elapsed` when ticks
  resume (`park/clock.rs`), so a long pause still makes an evaluation on resume. The view
  also tells the sim its camera (`SetViewRect`, when it changes), the map window and the
  PDA opening and closing (`SetScreen`), and every press in the park view (`Touch`, Rizzo's
  idle time); `docs/design/sim.md`, Wave 3 contract. The renderer has no clock any more:
  every frame, the fires' included, comes from sim state.

### Input

The original reacts to the pointer, the left button and typed characters only. `input.rs`
reduces platform events to `Move`, `Press`, `Release`, `Char` (Backspace as `'\u{8}'`,
Enter as `'\r'`, Escape and Android's Back as `'\u{1b}'`, Ctrl+V as `'\u{16}'`), and
`ScrollKey(ScrollKey, bool)` for Arrow keys and `W`/`A`/`S`/`D`. Touch is
the pointer plus the left button. Controls act on the press, as in the original.

- **Keyboard viewport scrolling** (`park/kb_scroll.rs`, wave 5C): Arrow keys always pan the park
  viewport, and `W`/`A`/`S`/`D` pan when `config.wasd_scroll` is `true` (default `true`). Pressing
  `W`/`A`/`S`/`D` without Ctrl/Alt/Logo emits both `Input::Char` and `Input::ScrollKey` so text
  entry (Name screen, FileDialog) and park-view cheat codes (`WARBUCKS`, `CATSNDOGS`, `SDI`) keep
  working seamlessly. Auto-repeat presses ignore `ScrollKey`, while key releases always clear the
  held bit. Held keys are also cleared on focus loss (`Event::Focus(false)` / `Event::Suspended`)
  and whenever any modal (`dialog`, `file_dialog`, `settings_open`), overlay (`Map`, `Pda`),
  `about`, open menu drop-down, or Rizzo appearance is active. Active held keys resolve to the
  compass's exact 8 directions (`compass::Dir8`) and step `origin` on the 125 ms park frame tick;
  keyboard panning is intentionally silent (it does not loop sound `20001`, unlike compass/map
  dragging).

### Drawing

Every frame is drawn in full: the park through `ParkRenderer::draw`, the footprint outline
through `draw_outline`, then the controls, the open window, the menu bar, a message box and
the tooltip. At 640 × 480 this is cheap; the renderer may later want dirty rectangles.
Interface sprites go through `park_render::blit` (top-left = position + hotspot).

### The park view's size (D6)

- Start-up and launch screens always run at 640 × 480 (integer scaled by `park-platform`).
- In `Screen::Park`, when `resizable_park_view` is enabled (the default) and the window grows
  beyond 640 × 480, `Shell` picks an integer scale `s = preferred_scale.clamp(1, min(w/640, h/480).max(1))`
  and resizes the framebuffer to `(w / s, h / s)` clamped to `640..=1920` × `480..=1200` (or
  uses `Options::view_size` if explicitly set). Leaving `Screen::Park` (e.g. Park › New) resizes
  the framebuffer back to 640 × 480.
- `ParkLayout` recomputes every edge-anchored control whenever `Common::size` changes (compass
  8 px from top-right, tool column 10 px from right and centred, category column centred, card
  strip along the bottom with `cards_per_page()` updating any open strip, map window ⅔ of the
  smaller side). The 640 × 480 overlays (`Pda` and `About`) are centred inside `Common::size`
  with matching draw and pointer offsets (`pda::widgets::panel_offset` / `draw_centred_panel`);
  `Dialog`, `FileDialog`, `MenuBar`, `Tooltip` and `RizzoShell` adapt to `Common::size` directly.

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

R3's placement as R12 corrected it, which is what 2C had observed: font B, Arial 12 regular
(the reference's "Back" box is 31 × 18 with 9 px capitals), black on white, a box 4 px
larger than the text, no border, centred on the control (left = ⌊(left + right) / 2⌋ −
⌊*w* / 2⌋ − 2) with its top 5 px below the control, shown at once. A box that would reach the
right or bottom edge is moved to end one pixel before it (a card's tooltip ends on row 478;
the Computer button's isn't pushed left). Only the PDA's Identa-Species answer buttons (3F)
put it above, with its top at the control's top − 19; every other control, cards included,
uses below.
The tooltip hides when a tool, card or PDA tab is chosen and reappears only on another control;
other presses (layer buttons, show/hide toggles) keep it.

### Menu bar and message boxes

The original shows its Windows menu bar while the pointer is in the top 10 px of an in-game
screen, and uses Windows message boxes. The port draws both itself, the bar in the colours
seen in the reference (white bar rows 0–18, open or hovered titles on blue, palette 41, with white
text; white drop-downs with a grey border and separators, palette 71; 18 px items, with hovered
enabled items drawn in blue with white text and a white check mark when checked; separators and
disabled items are never hover-highlighted). It appears when the pointer
enters the top 10 px and stays while the pointer is over the bar or a menu is open. Menus and
items are R3's plus Page Setup..., Print... (seen in the reference) and Options > Settings... (a
port addition under a separator at the bottom of Options). Enabled: Park >
Minimize, New, Open..., Save..., Print Certificate (when Elk class), Print... (PNG export of a
clean park-view snapshot), Exit; Disasters > Fire,
Kudzu, Garbage Dump, Alien Invasion, No Disasters; Options > Pause Simulation, Sound Off,
Background Sounds Off, Rizzo Off, Settings... (opens `Common::settings_open` for the native-DPI
`egui` overlay); About > About SimPark... (opens the About box, 3F,
[`pda.md`](pda.md)). Greyed: Page Setup... (no native printer setup; printing exports PNGs).
Message boxes are modal, centred, with the
original's texts; Enter picks the first button, Escape cancels, a button's initial letter
picks it.

### Cursors

`Shell` syncs `ParkScreen::cursor()` (`Tool::cursor`: the tool's button number, 30–32 and 50–56;
`None` over menus, dialogs and overlays) to `park-platform`'s `Context::set_cursor` using
`GameData::cursor(id)` (decoded from `SIMPARK.EXE`'s `RT_GROUP_CURSOR` resources), falling back
to `Cursor::Default` when `SIMPARK.EXE` is absent or on non-park screens. The hourglass is not
needed: loading takes no visible time.

### Sounds and music

- Interface sounds by number from `SOUNDZ.SPD`, decoded on first use. Every sound started is
  logged by number (`Sounds::log`), which the tests and `--trace` use.
- The command events map to sounds as R3 and R4 say: plant, animal and structure placed
  (20023–20025), bulldozer and terrain changes (20027), the net (20026), refusals for natural
  species (20065; People Stuff refusals are silent), CATSNDOGS (4003), MERRYMERRY (20061).
  Each sound plays at most once per command.
- The scroll loop 20001 plays at high priority while the compass or the map is held.
- Per-bus volume percentages (`0..=100`, persisted in `config.ini` as `effects_volume` and
  `music_volume`) drive `park_audio`'s `Bus::Effects` and `Bus::Music` via
  `Sounds::set_effects_volume` / `Sounds::set_music_volume` (applied at startup and live from
  Settings).
- **Music** (settled by R12, `interface.md` question 26): `BACKGND.DWD` streams and loops
  only while the park view is open (new or loaded park), unless Background Sounds Off. The
  launch screens are silent. Leaving the park view (Park > New, Open, quitting) stops it, and
  the next park view starts it from the beginning, so Park > Open restarts it. Winter has no
  track of its own. While any fire exists sound 2005 loops on top (wave 3, 3E).
- Ambient calls every 10 s (R3): up to 20 random picks among all object types with the
  shell's own generator; the "has a call" flag is taken to be "sound 21000 + type exists".
- `--mute` and the headless mode open no device.

### Start-up videos

`INTRO.SMK` and `BOSS.SMK` are found through `[smacker] path` in `SIMPARK.INI` (falling back
to `DATA`), decoded by `park-smacker` and drawn centred with their own palette. A missing or
undecodable file counts as finished; the player's rip has 864-byte single blank frames, which
show black for one frame time. The title (sprite 2) stays 200 ms: the original shows it while
building its data (the reference is at the main menu 2.5 s after its window appears, the logo
taking 2 s), which the port has done before the logo.

### Saved parks, certificate export and settings (4C)

- **Portable Save / Open picker** (`ui/file_dialog.rs`): drawn modal dialog matching the shell's
  bevelled message-box style (works identically across Linux, Windows, macOS, Android and
  headless with zero native-dialog dependencies).
  - *Open* ("Load a Saved Park"): opened by Main Menu › Play a Saved Park and Park › Open...;
    lists `.spk` and `.prk` files in `save_dir` sorted newest first, supports click, double-click,
    scrollbar arrows/track/thumb, Enter and Escape. `save::open` calls `Sim::open_any`, seamlessly
    opening both port `.spk` saves and original `.PRK` saves. Direct CLI park loading skips the
    start-up sequence for both formats.
  - *Save* ("Save Park"): opened by Park › Save... (and Save-before-Exit › Yes); pre-fills the
    editable filename field with the sanitised park name (auto-appending `.spk`), lists existing
    `.spk` files, and shows an overwrite confirmation dialog before replacing an existing file.
- **Ranger Certificate PNG export** (`certificate.rs`): Park › Print Certificate is listed and
  enabled only while `ranger_class == RangerClass::Elk` (`events.md` §6). Decodes `SIMPARK.SMK`
  (`park_formats::bmp::Bmp`) to RGBA, generates the 10-character code (alphanumerics drawn from
  `0..127` upper-cased, 6th char from last char of name, 7th from 2nd char of `MM/DD/YY`), draws
  `*name* *MM/DD/YY*    *CODE*` in black on white (~8 pt Liberation Sans) at `(45, H - 25)`, and
  exports `<sanitised name> - Certificate.png` into `save_dir` via `park_platform::headless::write_png`.
- **Park view & PDA PNG export** (`export.rs`, wave 5C): `Park > Print...` renders a clean
  park-view snapshot (without menu bar, dialogs, outline, or Rizzo) to RGBA via
  `park_platform::convert::to_rgba` and writes `<sanitised name> - Park View.png` in `save_dir`.
  The three PDA print buttons (*Species Checklist*, *Park Census*, *Population Graphs*) render the
  current PDA page onto a 640 × 480 framebuffer, crop the 576 × 475 PDA body at `(32, 2)`, write
  `<sanitised name> - <Page>.png` in `save_dir`, and display a confirmation dialog.
- **Persistent settings & overlay hooks** (`config.rs`, `common.rs`): flat `key = value`
  `config.ini` stored in the platform config directory (Unix XDG / `~/.config/simpark`, Windows
  `%APPDATA%\SimPark`, macOS `~/Library/Application Support/SimPark`, `None` on Android). Stores
  `game_dir`, `save_dir`, `scale`, `fullscreen`, `sound_off`, `music_off`, `rizzo_off`,
  `resizable_park_view` (default `true`), `scaling` (`integer` | `fit`, default `integer`),
  `wasd_scroll` (default `true`), `effects_volume` (`0..=100`, default `100`), and `music_volume`
  (`0..=100`, default `100`). Controlled by `--config <PATH>` and `--no-config` (headless
  `--script` defaults to `--no-config`). CLI flags (`--scaling integer|fit`, `--fullscreen`,
  `--scale`, etc.) override file settings; toggling Sound Off, Background Sounds Off or Rizzo Off
  in the menu or changing any control in `SimPark Settings` persists the updated file immediately.
- **Native-DPI `SimPark Settings` overlay** (`settings_ui.rs`, `shell.rs`, wave 5D): opened via
  `Options > Settings...` (`Common::settings_open`), rendered by `Shell::overlay` above the 8-bit
  framebuffer via `park-platform`'s `egui` pass (returning immediately with 0 shapes when closed).
  Exposes Display (`Integer (sharp pixels)` vs `Fit (fill window)` scaling, `Fullscreen`,
  `Resizable park view (larger than 640×480)`), Controls (`WASD viewport scrolling` with
  "Arrow keys always scroll" note), Audio (`Sound effects` + `Effects volume` 0–100%,
  `Background sounds & music` + `Music volume` 0–100%), and Rizzo (`Rizzo hints & appearances`),
  plus `Close` / `×` / `Escape` dismissal. While open, park frames pause, the pointer resets to
  `Cursor::Default`, and `Shell::event` withholds park input so clicks outside the centred window
  never leak into the park. `Shell::overlay` immediately runs `sync_size()` and
  `flush_platform(ctx)` so live `ScalingMode`, fullscreen, and D6 changes apply on the same frame.

- **Android & Touch UX (`touch.rs`, `park/pan.rs`, `park/touch_overlay.rs`, `touch_ui/`)**:
  enabled automatically on Android, on the first `Event::Touch`, or via `--touch` on desktop.
  - *Touch-friendly native-DPI overlays*: Settings (`settings_ui.rs` touch layout with UI Size
    presets `Auto`/`1×`–`4×` and building-placement toggle), Save/Open Park picker
    (`touch_ui/file_picker.rs` with single-tap cards, `.spk`/`.PRK` badges, delete & overwrite
    confirmations, and native soft-keyboard filename input), Game Menu sheet & top-centre
    floating `☰ Menu` / `✕ <Tool>` HUD pills (`touch_ui/game_menu.rs`), modal confirmation
    dialogs, top-anchored Ranger Name input (`touch_ui/name_input.rs`), and first-run Android
    Data Setup (`touch_ui/setup.rs`, `BootstrapGame`). In-game art (park, PDA, map window,
    Rizzo, launch screens) stays faithfully rendered in the 8-bit framebuffer.
  - *Finger gestures*: `TouchRouter` routes 1-finger touches and promotes 2-finger drags to
    `Input::CancelPointer` + `Input::Pan` (panning even while a tool is armed); `MapPan` maps
    screen-pixel deltas 1:1 into isometric tile steps with sub-tile accumulation. 1-finger drag
    pans with no tool (or past slop for single-tap tools), tapping an active tool button again
    deselects it, active tool/category buttons show a 2 px highlight frame, People Stuff
    buildings optionally preview on drag and place on release (`touch_place_on_release`), the
    card strip supports horizontal swipe paging and timed tap captions, long-press (~450 ms)
    displays control tooltips, and all PDA lists (`pda/list.rs`) plus `FileDialog` support
    direct vertical finger-drag scrolling and touch-friendly scrollbar scrubbing.
  - *Mobile lifecycle*: tap skips start-up logos/videos; Android Back (`Key::Back` / `ESCAPE`)
    dismisses overlays, closes About/PDA/Map, clears active tools, opens the Game Menu, and
    steps backward on launch screens; `Event::Suspended` pauses live audio output
    (`Sounds::pause_output`) and writes `autosave.spk` when in a park; `touch_park_view_size`
    chooses an aspect-preserving, DPI-aware park resolution so controls remain finger-sized.

### Exiting

Park > Exit follows R3: "Are you sure you want to exit SimPark?" in the first week of a new
park, otherwise "Do you want to save your game before leaving SimPark?" (Yes opens Save Park
and quits on save, No quits, Cancel stays). `park_game::cli::run` sets `Config::exit_on_close =
false`, so clicking the window's close button in `Screen::Park` vetoes closing and runs the same
confirmation dialog (quitting via `ctx.quit()` only when confirmed); on start-up and launch
screens where no park is open, `Event::CloseRequested` quits immediately.

### Other decisions

- The seed is taken from the clock, as the original seeds from uptime; `--seed` fixes it and
  the headless mode uses 1.
- The name field takes letters, digits, space and punctuation (and non-ASCII letters, which
  Windows-1252 has), up to 16 characters; each typed character, Backspace and Enter included,
  plays 20072 (confirmed by R12, which adds that character 255, ÿ, acts as Backspace).
- The climate gauges on the location screen (R3 leaves them unstudied) are laid out as
  measured on four regions: tubes 88 at (510, 198) and 89 at (536, 198); the rain column
  (palette 210) at x 514–527 ending on row 267, ⌊rain × 66 / 60⌋ rows tall; the temperature
  span (palette 144) at x 540–546, row 253 − ⌈T / 2⌉ for T °F from the high to the low; the
  values in Arial 12 centred vertically on the column ends (rain right-aligned to x 505,
  temperatures from x 555); "Rain" and "in/yr" centred on x 517, "Temp" on 552, "°F" on 544,
  rows 182 and 276. Values from R1's climate table.
- Labels follow R12's alignment rule (`interface.md`, Text labels): a 2 px inset only at
  an edge the text is aligned to, none when centred, a multi-line block placed as a whole.
  "Choose a Park Map" is top-aligned and "New map" right- and top-aligned, as observed.
  Word wrap in multi-line labels isn't implemented: no launch label needs it.
- The park map's visible-area rectangle is clipped to the park view, not to the map image:
  near the map's corners it hangs past the image, over the panel (or above it), and the
  layer buttons are drawn over it, its lines showing only through their see-through pixels
  (observed by O2 and O3a: `m4-comparison.md`, difference D; `park-rendering.md` §12).
- The compass scrolls one step per 125 ms frame, 8 a second, the first on the first frame
  after the press (0–125 ms later), and a direction that resumes after the eye or the outer
  ring steps on the next frame (settled by R12, `park-rendering.md` §11). A hold of
  1000 ms gives exactly 8 steps.
- Tool buttons: Park Map and Computer drop the active tool as well as closing the strip
  (observed, and confirmed by R12).
- The PDA and the About box: task 3F, see [`pda.md`](pda.md). The new-mail check and the
  ambient calls pause while the PDA, the park map or the About box is up (`events.md` §5).
- The card strip shows `Sim::cards` (availability, price with free units, rating).
- Microphone: the shell plays 20010 when something is under the pointer; what follows comes
  from the sim (3G): `MicKudzu` plays 4003, `Remark` and `MicReport` go to Rizzo's voice
  channel.

### Rizzo (3G)

`park-game/src/rizzo.rs` and `rizzo/` play what the sim's Rizzo decides (`rizzo.md` §2,
§6–§10, §12; the sim side is `sim.md`, "Rizzo (3G)"). The park view owns a `RizzoShell`.

- **Videos** (`clip.rs`, `layout.rs`): each `.SMK` is decoded once through `park-smacker`,
  every frame's palette mapped to the nearest game palette entry (squared RGB distance,
  lowest index on a tie), and pixels landing on entry 253 are not drawn. Over the player's
  files every video's corner lands on 253 and the sizes, frame counts and rates are the
  spec's (`tests/rizzo.rs`). Positions are alignments in the window (left, centred,
  bottom), which at 640 × 480 are the spec's; the snack scenes are offsets from the bottom
  entry's corner. `RIZBOD` and `RIZHEAD` are random-access through the cached frames.
- **Peeks**: frames 0 to *n* − 2 at the file's rate, the picture gone when frame *n* − 2 is
  due (2.2 s, `WAVESI01` 2.75 s); a press inside its rectangle (edges included) ends it as
  clicked, other presses go to the park view as usual (tools work during a peek). The call
  starts with it on the voice channel.
- **Appearances** (`play.rs`): the steps of §6 (entry; 250 ms pause; the snack scene and
  2703; greeting; pause; fillers and lines; pause; exit with its sound), walked on the shell
  clock. A speaking step turns its scripts (`script.rs`) into one head and one body frame
  per 125 ms tick, tick *t* shown at 125 (*t* + 1) ms, the step lasting the mouth script; the
  next step starts where the last one ended. Lines take their type 8 and 9 entries (first
  text line; a missing or bad one is `R1,W99,E`), the others the built-in mouth scripts and
  the rest-pose gesture. The body and head are drawn at Rizzo's origin and origin + (62, 42).
  Between parts the last picture stays (the entry's last frame during its pause). Before the
  snack scene the park view is redrawn (the entry picture goes), and the scene's last frame
  stays on screen outside Rizzo's area (196 × 312 at his origin), which speech repaints,
  through the snack line, greeting and lines, until the exit video paints over it or the
  final redraw (R13, `rizzo.md` question 3; only `CATFLY01` reaches outside his area, and
  `JUMPDIS1`'s rectangle covers all of it). The exit clears Rizzo first, which looks the same
  as the original's composing over the park captured before the appearance.
- **Dismissal**: any press before the exit starts (one made during a pause or voice wait
  counts when it ends) cuts to the farewell 2200 + *a* with its built-in script, then the
  end, with no exit video or sound; further presses are ignored. The snack scene can't be
  stopped (R13/R14, `rizzo.md` questions 4–5): a press during it gets the farewell in full
  while the scene is held (its frame stays outside his area), then the park view is redrawn,
  the scene plays its remaining frames, 2703's sound plays with no picture while the
  post-step voice wait blocks until its audio finishes (`~3.83 s` with Sound On; `0 ms` with
  Sound Off or while a microphone report holds the voice channel), the 250 ms pause runs,
  and teardown immediately redraws the full park view (no lingering residue). Every speaking
  step likewise waits for any still-playing voice clip to finish before advancing (`rizzo.md`
  §8, R14). Keys are ignored while he speaks; during a peek they
  reach the cheat buffer, and a RIZME appearance plays over the peek, which resumes after.
- **The clock stall** (`park/rizzo_stall.rs`): while a peek or an appearance is on screen
  the park view runs no frames (no ticks, scrolling or ambient checks) and the time
  accumulates for `Command::Elapsed`; when it ends the shell sends `Elapsed`, then
  `RizzoPeekEnded { clicked }` or `RizzoDone`, and the next frame comes 125 ms later (no
  catch-up, §12). A peek arriving in the middle of an update's ticks stops the rest of them.
- **The voice channel** (`voice.rs`; `Sounds::play_voice`): one clip at a time, a new one
  cutting the old; type 10 clips by number, remarks (`RIZZO.SPD` type 5) by sound number. A
  microphone report replaces a waiting queue; its clips start, every 50 ms, when the channel
  is idle; while it is queued or playing every other request is ignored (Rizzo still moves
  his mouth). Clip lengths come from the DWD data, so the timing is the same without a sound
  device or with Sound Off (then nothing plays and nothing is logged in `voice_log`).
- **Options › Rizzo Off** sends `SetRizzo`; the item has no check mark (observed,
  `long-runs.md` §8).

Reference comparison: still to do. On 2026-11-30 gamescope could not start on this machine
(`vkCreateDevice` fails on the NVIDIA device for every Vulkan program, `vulkaninfo`
included; llvmpipe lacks the DRM extension gamescope needs), so no `ref-driver` burst of a
peek or an appearance was taken. What the port was checked against instead: the spec's
sizes, frame counts, rates and transparent backgrounds over the player's files, the spec's
positions, the peek cycle timings of `long-runs.md` §6 (the sim's peeks 6.1 s apart, six per
try, *k* 3, 4, 5, 5), and headless frames of a RIZME appearance (entry, Rizzo composed over
the park view with his background transparent).

Shared files touched (small, flagged with "3G"): `park.rs` (the field, the press, key and
tick hooks), `park/menu.rs` (Rizzo Off; `act` takes `&mut self` to hand the microphone's
events over; Kudzu's sound now from `MicKudzu`), `park/draw.rs` (one draw call),
`park/rizzo_stall.rs` (new), `sound.rs` (`VoiceClip`, `play_voice`, `stop_voice`,
`voice_ms`, `voice_log`), `lib.rs` (`pub mod rizzo`).

## Testing

- Unit tests: R3's rectangles at 640 × 480 and their scaling to a larger view (`layout`), menu
  label hit areas, name typing rules, difficulty rectangles, tooltip placement and dismissal,
  tool and category click rules, cursor numbers, drag repeat, compass zones, sectors (around
  both boundary slopes), steps, limits and timing, card paging and memory, card frames and
  captions, date and money formatting, season icons, the map window's geometry, its diamond,
  the origin formula against the ideal inverse and a round trip, cheat words, the mail flag,
  the PDA frame and tabs, message boxes, the menu bar, the climate gauges' rows against
  the original's, label alignment (R12's insets), the date and money boxes, `config.ini`
  round-trips and `--scaling integer|fit` CLI parsing.
- `tests/settings_ui.rs` (needs the player's files, skipped otherwise): headless `egui::Context`
  rendering of `settings_ui::draw` (0 shapes when closed, tessellated geometry when open, Escape
  dismissal), `Shell::flush_platform` and `Shell::overlay` forwarding scaling mode, fullscreen
  and D6 resize requests to `park-platform`, and input isolation while Settings is open.
- `tests/flow.rs` (needs the player's files, skipped otherwise): a headless run from the logo
  through the menus into the park view checking screens, sounds and commands; a key during
  the logo skipping the intro; category tools, the strip, paging, card selection, planting by
  dragging (one `Place` per tile) and the bulldozer (one `Bulldoze` per move); a held compass,
  the eye, the map window moving the view and closing with `SetLayers`, WARBUCKS, and Park >
  Exit in the first week; the map rectangle at the bottom scroll limit, past the image and
  under the layer buttons; frames stopping while the window is inactive and behind a message
  box (no catch-up); the music only in the park view, restarted by Park > Open and stopped by
  Park > New.
- `park-game --script FILE --out DIR [--trace] [--trace-every MS]` runs a script headless and
  writes the `shot` frames (format in `headless.rs`). Trace lines (a `trace [LABEL]` script
  line, or one every MS of shell time) print the shell time, the screen, and with a park
  open the date with its step and week, the money, the vegetation and cold level, then the
  sim events (with their shell times) and the sounds started since the previous line, so a
  comparison with the original needn't read glyphs from frames:

  ```
  95.025s park  Sep '00 s35 w3  $9,900  Winter cold 0  events: 94.800s DateChanged(Calendar { step: 35 }); 94.800s VegetationChanged(Winter)
  ```

  Headless runs keep every sim event with its shell time (`Options::log_events`,
  `Common::event_log`). `--trace` prints the final screen and the whole sound log at the
  end.

## Comparison with the original

### Method

1. One input script drives both games. `park-game --script tour.txt --out ours/` runs it
   headless (seed 1); a throwaway shell loop sends the same lines to `ref-driver` (`click`,
   `move`, `type`, `sleep`, `shot --cursor`) and saves the reference's screens. The verbs are
   `ref-driver`'s, so a script reads the same on both sides. Scripts and screenshots stay in
   the worktree's `target/scratch/`, never in the repository.
2. `cargo run -p park-game --example shot_diff -- ours.png ref.png out.png [x y w h]` counts
   differing pixels (whole frame or a rectangle), gives their bounding box, and writes
   ours | reference | differences in red for inspection.
3. Where a difference shows, crops are compared pixel by pixel: bounding boxes of one palette
   colour (text in 151, 110, black), and character maps of a region by colour. That is how the
   tooltip, gauge, menu and card numbers above were measured.

Known sources of difference that aren't the shell's: the reference renders Arial through
Wine's font engine, so glyphs differ by a pixel here and there (sizes and positions agree);
both games generate their maps from different random sequences; the reference's clock runs
on wall time while the headless run is exact, so dates drift apart in long sessions.

### Results (session 2026-11-30, reference install `~/simpark-reference-2c`)

| Screen | Pixels differing | Verdict |
|---|---|---|
| Logo (sprite 1) | 0 | identical |
| Title / timing | – | the reference reaches the main menu ≤ 2.5 s after its window; the title now stays 200 ms |
| Main menu, hover colours | 1.0 % | text only: same positions (±1 px), the reference's bold glyphs ~10 % heavier |
| Name and difficulty | 2.4 % | text only (titles in bold 24 differ by a few pixels in width); name field exact; tooltip placement exact |
| Park location (4 regions) | 1.0 % | gauges now match to the pixel (fills, tubes, values); the rest is title and region-name glyphs |
| Park map choice | 7.7 % | the maps differ (different random sequences); title, "New map" (after top-aligning it), back arrow and target agree |
| Park view, columns, compass, panel | 0.25 % | identical except the date and money glyphs (see below) |
| Category tooltip, card strip, page 2, selected card outline, card tooltip | 0.3–2.2 % | identical layout; page 2 of Trees orders four cards differently (a `park-sim` matter, below) |
| Park map window, layer off, tooltip | 10 % | the maps differ; panel, frame, buttons, button states and the tooltip agree; the view rectangle is 27 rows in the reference, 27–28 in ours |
| After closing the map | 0.25 % | the left column shows the layer change (R3's suspected quirk doesn't happen); no strip; arrow cursor |
| PDA welcome | 1.3 % | frame, page and text in place; text glyphs only (every PDA page since: [`pda.md`](pda.md)) |
| Eye | 0.25 % | sprite 9 (closed eye) shows while the panels are hidden: answers R3's open question |
| Menu bar, Park menu | 0.9 % / 2.4 % | layout and colours close; Wine's menu font is smaller than ours |
| Exit question | – | "Do you want to save your game before leaving SimPark?" with Yes/No/Cancel, as R3 says; the port's box is centred, Windows' sits top-left |

Observations that settle or contradict a spec or the screen tour:
- **Tooltips appear at once** (captured 150 ms after hovering), as R3 says; O1's "after about
  1 s" doesn't hold. Font and edge margin differ from R3 (see Tooltips).
- **No edge scrolling**: two seconds with the pointer on x = 639 moved nothing, as R2 says; O1
  reported scrolling there.
- **Compass timing**: holding "down" 500 ms moved the view 5 steps, holding "up" 300 ms 2
  steps. R12 explains both: the first step waits for the next frame (0–125 ms), so a hold of
  *T* ms gives about 1 + ⌊(*T* − δ) / 125⌋ steps.
- **Compass speed** (settled by 2H): later runs read the origin from the park map's
  rectangle and found **8 steps per second**, not the specs' 10: 1000 ms held gave 8 steps
  (three times), 2000 ms 16 and 500 ms 4 (O2, `verify-wave1.md` R2 item 4; O3a,
  `m4-comparison.md` difference C). That is one step per 125 ms frame, so the port steps
  every 125 ms (`compass::STEP_MS`), still with the first step on the press: 4 steps in
  500 ms and 8 in 1000 ms fit that exactly (`park-rendering.md` Q (k), `interface.md`
  question 15).
- **Date and money**: the reference draws them heavier and about 1 px taller than Arial
  semibold 12, and their right edges don't line up the same way for different strings ("May
  '00" ends on x 98, "Jul '01" on 101, both amounts on 100). R12 explains it: the boxes are
  (39, 10)–(105, 25) and (39, 25)–(105, 41), each line right-aligned with its **advance**
  ending at x 103 and centred vertically; where the ink ends depends on the last glyph's
  side bearing. Since 2I the port uses those boxes (`status::boxes`); before, the text ended
  at x 105 and sat a pixel off vertically.

## Requests and adapters

- **`park-platform`**: none left — custom cursors (`Context::set_cursor`), `CloseRequested` veto
  (`Config::exit_on_close = false`), and window minimize (`Context::minimize`) landed in 4B and
  are wired into `Shell` in 4D.
- **`park-sim`**: none left from wave 2 or wave 4: `Sim::open_any` (`.PRK` + `.spk`) is wired.
- **`park-render`**: none; `draw`, `draw_outline`, `pick` and `overview` are used as is.
- Local adapters left in the shell: `reactions::mail_count` went with 3S; the card adapter
  written before 2A merged is gone. The PDA's few remaining helpers are in
  [`pda.md`](pda.md), Sim API.

## Open questions

- Fonts: the bundled Liberation Sans is the closest free match to Arial, but its bold is lighter
  than what the reference shows for weights 600 and 900. A heavier face (or synthetic
  emboldening) could be tried if it matters.

## Questions for research

Answered by R12 (`interface.md` questions 20–27; struck through) and still open:

1. ~~Tooltip font~~: Arial 12 regular (font B corrected).
2. ~~Tooltip edge margin~~: a box reaching the edge ends one pixel before it.
3. ~~Card tooltips~~: below; only the Identa-Species answer buttons put it above.
4. ~~Park Map and Computer buttons~~: they drop the active tool.
5. ~~Compass first step~~: on the first frame after the press. Changed in 2I.
6. ~~Date and money~~: boxes (39, 10)–(105, 25) and (39, 25)–(105, 41), right-aligned with a
   2 px inset, centred vertically, Arial semibold 12. Changed in 2I.
7. ~~"New map"~~: top- and right-aligned; every other launch label is centred vertically
   except "Choose a Park Map" (top).
8. Climate gauges: the layout above is measured; is it all hard-coded (positions, 66 px for
   60 in/yr, 2 °F per pixel, row 253 = 0 °F)?
9. ~~Name field sounds~~: every character plays 20072 first; ÿ also deletes. Added in 2I.
10. ~~Ambient calls~~: a run-time flag, "sound 21000 + type exists", drawn over all loaded
    types, as built.
11. ~~Music~~: park view only, restarted by Open; no winter track; fire adds loop 2005.
    Changed in 2I.
12. ~~Trees card order~~: a sort that stops one short (`objects.md` Sort quirk). Fixed in
    `park-sim` by 2I.

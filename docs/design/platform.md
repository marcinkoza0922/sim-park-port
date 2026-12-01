# Platform layer

`crates/park-platform` puts the game on screen and gets input to it. `crates/park-viewer` is
its first user: an asset browser for the player's archives. Roadmap decisions D3 (winit +
wgpu, one 8-bit framebuffer, palette in a shader) and D6 (larger park view) apply.

## Requirements

- The game draws into an **8-bit indexed framebuffer**, 640 × 480 by default, with a
  256-colour palette that may change **every frame** (colour cycling, fades, seasons).
- The framebuffer size can change at run time (D6: menus at 640 × 480, a larger park view
  when the window allows).
- Presentation scales either by **integers only** (`ScalingMode::Integer`, default, square
  pixels) or **aspect-preserving nearest-neighbour fit** (`ScalingMode::Fit`, filling width or
  height on non-integer displays such as 1366 × 768 laptops or portrait phones), centred with a
  border; mouse and touch positions come back in **framebuffer pixels**.
- Keyboard input arrives as abstract key events, not as winit types.
- The game ticks at a fixed logical rate independent of the display's refresh.
- **Headless**: render the same pipeline offscreen into a PNG, for agents and tests on
  machines without a display, and still produce an image where there's no GPU at all.
- Portable: Linux, Windows, macOS (Apple Silicon) and Android eventually. Nothing assumes a
  desktop: no fixed install directory, keyboard or persistent window surface.
- The game never touches winit or wgpu.

## The game-facing API

```text
trait Game {
    fn update(&mut self, ctx: &mut Context);                 // one logical tick
    fn event(&mut self, event: &Event, ctx: &mut Context);   // input and lifecycle
    fn draw(&mut self, fb: &mut Framebuffer, palette: &mut Palette);
    #[cfg(feature = "egui")]
    fn overlay(&mut self, ui: &egui::Context, ctx: &mut Context); // optional native-DPI UI
}
park_platform::run(config, game)                             // windowed
park_platform::run_android(app, config, game)                // Android (target_os = "android")
park_platform::headless::capture(&mut game, &config, ticks, &screenshot)
```

- `Config`: title, initial framebuffer size, initial window scale, `scaling` (`ScalingMode`,
  default `Integer`), resizable, fullscreen, `exit_on_close` (default `true`; set `false` to
  let the game veto close requests), pacing, catch-up bound, vsync, border colour.
- `Context`: `from_config(&Config)`, `quit()`, `minimize()` (`minimize_requested()` /
  `take_minimize()`), `set_cursor(Cursor)` / `cursor()` (`Cursor::Default` or
  `Cursor::Custom { id, image }` with RGBA8 `CursorImage` and hotspot, cached by `id` in the
  window runner), `scaling_mode()` / `set_scaling_mode(ScalingMode)`, `fullscreen()` /
  `set_fullscreen(bool)`, `set_pacing()` (game speed), `window_size()` (to choose a framebuffer
  size for D6), `scale_factor()`, `safe_insets()` (`Insets` from `AndroidApp::content_rect()` on
  Android, zero on desktop), and `set_soft_keyboard(bool)` (driving `show_soft_input` /
  `hide_soft_input` on Android).
- `Event`: pointer moved (with an `inside` flag for the border), pointer left, buttons,
  wheel (in lines), touch (id, phase, position), keys, `ImeCommit(String)`, focus, resized,
  suspended, resumed, close requested.
- `Key` is the key's meaning under the current layout (`Character('a')`, `Enter`,
  `Function(1)`, `Back`, …), with modifiers and the produced text alongside.
- `Framebuffer` (indices, clipped `set`/`fill_rect`, `resize`) and `Palette`
  (`[[u8; 3]; 256]`, `nearest`) are plain data; the platform owns them and keeps their
  contents between frames.

Per displayed frame the platform delivers pending events, runs `update` as many times as the
pacer says, calls `draw` once, then uploads and presents.

## Decisions

### Texture formats and the shader

- **Indices**: one `R8Uint` texture the size of the framebuffer, written with
  `Queue::write_texture` every frame (300 KB at 640 × 480). Integer format plus
  `textureLoad`: no sampler, no filtering, no float rounding of indices.
- **Palette**: a 256 × 1 `Rgba8Unorm` texture, rewritten every frame (1 KB), read with
  `textureLoad`. Separate from the indices so a palette change costs nothing else.
- **Scaling** happens in the fragment shader of one full-screen triangle: inside the drawn
  destination rectangle (`dest_size`), `(target - offset) * fb_size / dest_size` in exact
  unsigned integer arithmetic (`u32`) picks the framebuffer pixel; outside the rectangle the
  shader returns the border colour. A uniform holds offset, framebuffer size, destination size
  and border colour (48 bytes, little-endian as WGSL requires). For `ScalingMode::Integer`,
  `dest_size = fb_size * scale`, so the same branchless formula reduces to `(target - offset) / scale`.
- **No sRGB conversion**: palette values must reach the screen unchanged. The surface uses
  `Bgra8Unorm`/`Rgba8Unorm` when offered, otherwise its first format through a non-sRGB view
  format. Offscreen targets are `Rgba8Unorm`.
- Device limits: WebGL 2 class downlevel defaults raised to the adapter's texture size
  (`Limits::using_resolution`), so the same build runs on GLES-class Android GPUs and on
  large desktop windows.

### Scaling and letterboxing

`Viewport::fit_with(framebuffer, target, mode)` computes the centred destination rectangle
(`dest_size`, `(x, y)`):

- `ScalingMode::Integer` (also `Viewport::fit(framebuffer, target)`): picks the largest integer
  scale that fits (at least 1) and sets `dest_size = framebuffer * scale`; spare space is split
  evenly, rounding the left/top border down. A target smaller than the framebuffer shows it at
  scale 1, cropped evenly (negative offset).
- `ScalingMode::Fit`: preserves the framebuffer's aspect ratio (width-bound or height-bound,
  rounded to nearest pixel and clamped to `1..=target`), filling as much of `target` as
  possible with nearest-neighbour scaling and centred letterboxing (downscaling cleanly when
  `target < framebuffer`).

One exact integer rule, `Viewport::source_pixel` — `(px - offset) * fb_size / dest_size` —
defines which framebuffer pixel covers each target pixel; the WGSL shader, the CPU reference
(`convert::render`) and `Viewport::to_logical` (cursor mapping) all follow it, and the tests
check they agree pixel for pixel in both modes. All of this is in physical pixels, so HiDPI
displays simply get a larger destination rectangle.

### Frame pacing

`Pacing::Fixed { ticks_per_second }` accumulates real time and runs whole ticks, carrying the
remainder; `Pacing::PerFrame` runs exactly one tick per displayed frame. After a stall the
pacer runs at most `max_ticks_per_frame` ticks and drops the backlog (keeping the phase), so
the game slows down instead of spiralling. The game changes the rate through `Context`
(game speed, pause by `fixed(0.0)`).

Displayed frames are paced by presentation when `vsync` is `true` (`AutoVsync`, continuous
redraw). When `vsync` is `false` (`AutoNoVsync`):

- Under `Pacing::Fixed` with a positive rate, `FramePacer::next_tick_in()` gives the time until
  the next logical tick and the event loop uses `ControlFlow::WaitUntil(deadline)` instead of
  spinning at 100% CPU, waking early on window/input events and redrawing immediately on
  resizes or scaling changes.
- Under `Pacing::Fixed` with a non-positive rate (paused), the loop sleeps with
  `ControlFlow::Wait` and wakes on input/resize events.
- Under `Pacing::PerFrame`, the loop redraws continuously.

### Lifecycle

winit 0.30's `ApplicationHandler`, following the Android model, which desktops are a
simple case of:

- The **instance** is created before the event loop runs, with winit's owned display handle
  (GLES on Wayland needs it).
- `resumed`: create the window the first time; create a **surface** every time; the first
  time also pick the adapter (compatible with that surface), open the device and build the
  pipeline. The pacer is reset, so the game doesn't race to catch up after a pause.
- `suspended`: drop the surface (Android destroys the native window), tell the game
  (`Event::Suspended`, e.g. to pause audio). The window, device, framebuffer and game state
  survive.
- Surface errors: `Outdated` and `Suboptimal` reconfigure, `Lost` recreates the surface from
  the window, `Timeout`/`Occluded` skip the frame, a zero-sized window (minimised) skips
  frames until resized.
- Closing the window delivers `Event::CloseRequested`, then exits immediately when
  `Config::exit_on_close` is `true` (default). When `false`, the window stays open unless the
  game calls `ctx.quit()` (letting `park-game` ask about saving before exiting).
- Custom cursors (`Context::set_cursor`) are built once per `id` via winit's
  `CustomCursor::from_rgba` + `ActiveEventLoop::create_custom_cursor` and cached for the
  lifetime of the runner; invalid images fall back to the default arrow with a warning.
- `Context::minimize()` forwards to `Window::set_minimized(true)`.
- `Context::set_fullscreen(bool)` toggles borderless fullscreen live via
  `Window::set_fullscreen(Some(Fullscreen::Borderless(None)) | None)` whenever the requested
  state changes.
- `Context::set_scaling_mode(ScalingMode)` updates the active `Viewport` (rendering and pointer
  mapping) live and triggers a redraw.

### Native-DPI `egui` overlay (`feature = "egui"`)

An optional Cargo feature (off by default so `park-viewer` stays lightweight; enabled by
`park-game`) re-exports `park_platform::egui` and draws a native-DPI `egui` UI above the 8-bit
framebuffer without exposing `winit` or `wgpu` to the game:

- `src/overlay.rs` wraps `egui::Context`, `egui_winit::State`, and `egui_wgpu::Renderer`. It
  initialises once the window, device, and surface view format exist, recreates its
  `egui_wgpu::Renderer` (re-emitting font/image textures) if the surface format ever changes,
  and preserves `egui::Context` state across `suspended`/`resumed`.
- The `egui` pipeline renders into the same non-sRGB `view_format` as the 8-bit framebuffer
  pass (`Bgra8Unorm` / `Rgba8Unorm`), matching `egui-wgpu`'s preferred gamma-space target.
- **Event routing**: `egui_winit::State::on_window_event` runs before the game sees events.
  Lifecycle events (`CloseRequested`, `Resized`, `Focused`, `ModifiersChanged`, `CursorLeft`)
  always reach the platform and game; pointer/touch/wheel events are withheld from the game
  when `response.consumed || egui_wants_pointer_input()`; keyboard/IME events are withheld when
  `response.consumed || egui_wants_keyboard_input()`. Any `response.repaint` sets
  `redraw_pending` so no-vsync `WaitUntil` mode stays responsive.
- **Zero-overhead fast path**: each frame runs `egui_ctx.run_pass` (calling `Game::overlay`),
  immediately flushes `Context` actions (`scaling_mode`, `fullscreen`, `minimize`, `quit`) so
  display changes take effect on the same frame, renders the 8-bit framebuffer pass
  (`LoadOp::Clear`), and only records a second `LoadOp::Load` pass when shapes were emitted.
  When 0 shapes are emitted (normal play), `handle_platform_output` is skipped so `egui` never
  interferes with the game's custom tool cursor; when the overlay closes, the game's cursor is
  re-applied immediately.

### Headless path

`headless::Headless` opens a device without a surface, renders through the same `Renderer`
into an `Rgba8Unorm` texture, copies it to a buffer (rows padded to 256 bytes) and returns
tightly packed RGBA. `headless::render` picks the backend: `Gpu`, `Cpu` (the reference in
`convert`), or `Auto`, which falls back to the CPU when no adapter exists or the device won't
open. `headless::capture` runs a `Game` for N ticks, draws once and writes a PNG, either at
an integer scale (no border) or as a simulated window of a given size (letterboxed).

Adapter choice honours `WGPU_BACKEND` (e.g. `vulkan`, `gl`), `WGPU_POWER_PREF` and
`WGPU_ADAPTER_NAME` (substring, e.g. `llvmpipe` for Mesa's software rasteriser). Unlike
wgpu's own helper, a name that matches nothing falls back to the default instead of
panicking.

### Dependencies

- `wgpu` 30 (default features: Vulkan, Metal, DX12, GLES, WGSL), `winit` 0.30 (latest
  stable; 0.31 is in beta) with X11 and Wayland, Wayland client-side decorations without the
  title font, and `android-native-activity` on Android only (a target-specific dependency in
  `park-platform`). `pollster` blocks on wgpu's futures, `log` carries wgpu's diagnostics,
  `png` writes screenshots. Optional `egui` feature: `egui` 0.37 (`default_fonts` only),
  `egui-wgpu` 0.37 (`default-features = false`), and `egui-winit` 0.37
  (`default-features = false`, omitting desktop clipboard/webbrowser/winit-default features for
  clean cross-compilation including Android).
- `cargo check` passes across all 12 portable port crates (`park-formats`, `park-assets`,
  `park-sim`, `park-render`, `park-smacker`, `park-audio`, `park-platform`, `park-game`,
  `park-tool`, `park-viewer`, `sim-harness`, `sim-park-port`) for `x86_64-unknown-linux-gnu`,
  `aarch64-unknown-linux-gnu` (`--no-default-features` when cross-checking without arm64 ALSA
  headers), `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, `aarch64-apple-darwin` and
  `aarch64-linux-android` (checked in `.github/workflows/ci.yml`).
- The viewer adds `font8x8` (the public-domain IBM PC BIOS glyphs, MIT-licensed crate) for
  its text.

### OS-specific code

Only one small module: `src/window/android.rs`, which exposes `run_android(app: AndroidApp,
config: Config, game: G)` on `#[cfg(target_os = "android")]` plus `PlatformBridge` (querying
`AndroidApp::content_rect()` for safe-area `Insets` and syncing `show_soft_input` /
`hide_soft_input` for both game requests and `egui` IME focus; a zero-sized no-op on other
targets). Everything else is shared across targets through winit and wgpu.

## Android notes

- Surfaces come and go with `resumed`/`suspended`; that path exists and is the normal
  startup path on desktop too, so it gets exercised everywhere.
- The window size is the screen's; `Config::window_scale` is ignored there. Integer scaling
  of 640 × 480 on phone screens leaves wide borders; D6's larger park view addresses the park,
  and `ScalingMode::Fit` fills the screen cleanly for fixed 640 × 480 menus and start-up
  screens.
- Touch arrives as `Event::Touch` in framebuffer pixels; the game decides what a tap or drag
  means. The back button arrives as `Key::Back` and is classified as a lifecycle event in
  `overlay.rs` so it always reaches `Game::event` even when an `egui` text field has focus.
- Soft keyboard commits arrive as `Event::ImeCommit(String)` when the `egui` overlay does not
  own keyboard input, and `egui` text fields automatically trigger `show_soft_input` /
  `hide_soft_input` through `OverlayFinish::wants_ime`.
- GLES-class GPUs: the device asks only for downlevel limits, and `R8Uint` plus
  `textureLoad` are within WebGL 2/GLES 3.0.
- The APK entry point lives in `crates/park-android` (`libpark_android.so`) and the Gradle
  packaging project in `android/` (`MainActivity.java` sets landscape orientation, immersive
  sticky fullscreen, display cutout `shortEdges`, and `FLAG_KEEP_SCREEN_ON`).

## park-viewer

```sh
cargo run -p park-viewer --release -- [--game-dir DIR] [options]
```

Shows one archive at a time: the group list on the left, the selected sprite frame (or, for
other groups, a summary with the entry as text or a hex dump) in the middle, frame details
and the palette in the footer. Palettes: the screen palette (the default: the master
palette with the system colours, from `park-assets`), the master palette as stored, any other
type-4 entry, and a grey ramp. UI colours are the nearest entries of the palette shown.

| Keys | Action |
|---|---|
| Up / Down, PgUp / PgDn, Home / End | select group |
| Left / Right | previous / next frame (or entry) |
| Space | play / pause the animation |
| + / - | animation speed (frames per second) |
| Tab / Shift+Tab | next / previous archive |
| C / Shift+C | next / previous palette |
| P | palette view (16 × 16 grid; hover shows index and RGB) |
| Z / X | zoom in / out |
| O | hotspot and bounds |
| B | background: dark, light, checker |
| L | show / hide the group list |
| H, F1, ? | help overlay |
| Esc, Q | quit (Esc closes the help first) |

Mouse: click a group to select it, click the image to play/pause, the wheel scrolls the list
(over it) or steps frames, right click cycles palettes. Hovering shows the pixel's index and
colour. Touch: a tap is a click.

Start-up options select what to show: `--archive main|sounds|pda|rizzo`, `--group ID`
(`--kind N` where an ID exists for several types), `--frame N`, `--palette NAME|N`,
`--view sprite|palette`, `--help-overlay`, `--play`, `--fps N`, `--zoom N`, `--hotspot`,
`--background dark|light|checker`, `--no-list`, `--size WxH` (framebuffer).

**Headless:** `--screenshot out.png` draws one frame with the same code and writes it, then
exits. `--scale N` (integer scale) or `--window WxH` (simulated window, letterboxed),
`--ticks N` (ticks to run first, for animation with `--play`), `--cpu` or `--gpu` to force a
backend. It prints the size and which backend rendered. Logging: `PARK_LOG=info` (default
shows warnings, and only errors from wgpu).

## Testing

- Pure logic, unit-tested: viewport fit (`Integer` and `Fit`, including 1366 × 768, 1920 × 1080,
  1080 × 2400, 800 × 600, downscaling, odd/empty sizes), letterboxing and cropping, the
  target-to-source pixel rule, cursor mapping (including outside the image and NaN input) and
  its exact agreement with the pixel rule in both modes; the CPU palette conversion and scaled
  render; frame pacing (matching, slower and faster tick rates, stalls, rate changes,
  `next_tick_in`) and no-vsync `WaitUntil` scheduling (`next_wait_action`); `Context` cursor,
  minimize, scaling mode and fullscreen state/change tracking; `overlay` lifecycle vs.
  pointer/keyboard event blocking (`feature = "egui"`); framebuffer clipping; surface format
  choice; key translation.
- `crates/park-platform/tests/headless.rs`: the GPU against the CPU reference **pixel for
  pixel** for several framebuffer and target sizes in both `ScalingMode::Integer` (1:1,
  letterboxed, odd border, cropped, odd width) and `ScalingMode::Fit` (1366 × 768, 1920 × 1080,
  1080 × 2400, 800 × 600, downscaled, small/odd sizes), and across frames with palette and size
  changes; `capture` writes identical PNGs on the CPU and auto backends in both modes. Without
  an adapter the GPU checks are skipped with a note; `PARK_REQUIRE_GPU=1` makes that a failure.
- Verified on this machine (Linux, 2026-11-29): NVIDIA RTX 3060 Ti (Vulkan), Intel UHD 770
  (Vulkan) and llvmpipe (Vulkan, software) all match the CPU reference exactly. GL via EGL
  without a display fails to open a device here ("device lost"); `Auto` then falls back to
  the CPU.
- park-viewer: state and input on a synthetic archive (navigation, wrapping, palette
  cycling, animation timing, list clicks, wheel), drawing at sizes from 1 × 1 to
  1024 × 700 in every view, a CPU screenshot, and a pass drawing every group of the player's
  archives (skipped without game data).
- Not automated: the windowed path. It has no display to run on in CI or agent sessions; it
  is tried by hand.

## Open questions

- **D6 policy** (implemented in `park-game`, 4C): `Shell::park_view_size` picks an integer scale
  from `window_size()` and clamps the logical park framebuffer to `640..=1920` × `480..=1200`,
  while launch/start-up screens stay at 640 × 480.
- **GL backend headless** fails to open a device on this machine (NVIDIA EGL, no display);
  untested elsewhere.
- **Android lifecycle on real hardware**: `run_android` compiles cleanly for
  `aarch64-linux-android`, but on-device testing awaits an APK build.
- Exclusive fullscreen and display-mode changes: not offered; borderless only.
- The viewer's text view shows the raw text; structured views (animation definitions,
  encyclopedia pages) can follow once 1A's parsers land.

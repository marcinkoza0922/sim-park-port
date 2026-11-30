# Roadmap

What needs to be built, in what order, and how we'll know each piece works. Goals and
constraints, including the clean-room policy, are in
[`goals-and-constraints.md`](goals-and-constraints.md).

Sizes are relative effort: **S** about a day or two, **M** about a week, **L** several weeks,
**XL** months. They will be wrong; they're for ordering, not promises.

## Principles

1. **Tools before engine.** Every format gets a dumper or viewer before the game uses it. A
   format isn't done until a tool can show it and a test over the player's data opens every
   instance.
2. **Vertical slices.** Each milestone ends with something runnable on real data.
3. **The original is the oracle.** Behaviour questions are settled by observing the original
   game (patched for true colour, under Wine, windowed via `[Options] RunInWindow=1`), not by
   guessing.
4. **Headless, deterministic simulation.** The sim runs without a window, on a fixed tick with
   a seeded RNG and ordered collections, so it can be tested, replayed and diffed.
5. **Portable by default.** Platform code stays behind small `#[cfg]` modules (see `AGENTS.md`).

## Decisions needed

| # | Decision | Options | Recommendation |
|---|---|---|---|
| D1 | **Project licence** | — | ✅ **Decided: GPL-3.0-or-later** (2026-11-29). Allows porting LGPL references (D2). |
| D2 | **Smacker video** | — | ✅ **Decided: port FFmpeg's LGPL-2.1+ Smacker decoder to Rust** (2026-11-29), in its own crate licensed LGPL-2.1-or-later. The local `ffmpeg` is the bit-exact oracle. |
| D3 | **Window and presentation** | — | ✅ **Decided: winit + wgpu** (2026-11-29): one 8-bit framebuffer uploaded as a texture, palette applied in a shader. |
| D4 | **Audio output** | — | ✅ **Decided: cpal** (2026-11-29), with our own mixer (8-bit 22 kHz mono sources). |
| D5 | **Saved parks (`.PRK`)** | compatible with the original · own format | Own format first; `.PRK` import later (M8), once the format is documented from observed saves. |
| D6 | **Window size** | 640×480 only · resizable park view like the original's `RunInWindow` mode | Match the original: 640×480 menus, larger park view when the window allows it. |
| D7 | **Default branch** | — | ✅ **Decided: `main`** (2026-11-29). |
| D8 | **Toolchain** | — | ✅ **Decided: pinned 1.100.1** in `rust-toolchain.toml`; bump deliberately. |

## Milestones

### M0 — Foundation ✅
Workspace, lint policy, `AGENTS.md`, clean-room policy and research log. Research task R0: a
true-colour patch for the original (kept outside the repo) so it can be observed under Wine.

### M1 — Asset access (S–M)
- `park-formats` crate, written from the data files alone:
  - `.SPD` archive reader: typed resource groups and entries (sprites, text, the object table,
    palette, sounds, lip-sync scripts).
  - Sprite decoder (per-row RLE with key-colour transparency) and palette loading.
  - `.DWD` sound reader (DiamondWare header, 8-bit PCM).
  - Text resources: animation definitions, encyclopedia, email, bird calls, lip-sync scripts.
  - `SIMPARK.INI` reader.
- Byte-level specs in `docs/formats/` (`spd.md`, `sprite.md`, `dwd.md`, `text-resources.md`),
  in the same change as each parser.
- Game-data discovery: CLI flag, `SIMPARK_DIR`, then `./SIMPARK`. Data location must stay
  configurable (Android).
- `park-tool`: `spd ls`, `spd extract`, `sprite png` (single sprites and contact sheets),
  `sound wav`.
- Tests over the player's data (skipped when absent): every entry of all four archives parses
  and decodes. Committed fixtures are synthetic.
- Fuzz target for the `.SPD` and sprite parsers.
- Open question: palette selection. Sprites rendered with the master palette come out
  blue-tinted, so some resources use other palettes or cycled ranges (seasons, water). Settle
  it by observing the original and from the data; record it in `sprite.md`.
- Exit: `park-tool` writes all 2,319 sprites as PNG with correct colours and every sound as
  WAV.

### M2 — Video, window, audio (M)
- `park-smacker` crate (LGPL-2.1-or-later, with `PROVENANCE.md`): Smacker decoder ported
  from FFmpeg, checked frame-by-frame against `ffmpeg`.
- Platform layer on winit + wgpu and cpal: window, 8-bit framebuffer to screen with integer
  scaling, palette changes, mouse input, audio device and mixer.
- Exit: the logo sequence plays with sound, then the main-menu background is shown.

### M3 — Research wave 1 (runs in parallel with M1–M2)
Research-role subagents, one subsystem each, producing reviewed behaviour specs in
`docs/research/behaviour/`. Suggested order:
1. Simulation clock: tick rate, calendar, seasons, money and budget flow.
2. Plants: growth stages, aging, death, seasonal looks, what makes them thrive.
3. Animals: arrival, attraction to plants and habitats, movement, leaving, populations.
4. Visitors, buildings and income: fees, rides, concessions, happiness, rentals.
5. Email and events: what triggers each message, the choices, and their consequences.
6. Hazards and special events: fire, litter, aliens and the rest.
7. User interface: screen flow (main menu, new-park setup), tool bar, cards, map, PDA screens
   (species identifier, checklist, encyclopedia, email, money), ranger promotions.
8. Rizzo: when he appears, how lip-sync scripts drive the head and body animation, voice lines.

Meanwhile, anyone can record observations of the running original in
`docs/research/observations/`.

### M4 — Park view slice (L)
Terrain and climate selection, isometric park renderer and map view, placing objects with
costs, a headless sim skeleton (fixed tick, seeded RNG) with the clock from spec 1.
Exit: start a new park, plant trees, watch the months pass.

### M5 — Simulation (XL)
Plants, animals, visitors, money, email and events, from specs 2–6. A headless harness runs a
scripted park for N years and dumps the state for diffing against observations.

### M6 — Interface and PDA (L)
All screens and controls from spec 7, including the encyclopedia and email from the text
resources.

### M7 — Rizzo, sound and polish (M)
Rizzo's animation and voice (spec 8), sound effects, music, ranger certificate (exported as an
image in place of printing).

### M8 — Saved parks (M)
Own save format, then optional `.PRK` import, documented in `docs/formats/` from saves made
with the original.

### M9 — Other platforms (M)
Windows, macOS and Android builds, plus CI cross-checks once there's a remote.

## First steps

1. ~~Settle D1–D4.~~ Done 2026-11-29.
2. Turn `members = []` in `Cargo.toml` into `["crates/*"]` and add `park-formats` and
   `park-tool` (M1).
3. Write `docs/formats/spd.md` and `sprite.md` and the matching parsers, with tests over the
   player's data.
4. In parallel, launch research tasks 1 (clock) and 7 (UI flow): M4 needs both.
5. Record a reference play session of the original (screenshots of each screen, a few
   in-game years with notes) in `docs/research/observations/`.

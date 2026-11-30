## Project

A clean-room source port of SimPark (Maxis, 1996) in Rust. The player supplies the original
game files (`SIMPARK/` in the repo root, git-ignored); the port reads all art, sound, video and
text from them.

## Target platforms

- Eventual targets: modern 64-bit machines — Linux (x64 and arm64), Windows (x64 and arm64), macOS (Apple Silicon/arm64 only) and Android (arm64). 32-bit, big-endian and Intel Macs are out of scope.
- Current focus: Linux x64. Build for that first, but don't paint the code into a corner:
  - Keep OS-specific code behind `#[cfg(...)]` in small, dedicated modules with an implementation per target family (unix covers Linux/macOS/Android).
  - Parse binary data with explicit little-endian reads, never by transmuting or casting structs.
  - No architecture-specific intrinsics or inline asm without a portable fallback.
  - The game draws into an 8-bit indexed framebuffer (640×480, palette-based, as the original). Presentation (palette to RGBA, scaling, window) goes through a portable layer (e.g. winit + wgpu), never a platform graphics API directly.
  - Don't assume a desktop: game data location, input and window lifecycle must be configurable, not hardcoded (Android has no install dir, keyboard, or persistent window surface).

## File size

- Keep every `.rs` file at or under 500 lines. Split along clean seams: submodules, one concern per file.
- Exception: a file holding one large function with no clean seam to split on, or a file that is only large constant tables, may stay over the limit.

## Dependencies

- Feel free to vendor any dependency when it has a bug, a limitation or a performance problem, and fix or adjust it locally. No need to ask first.
- Put the copy in `vendor/<crate>/` and wire it in with `[patch.crates-io]` in the workspace `Cargo.toml`, so every crate using it picks up the fix.
- Keep changes small and note at the top of the vendored crate's README (or a `VENDORED.md`) the upstream version and what was changed and why, so it can be upgraded or upstreamed later.

## Tooling

- Feel free, at any time, to build functionality or tooling that helps with testing, debugging and QA (debug overlays, console commands, headless harnesses, sim-state dumps, scripted scenarios, etc.). No need to ask first.
- Custom tooling for the porting process (format probes, dumpers, converters, surveys, harnesses) is written in Rust, in the workspace, reusing the project's crates. The only exception is a throwaway script used once or twice, which can be in any language and stays out of the repo (scratch directory).
- If a tool runs often and is slow, do an optimization pass: profile first, then fix the hot path (e.g. parallelism, avoiding repeated archive opens or full-file reads, streaming instead of buffering).

## Lints

- `cargo qlint` runs clippy on all targets, short message format, warnings as errors. `cargo qtest` runs the tests with cargo-nextest's `agent` profile (`.config/nextest.toml`: prints only failures, no retries, hung tests killed). Both must pass before a task is done. `cargo qcheck` is the quiet `cargo check`.
- Lints are configured in the workspace `Cargo.toml` (`[workspace.lints.rust]`, `[workspace.lints.clippy]`); every crate opts in with `[lints] workspace = true`. `clippy.toml` allows unwrap/expect/dbg/print/indexing/panic in tests.
- Fix lints rather than silence them. When a suppression is truly warranted, use
  `#[expect(clippy::lint_name, reason = "...")]`, not `#[allow]`, so stale suppressions get flagged.

## Documentation

- `docs/architecture/`: how the code is structured (crates, layering, data flow, current state). Update `overview.md` when adding a crate, layer or major module.
- `docs/design/`: why: goals, constraints, and one design doc per subsystem (requirements, decisions, testing, open questions). Write or update one alongside any non-trivial subsystem.
- `docs/formats/`: byte-level specs of original file formats (`.SPD`, sprites, `.DWD`, `.PRK`, …), written from observation of the data files. Update the spec in the same change as the parser.
- `docs/research/`: behaviour specs (research role only) and observations from running the original game. See its README for the log and the spec template.

## Clean room (two-team rule)

Full policy: `docs/design/goals-and-constraints.md#clean-room-policy`. In short:

- Every task touching original game code has a role in its brief: **research** or **implementation**. With no role stated, you are **implementation**.
- **Implementation** (the default, and all code in `src/`, `crates/` and tests): never run Ghidra, REA or any disassembler/decompiler on the shipped executables (`SIMPARK.EXE`, `SMACKW32.DLL`, `DWSW*.DLL`), and never read decompiler output or research scratch. Data files, executable metadata (PE headers, imports, RTTI class names, strings), observation of the running game, and reviewed specs in `docs/research/behaviour/` are fine.
- **Research**: may study the executables, but writes only plain-language behaviour specs (no code or pseudocode, no internal names, no addresses), keeps all scratch under `~/simpark-research/`, and never edits `src/` or `crates/`.
- A session that has seen original code stays research for that subsystem. The coordinating session never does research itself; it delegates it to a research subagent.
- Never commit game data, patched executables, or anything extracted from them.

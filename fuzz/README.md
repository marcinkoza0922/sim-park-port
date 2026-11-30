# Fuzzing

A [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) project for the parsers in
`crates/park-formats`. It sits outside the root workspace (libFuzzer needs nightly), so every
command here uses `+nightly` and either runs from `fuzz/` or passes `--manifest-path`.

| Path | What |
|---|---|
| `fuzz_targets/<target>.rs` | one libFuzzer target per parser, listed as a `[[bin]]` in `Cargo.toml` |
| `src/seeds/<target>.rs` | synthetic seed generator for that target |
| `src/bin/gen_seeds.rs` | writes the seeds to `corpus/<target>/seed-*` |
| `src/bin/fuzz_all.rs` | smoke-runs every target for a time budget |

## Running

```sh
# Everything, 60 s per target (writes seeds first, exits non-zero on any crash):
cargo +nightly run --manifest-path fuzz/Cargo.toml --bin fuzz_all -- --seconds-per-target 60

# Some targets only, with extra libFuzzer flags after `--`:
cargo +nightly run --manifest-path fuzz/Cargo.toml --bin fuzz_all -- --targets spd,dwd -- -jobs=2

# Seeds only, or one target by hand:
cargo +nightly run --manifest-path fuzz/Cargo.toml --bin gen_seeds
cd fuzz && cargo +nightly fuzz run sprite
```

`fuzz_all` takes its target list from `cargo fuzz list` (the `[[bin]]` entries), so new targets
are run without changes to it. Per target it builds, runs libFuzzer with
`-max_total_time=<seconds>`, a 10 s per-input timeout and a 2 GiB RSS limit (`--timeout-secs`,
`--rss-limit-mb`), and kills a run that overshoots its budget by more than three minutes. It
counts a target as failed on a build error, a non-zero exit, or any new file in
`artifacts/<target>/` (crash, leak, timeout, OOM), and prints the panic message, the artifact
and a command to reproduce it. Full libFuzzer logs go to `target/fuzz_all/<target>.log`.

## Seeds

All seeds are **synthetic**: built in `src/seeds/` from the byte-level specs in
`docs/formats/` (using `spd::Builder` for archives). Nothing comes from the player's game files,
and nothing derived from them may be added here.

Each target's seeds cover the valid shapes the spec describes and each rejection the parser
makes:

- **spd**: an empty index, an archive with a group of every resource type (holding valid
  sprites, a palette, DWD sounds and CRLF text, so mutations reach realistic entries), empty
  groups and slots, 300 slots in one group, 200 groups, extreme IDs, data out of index order
  with no padding, shared data, trailing bytes; truncated at each level, missing end marker,
  unknown types, huge counts, non-zero reserved fields, offsets into the index or past the end,
  offset + size overflow, duplicate groups.
- **sprite**: every opcode with count 0 and 255, keyed literals with key 0 / 255 / no key /
  only key, opaque literals of the key colour, every row shape, padding 0–3, 0 × 0, zero width,
  zero height, 1 × 1, hotspot extremes, a 640 × 480 image, a noisy image, the largest accepted
  width, height and square; plus bad size fields, oversize dimensions, missing rows, row lengths
  0 / 1 / past the end, rows past the width, unknown opcodes, cut-short operations, 4 trailing
  bytes.
- **dwd**: the retail layout, a one-second tone, silence, data at the minimum offset (50) and
  later, a gap before the data, trailing bytes, 8/16-bit mono/stereo and 255 channels, sample
  rates 0–65,535, odd versions and fields; plus a wrong signature, truncation, compression,
  bad channel and sample sizes, length/frame mismatches, offsets inside the header or past the
  end.
- **bmp**: 8-bit bitmaps uncompressed (padded and unpadded rows, bottom-up and top-down,
  1 × 1 to the certificate's 476 × 282) and RLE8 (runs, odd and even literals, end of line,
  delta, end of bitmap, clipped runs, no end marker); short palettes, a V5 header, a gap
  before the pixels, trailing bytes; plus bad signature, truncation, OS/2 header, planes and
  bit depths, zero or extreme sizes, too many colours, palette past the end, pixel offset
  inside the palette or past the end, short pixel data, other compressions, top-down RLE8 and
  truncated RLE8 streams (`docs/formats/bmp.md`).
- **smacker**: videos from a small encoder in `src/seeds/smacker.rs` (balanced Huffman trees
  over the values used, single-leaf trees that read no bits, absent trees): every block type,
  run lengths up to the clipped 128-block run, SMK4's three full-block modes, palette chunks
  with new, kept and copied entries, an audio chunk, keyframe bits, a ring frame, odd picture
  sizes and the three frame-rate forms; plus a bad signature, short header, bad frame rate,
  zero and oversize pictures, all trees absent, trees or frames past the end, block data that
  runs out, a palette copy past entry 255 and an oversize audio chunk. Accepted means every
  frame decodes.
- **anim_def**, **call_text**, **email**, **encyclopedia**, **rizzo_script**: hand-written
  synthetic text in each format's shapes (`docs/formats/text-resources.md`: comments, inexact
  and unknown keys, CRLF and LF, markup, `|` breaks, whitespace around tokens) plus each
  rejection. `call_text` and `rizzo_script` try every group or track, so only blank input is
  rejected by the first and either track may accept for the second.
- **object_table**: one record of each shape (tree stages, shrub, water flower, flying bird,
  water form, mammal with an empty name, structures with and without the extra byte) plus the
  rejections (`docs/formats/object-table.md`).
- **ini**: the shipped file's shape, comments, quoting, stray lines, path forms and
  Windows-1252 (`docs/formats/ini.md`); the reader accepts everything.
- **prk**: saved parks from `prk::build::Builder`: empty 128 × 128, 8 × 8 and 1 × 1 maps, a
  small park with every chunk kind (pond with edge masks, path, structure, animals, a dead
  plant, a visitor, species histories, emails, graph slots), each difficulty and some
  climates, negative money; plus bad magic, truncation, bad sizes and fields, and missing,
  swapped, unknown and short chunks (`docs/formats/prk.md`).

Every seed is marked valid or invalid. `gen_seeds` (and the unit tests,
`cargo +nightly test --manifest-path fuzz/Cargo.toml --lib`) fail if a seed no longer parses the
way it says, so the corpus can't silently drift from the parsers.

### Corpus is regenerated, not committed

`corpus/` and `artifacts/` are git-ignored. The seeds are deterministic, take well under a
second to generate, and `fuzz_all` rewrites them before every run, so committing them would only
duplicate `src/seeds/` as ~0.5 MB of binary files. libFuzzer also adds thousands of files to
`corpus/<target>/` while running, which don't belong in history. Seed files are named `seed-*`
and are overwritten in place; libFuzzer's own additions (named by hash) are kept between local
runs. Delete `corpus/<target>/` to start over.

A crash that fuzzing finds is fixed in `park-formats` with a regression unit test built from
the minimised input (rewritten as synthetic bytes in the test), not by committing the artifact.

## Adding a target

1. `fuzz_targets/<name>.rs` and a `[[bin]]` entry in `Cargo.toml` (keep entries in their own
   block, so parallel branches merge cleanly).
2. `src/seeds/<name>.rs` with `seeds()` and `accepts()`, a `pub mod` line in `src/seeds.rs` and
   one line in `TARGETS` there (sorted by name).
3. `cargo +nightly check --manifest-path fuzz/Cargo.toml`, then
   `cargo +nightly run --manifest-path fuzz/Cargo.toml --bin fuzz_all -- --targets <name>`.

A target without a seed generator still runs under `fuzz_all`, from an empty corpus, with a
warning.

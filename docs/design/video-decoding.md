# Video decoding

How the port plays SimPark's Smacker videos (`DATA/*.SMK`): Rizzo's head and body, the
animal and visitor clips, and the intro and boss screens. Format notes: [`../formats/smk.md`](../formats/smk.md).

## Requirements

- Decode every frame of the player's 19 `.SMK` files **identically to the original's output**.
  We can't use the original decoder (`SMACKW32.DLL`) and may not study it (clean-room policy),
  so the reference is FFmpeg's long-established open-source decoder.
- Output what the rest of the game consumes: an 8-bit indexed picture plus a 256-colour
  palette, per frame, at game frame rate (8–14 fps here), on every target platform.
- Untrusted input: the decoder must not panic or allocate without bound on a corrupt file.
- No C dependencies (Android and cross-compilation stay simple).

## Decisions

- **Port FFmpeg's demuxer and decoder to Rust** (roadmap decision D2) rather than bind to
  libavcodec or write a decoder from the public format description alone. Porting gives
  bit-exact behaviour, including FFmpeg's handling of corrupt streams, without a C build. The
  result is the separate crate `park-smacker`, licensed LGPL-2.1-or-later like its source, with
  a `PROVENANCE.md` naming FFmpeg 8.1.3 and every function ported. Nothing else in the
  workspace is a derivative of FFmpeg.
- **Faithful even where FFmpeg is odd**, so the oracle test can be exact:
  - A palette chunk is parsed until 256 entries are accounted for, reading past the chunk's
    declared length if the data says so, then the position jumps to the declared end.
  - On a truncated block stream FFmpeg's code lookup returns an error code that the two-colour
    and full-block paths write into the picture unchecked; the port reproduces those bytes.
  - A frame that fails to decode leaves its partial changes in the persistent picture, and the
    next frame builds on them.
  - Picture columns and rows outside whole 4 × 4 blocks are never written (stay 0).
- **One object, borrowed frames.** `Smacker<D: AsRef<[u8]>>` owns or borrows the file bytes
  (no I/O inside), parses header, frame table and trees up front, and `next_frame()` returns a
  `Frame` borrowing the decoder's picture and palette: no per-frame allocation or copy. The
  caller uploads or copies what it needs.
- **Errors are per frame.** `next_frame()` returns `Err` for an unreadable frame and moves on;
  the caller decides whether to skip it or stop. Only a frame whose data runs past the end of
  the file ends the stream.
- **Looping**: `rewind()` restarts from a blank state; `loop_back()` uses the ring frame when
  there is one (only `JMPINS01.SMK`) to continue at frame 1 without a visible restart.
- **Audio**: none of SimPark's videos has an audio track, so audio chunks are parsed and
  bounds-checked but handed out raw (`Frame::audio`). Porting FFmpeg's Smacker audio decoder
  is straightforward if a future file needs it.
- **Bit-by-bit Huffman decoding**, as FFmpeg does for the 16-bit code trees. The 8-bit trees,
  which FFmpeg turns into VLC tables, are walked as trees instead; they are only used while
  reading the header. Release-build speed on the retail files is 10,000–25,000 frames per
  second for the larger clips (`cargo run --release -p park-smacker --example smk_bench --
  <files>`), far above the 14 fps needed, so no table-driven fast path.
- **`SIMPARK.SMK` is a BMP** (the ranger certificate), read by `park_formats::bmp`, not the
  video crate. `park-tool smk` accepts both and writes PNGs.

## Testing

- `crates/park-smacker/tests/ffmpeg_oracle.rs`: decodes all 19 retail files and compares every
  frame, indices and palette, with `ffmpeg -f rawvideo -pix_fmt pal8` (which appends the
  palette to each frame). 1,517 frames, all identical. Skipped without game files or without
  `ffmpeg` on `PATH`. Exactness is only guaranteed against the FFmpeg version in
  `PROVENANCE.md`; a later FFmpeg that changes behaviour shows up here.
- `crates/park-smacker/tests/synthetic.rs`: hand-built streams with single-leaf trees covering
  each block type, SMK4 full-block modes, palette chunks, audio chunks, the ring frame,
  rewinding, truncation and byte-level corruption (no panics).
- Unit tests for the bit reader, tree reading, code lookup with its recent-value cache, run
  lengths, palette updates and header parsing.
- Fuzz targets `smacker` and `bmp` in `fuzz/`.

## Open questions

- Frame selection by the game: `10_1FR.SMK` has 1,176 frames and the Rizzo clips are
  presumably driven by lip-sync scripts (types 8 and 9 text). No frame after 0 is a keyframe,
  so random access means decoding forward from frame 0; if the game shows frames out of order,
  decode once and cache the pictures (the files are small: 192 × 312 × 1,176 ≈ 70 MB at worst
  for `10_1FR`, so caching that one needs thought). To settle with the Rizzo behaviour spec
  (R10).
  *Answered (2026-11-30, R10):* `RIZHEAD` and `RIZBOD` are shown out of order: each 125 ms
  tick shows any of their 15 and 16 frames (`rizzo.md` §8), so decode them once and cache
  (15 × 96 × 64 and 16 × 192 × 312 bytes). Every other video the game uses plays straight
  through once. `10_1FR.SMK` is not used by the game, nor are `FLYCAT.SMK`, `JMPDIR01.SMK`,
  `JMPINS01.SMK`, `JUMPDIS.SMK` and `PICTEE01.SMK` (the executable names only `RIZHEAD`,
  `RIZBOD`, `BHEAVE01`, `JIN`, `JOUT`, `JUMPDIS1`, `WAVBOT1`, `WAVESI01`, `HEDAPS01`, `PICTEE`,
  `CATFLY01`, `INTRO`, `BOSS` and the `SIMPARK.SMK` bitmap).
- How the original presents each video (position, transparency of index 0, whether the video
  palette replaces the game's): for the renderer and game shell, from observation.
  *Answered for Rizzo's videos (2026-11-30, R10):* `rizzo.md` "Videos" gives every position;
  the colours are mapped onto the game palette (the palette is not replaced), and pixels that
  land on palette entry 253 (the magenta background) are transparent, not index 0.
- `INTRO.SMK` and `BOSS.SMK` are blank single frames in this copy of the game; the real ones
  may differ (larger, with audio).

# Smacker video (`DATA/*.SMK`)

RAD Game Tools' Smacker format. It is publicly documented, so this page only points to the
documentation and records what SimPark's files contain. The decoder is `park-smacker`, a port of
FFmpeg's (see [`../design/video-decoding.md`](../design/video-decoding.md)).

**Public documentation**: the MultimediaWiki page
<https://wiki.multimedia.cx/index.php?title=Smacker> (header, frame table, Huffman trees, block
types, palette chunks, audio), and FFmpeg's `libavformat/smacker.c` and `libavcodec/smacker.c`.

## Structure in brief

A 104-byte header (signature `SMK2` or `SMK4`, width, height, frame count, frame rate, flags,
audio sizes and rates, Huffman tree sizes), then a table of frame sizes (4 bytes each; bit 0 =
keyframe), a table of frame flags (1 byte each; bit 0 = palette chunk, bits 1–7 = audio chunk
for tracks 0–6), the packed Huffman trees, and the frames. Each frame holds an optional palette
chunk (an incremental update with 6-bit colour components), optional audio chunks, and the
video data: a stream of 4 × 4 blocks (two-colour, full, skip or solid fill) coded with the four
header trees.

Frame rate field: positive = milliseconds per frame, negative = 10 µs units per frame, 0 =
10 fps. Header flag bit 0 means the file ends with a **ring frame**, an extra frame repeating
frame 0 so playback can loop from the last frame back to frame 1.

## Observed

19 files in `DATA/` start with `SMK2`; `SIMPARK.SMK` is a BMP ([bmp.md](bmp.md)).

| File | Size | Frames | fps | Notes |
|---|---|---|---|---|
| `10_1FR.SMK` | 192 × 312 | 1176 | 8 | |
| `BHEAVE01.SMK` | 196 × 84 | 5 | 10 | |
| `BOSS.SMK` | 640 × 400 | 1 | 14.08 | blank in this copy |
| `CATFLY01.SMK` | 244 × 228 | 49 | 10 | |
| `FLYCAT.SMK` | 244 × 228 | 49 | 8 | |
| `HEDAPS01.SMK` | 60 × 188 | 24 | 10 | |
| `INTRO.SMK` | 640 × 400 | 1 | 14.08 | blank in this copy |
| `JIN.SMK`, `JOUT.SMK` | 192 × 312 | 3 | 10 | |
| `JMPDIR01.SMK` | 420 × 396 | 9 | 8 | |
| `JMPINS01.SMK` | 236 × 288 | 3 + ring | 8 | the only file with a ring frame |
| `JUMPDIS.SMK` | 364 × 380 | 8 | 8 | |
| `JUMPDIS1.SMK` | 364 × 380 | 8 | 10 | |
| `PICTEE.SMK`, `PICTEE01.SMK` | 160 × 168 | 49 | 8 | |
| `RIZBOD.SMK` | 192 × 312 | 16 | 10 | Rizzo's body |
| `RIZHEAD.SMK` | 96 × 64 | 15 | 10 | Rizzo's head |
| `WAVBOT1.SMK` | 64 × 84 | 24 | 10 | |
| `WAVESI01.SMK` | 80 × 156 | 24 | 8 | |

Across all 19: no audio tracks, no Y-interlace or Y-double flags, a palette chunk on frame 0
only (the palette never changes afterwards), no frame flagged as a keyframe in the size table
(only frame 0 is self-contained, so reaching frame *n* means decoding frames 0 to *n*), and no
bytes after the last frame.

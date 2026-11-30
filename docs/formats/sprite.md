# Sprites (`.SPD` type 0)

An 8-bit indexed image with a hotspot, stored as run-length-encoded rows with transparency.

## Header

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | size of the entry minus 4 |
| 4 | 2 | width |
| 6 | 2 | height |
| 8 | 2 | hotspot x (signed) |
| 10 | 2 | hotspot y (signed) |
| 12 | 1 | key colour index |
| 13 | … | *height* rows |

Observed: the hotspot is often negative. In drawing, the image's top-left corner goes at the
draw position **plus** the hotspot, so the anchor point sits at minus the hotspot from the
top-left corner. A negative hotspot therefore puts the anchor below and to the right of the
corner. Source: [`../research/behaviour/interface.md`](../research/behaviour/interface.md)
(sprite IDs; mirrored drawing is covered there too).

## Rows

Each row starts with a 2-byte length that **includes** those 2 bytes, then a sequence of
operations until the row's end. Each operation is a 1-byte opcode and a 1-byte count *c*
meaning *c* + 1 pixels:

| Opcode | Operand | Meaning |
|---|---|---|
| 1 | *c* + 1 colour bytes | literal pixels, all opaque |
| 2 | 1 colour byte | that colour, *c* + 1 times, opaque |
| 3 | none | *c* + 1 transparent pixels |
| 4 | *c* + 1 colour bytes | literal pixels; those equal to the key colour are transparent |

Operations start at x = 0 and advance left to right. Pixels after the last operation, up to
the width, are transparent. A row of length 2 is fully transparent.

Observed over all 2,319 sprites:
- no row extends past the width;
- opcode-4 runs always contain the key colour, opcode-1 and opcode-2 runs never do;
- after the last row, 0–3 zero bytes pad the entry to a multiple of 4 bytes;
- opcodes other than 1–4 never occur; a parser rejects them;
- the largest sprites are 640 × 480 (full-screen images in `COMPUTER.SPD`);
- one sprite is 0 × 0 with a hotspot and no rows (`SIMPARK.SPD` group 39101, frame 30), so
  empty images are valid.

## Palettes

A palette is 768 bytes: 256 entries of **blue, green, red** (in that order), each a full 8-bit
value (0–255, not VGA 6-bit). `park_formats::palette::Palette` returns them as RGB.

- `SIMPARK.SPD` type 4, ID 0: the master palette, the only palette in the data. Read as BGR,
  every sprite group has natural colours: group 5000 is green summer trees on tan soil, 6001
  the same trees in autumn colours, 7001 bare winter trees, and the `COMPUTER.SPD` screens look
  right. Read as RGB, the greens and browns come out cyan and blue: that was the "blue tint"
  question, now settled (checked by rendering groups 5000 and 6001 both ways, 2026-11-29;
  confirmed by [`park-rendering.md`](../research/behaviour/park-rendering.md)).
- In the running game, entries 0–9 and 246–255 show the Windows system colours instead of the
  file's values (the file has filler there). The renderer substitutes them; the table is in
  `park-rendering.md`.
- The 768-byte type-0 entries in groups 38251 (entry 5), 38351 (entry 1) and 38401 (entry 8)
  are ordinary sprites that happen to be 768 bytes long, not palettes.
- The game never changes the palette at run time: seasons are separate sprites, not palette
  swaps, and there is no colour cycling or fading.

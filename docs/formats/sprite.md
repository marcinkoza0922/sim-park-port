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

A palette is 768 bytes: 256 entries of red, green, blue, each a full 8-bit value (0–255, not
VGA 6-bit).

- `SIMPARK.SPD` type 4, ID 0: the master palette. With it, the main menu, park view and most
  sprites have natural colours.
- `SIMPARK.SPD` type 0 groups 38251 (entry 5), 38351 (entry 1) and 38401 (entry 8) each hold a
  palette, presumably for the full-screen images in those groups.
- `COMPUTER.SPD` has no palette; its screens look right with the master palette.

**Open question:** some sprite groups look wrong with the master palette (e.g. group 6001, a
second set of the tree images in group 5000, comes out cyan; some animals come out blue). Either
those are intentional variants (winter/frost), or the game replaces part of the palette at
runtime (seasons). To settle it from observation of the running game, compare screen pixels of
a known sprite across seasons.

# Windows bitmap (`.BMP`, and `DATA/SIMPARK.SMK`)

`DATA/SIMPARK.SMK` is not a Smacker video: it is a plain Windows bitmap with the wrong
extension (`file` reports "PC bitmap, Windows 3.x format, 476 x 282 x 8"). It holds the
printable **ranger certificate** ("Certificate of Highest Ecological Achievement", with a form
for the National Arbor Day Foundation tree offer). It's the only BMP in the data seen so far.

This is the standard Windows device-independent bitmap format (public documentation:
Microsoft's `BITMAPFILEHEADER` / `BITMAPINFOHEADER` reference). Only what the reader supports is
described here.

## Layout

All integers little-endian.

**File header** (14 bytes)

| Offset | Size | Field |
|---|---|---|
| 0 | 2 | signature `BM` |
| 2 | 4 | file size (not checked) |
| 6 | 4 | reserved |
| 10 | 4 | offset of the pixel data from the start of the file |

**Info header** (at 14; 40 bytes or longer)

| Offset | Size | Field |
|---|---|---|
| 14 | 4 | header size: 40 (`BITMAPINFOHEADER`); larger V4/V5 headers are accepted and their extra fields ignored |
| 18 | 4 | width, signed |
| 22 | 4 | height, signed: positive = rows stored bottom-up, negative = top-down |
| 26 | 2 | planes, must be 1 |
| 28 | 2 | bits per pixel, must be 8 |
| 30 | 4 | compression: 0 = none, 1 = RLE8 |
| 34 | 4 | image data size (may be 0; not checked) |
| 38 | 8 | horizontal and vertical resolution, pixels per metre (ignored) |
| 46 | 4 | palette entries used; 0 means 256 |
| 50 | 4 | "important" colours (ignored) |

**Palette**: directly after the info header (offset 14 + header size), one 4-byte entry per
colour used, in the order blue, green, red, reserved.

**Pixels** (at the data offset), one byte per pixel:

- Uncompressed: each row padded to a multiple of 4 bytes; bottom row first unless the height is
  negative.
- RLE8 (bottom-up only): byte pairs. `n, v` with n > 0 repeats colour `v` n times. `0, 0` ends
  the line, `0, 1` ends the bitmap, `0, 2, dx, dy` moves the cursor right and up, and `0, n`
  with n ≥ 3 is followed by n literal pixels, padded to an even byte count. Pixels the stream
  never sets are index 0; runs past the end of a row are clipped.

## Observed (`SIMPARK.SMK`)

| Field | Value |
|---|---|
| size | 135,312 bytes (= file size field) |
| width × height | 476 × 282, bottom-up |
| compression | none |
| palette | 256 entries, header size 40, so pixel data at 1078 |
| row stride | 476 (already a multiple of 4) |
| trailing bytes | 2 after the last row |

## Reader

`park_formats::bmp::Bmp::parse` returns the size, the palette as `park_formats::palette::Palette`
(entries beyond those used are black), and top-down palette indices. It rejects other bit
depths, OS/2 headers, compressions other than 0 and 1, top-down RLE8, palettes over 256
entries, pixel data overlapping the palette or past the end of the file, and pictures over
2^24 pixels. Checked identical to FFmpeg's BMP decoder on `SIMPARK.SMK`.

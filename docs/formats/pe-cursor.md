# PE cursor resources (`SIMPARK.EXE`)

SimPark's tool cursors are stored as standard Windows PE resource entries (`RT_GROUP_CURSOR`
and `RT_CURSOR`) inside `SIMPARK.EXE`'s `.rsrc` section. The parser (`park_formats::pe_cursor`)
reads only the PE header, section table, resource directory tree, and cursor image payloads;
it never inspects executable code.

## PE container

All fields are little-endian:

1. **DOS header**: bytes `0..2` are `MZ`; `u32` at offset `0x3C` (`e_lfanew`) gives the file
   offset of the PE signature.
2. **PE signature and COFF header** (at `e_lfanew`): `PE\0\0` (4 bytes), followed by the
   20-byte COFF header giving `NumberOfSections` (`u16` at +2) and `SizeOfOptionalHeader`
   (`u16` at +16).
3. **Optional header** (immediately after the COFF header):
   - Magic `0x010B` (PE32): `NumberOfRvaAndSizes` at +92, data directories start at +96.
   - Magic `0x020B` (PE32+): `NumberOfRvaAndSizes` at +108, data directories start at +112.
   - Data directory entry #2 (offset +16 from data directories start) is `(VirtualAddress, Size)`
     of the resource table (`.rsrc`). If either is zero, the binary has no resources.
4. **Section headers** (immediately after the optional header, 40 bytes each):
   `VirtualAddress` (+12), `SizeOfRawData` (+16), `PointerToRawData` (+20). Any RVA range
   `(rva, size)` resolves to file bytes inside the section whose raw range covers it.

## Resource directory tree

The `.rsrc` section holds a 3-level tree:

- **Level 1 (Type)**: integer IDs `1` (`RT_CURSOR`) and `12` (`RT_GROUP_CURSOR`). Named
  entries (bit 31 of `NameOrId` set) and other resource types are skipped.
- **Level 2 (Resource ID)**: integer ID (`u16`).
- **Level 3 (Language)**: the first entry is a leaf `IMAGE_RESOURCE_DATA_ENTRY` (16 bytes:
  `OffsetToData` RVA, `Size`, `CodePage`, `Reserved`).

Directory offsets are relative to the start of `.rsrc`, with bit 31 set for subdirectories and
clear for leaf data entries. Cyclic offsets (pointing back to an ancestor directory) and
directories deeper than 3 levels are rejected.

## `RT_GROUP_CURSOR` payload

`NEWHEADER` (6 bytes):

| Offset | Type | Meaning |
|---|---|---|
| 0 | `u16` | `wReserved` (must be `0`) |
| 2 | `u16` | `wResType` (must be `2` for cursors) |
| 4 | `u16` | `wResCount` (number of entries, `>= 1`) |

Followed by `wResCount` 14-byte `GRPCURSORDIRENTRY` records:

| Offset | Type | Meaning |
|---|---|---|
| 0 | `u16` | `wWidth` (pixels) |
| 2 | `u16` | `wHeight` (2 × cursor height, covering XOR + AND masks) |
| 4 | `u16` | `wPlanes` |
| 6 | `u16` | `wBitCount` |
| 8 | `u32` | `dwBytesInRes` |
| 12 | `u16` | `nID` — integer resource ID in `RT_CURSOR` |

When a group lists multiple entries, the parser picks the highest `wBitCount` (breaking ties
by largest area).

## `RT_CURSOR` payload

Starts with a 4-byte `LOCALHEADER` (`hotspot_x: u16`, `hotspot_y: u16`), immediately followed
by a standard uncompressed (`BI_RGB = 0`) Windows DIB (`BITMAPINFOHEADER`, `biSize >= 40`):

- `biWidth` is the cursor width (`1..=256`).
- `biHeight` is positive, even, and equal to `2 * height` (`height` in `1..=256`). Both the
  XOR colour bitmap and the 1-bpp AND mask are stored bottom-up (row 0 is the bottom row),
  each row padded to a 4-byte boundary.
- Supported `biBitCount` values: `1`, `4`, `8`, `24`, `32`.
- For `biBitCount <= 8`, a BGRX palette follows the DIB header (`biClrUsed` entries, or
  `1 << biBitCount` if `biClrUsed == 0`).

### Pixel conversion to RGBA8

- **1-bpp monochrome** (bit 7 = leftmost pixel in each byte):

  | XOR bit | AND bit | Win32 GDI meaning | RGBA8 output |
  |---|---|---|---|
  | `0` | `1` | transparent (screen) | `[0, 0, 0, 0]` |
  | `0` | `0` | colour 0 (black) | `[pal[0].r, pal[0].g, pal[0].b, 255]` |
  | `1` | `0` | colour 1 (white) | `[pal[1].r, pal[1].g, pal[1].b, 255]` |
  | `1` | `1` | inverted screen | `[255, 255, 255, 255]` |

  Modern RGBA cursor APIs (Wayland, X11, Windows RGBA cursors, macOS) have no XOR-invert
  blend mode, so `(XOR=1, AND=1)` is mapped to opaque white so inverted outlines remain
  high-contrast and visible. (None of SimPark's retail cursors use inverted pixels.)

- **4-bpp and 8-bpp indexed**: `AND == 1` produces `[0, 0, 0, 0]`; `AND == 0` produces the
  palette RGB entry with alpha `255`.
- **24-bpp BGR**: `AND == 1` produces `[0, 0, 0, 0]`; `AND == 0` produces `[R, G, B, 255]`.
- **32-bpp BGRA**: if any pixel has a non-zero alpha byte, each pixel's own `[R, G, B, A]`
  is used directly; otherwise transparency falls back to the 1-bpp AND mask.

## Observed in retail `SIMPARK.EXE`

- PE32 executable (`magic = 0x010B`), 6 sections, `.rsrc` at RVA `0x9F000` (10,992 bytes).
- 11 `RT_GROUP_CURSOR` entries with IDs `30`, `31`, `32`, `50..=57`, referencing 11
  `RT_CURSOR` entries with IDs `5..=15`.
- Every cursor is 32 × 32, 1-bpp monochrome (308 bytes: 4-byte hotspot + 40-byte header +
  8-byte black/white palette + 128-byte XOR + 128-byte AND), with no inverted pixels.
- Hotspots: `(0, 31)` for cursors `30`, `31`, `32`, `50..=56`; `(15, 15)` for cursor `57`.

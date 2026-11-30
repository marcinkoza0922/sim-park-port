# Saved parks (`*.PRK`)

DRAFT: container section only; the rest is filled in from controlled saves.

## Container

All integers little-endian. Four-character IDs are stored as a little-endian `u32` of the
multi-character constant, so their bytes appear reversed on disk (`MAP ` is written ` PAM`,
`MIFF` is written `FFIM`). This spec writes them in reading order.

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | `MIFF` |
| 4 | u32 | form size (see below) |
| 8 | 4 | form type `PARK` |
| 12 | … | chunks, back to back, to the end of the file |

Each chunk: 4-byte ID, `u32` body size, body. No padding.

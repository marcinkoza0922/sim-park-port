# `.SPD` resource archive

The game's four archives (`SIMPARK.SPD`, `SOUNDZ.SPD`, `COMPUTER.SPD`, `RIZZO.SPD`, named in
`SIMPARK.INI` under `[spud]`) share one layout: an index of typed resource groups, followed by
the entry data. There is no file header or magic number.

## Index

The file starts with a sequence of groups:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | resource type (see below) |
| 4 | 4 | group ID |
| 8 | 4 | entry count *n* |
| 12 | 12 × *n* | entries |

Each entry:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | absolute file offset of the data |
| 4 | 4 | data size in bytes |
| 8 | 4 | always 0 (observed) |

An entry with size 0 is an empty slot (observed: offset 0 too). Slots matter: an entry's
position in its group is its index (for sprites, the animation frame number).

The index ends with a single 4-byte value **11** where the next group's type would be.
Observed: 16 bytes of unspecified content follow the end marker, then the first entry's data.

Observed in all four archives:
- entry data regions are contiguous and in no particular order relative to the index, with no
  gaps, overlaps or trailing bytes;
- each (type, ID) pair occurs at most once;
- types range from 0 to 10.

A parser rejects: a type above 11, an entry whose data runs past the end of the file or into
the index, non-zero third entry fields, and duplicate (type, ID) pairs.

## Resource types

| Type | Contents | Spec |
|---|---|---|
| 0 | sprites (one group per animated object or image set; entry index = frame). Three entries happen to be 768 bytes long (groups 38251, 38351, 38401) but are ordinary sprites, not palettes | [sprite.md](sprite.md) |
| 1 | animation definitions (text), group ID = 30000 + 50 × object type; the sprites are found through the `BaseID` line | [text-resources.md](text-resources.md#animation-definitions-type-1) |
| 2 | text: the credits, the species identifier trees and bird-call spellings ("weak-weak") | [text-resources.md](text-resources.md#type-2-call-text-credits-and-identifier-trees) |
| 3 | object table: one binary record per object type (name, parameters) | [object-table.md](object-table.md) |
| 4 | master palette (768 bytes) | [sprite.md](sprite.md#palettes) |
| 5 | sound effects and music (DWD) | [dwd.md](dwd.md) |
| 6 | encyclopedia pages (text) | [text-resources.md](text-resources.md#encyclopedia-pages-type-6) |
| 7 | email messages (text) | [text-resources.md](text-resources.md#email-type-7) |
| 8 | Rizzo scripts with mouth tokens (`R0`–`R14`, `W1`–`W12`, `E`); inferred to drive the head | [text-resources.md](text-resources.md#rizzo-scripts-types-8-and-9) |
| 9 | Rizzo scripts with gesture tokens (`R1`, `W`, `S0`–`S5`, `E`); inferred to drive the body | [text-resources.md](text-resources.md#rizzo-scripts-types-8-and-9) |
| 10 | Rizzo voice lines (DWD) | [dwd.md](dwd.md) |

Text entries are Windows-1252 with CRLF line endings.

## Observed contents

| Archive | Groups | Entries (incl. empty) | By type |
|---|---|---|---|
| `SIMPARK.SPD` | 221 | 2,103 | 0: 129 groups, 1,695 sprites, 3 palettes, 107 empty · 1: 90 · 3: 1 group of 207 · 4: 1 |
| `SOUNDZ.SPD` | 5 | 146 | 5: 122 sounds, 24 empty |
| `COMPUTER.SPD` | 16 | 1,025 | 0: 10 groups, 624 sprites, 93 empty · 2: 3 groups · 6: 1 group · 7: 2 groups |
| `RIZZO.SPD` | 67 | 845 | 5: 101 sounds · 8: 18 groups · 9: 18 groups · 10: 26 groups, 430 sounds |

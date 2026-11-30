# Original file formats

Byte-level specs, written from observation of the data files (see the clean-room policy in
[`../design/goals-and-constraints.md`](../design/goals-and-constraints.md#clean-room-policy)).
All integers are little-endian. "Observed" statements describe the retail data checked so far
(the English release of SimPark 1.0); parsers reject anything outside them unless a spec says
otherwise.

| File | Contents | Spec | Parser |
|---|---|---|---|
| `DATA/*.SPD` | resource archives: sprites, palettes, sounds, text, tables | [spd.md](spd.md) | `park_formats::spd` |
| sprites in `.SPD` (type 0) | run-length-encoded 8-bit images | [sprite.md](sprite.md) | `park_formats::sprite` |
| palettes in `.SPD` (type 4, some in type 0) | 256 × RGB | [sprite.md](sprite.md#palettes) | `park_formats::palette` |
| `BACKGND.DWD`, sounds in `.SPD` (types 5, 10) | DiamondWare digitized audio | [dwd.md](dwd.md) | `park_formats::dwd` |
| text in `.SPD` (types 1, 2, 6, 7, 8, 9) | animation definitions, encyclopedia, email, lip-sync scripts | todo | — |
| object table in `.SPD` (type 3) | one record per plantable/placeable object | todo | — |
| `DATA/*.SMK` | Smacker 2 video (public format; 19 files, no audio) | [smk.md](smk.md) | `park_smacker` (port of FFmpeg's) |
| `DATA/SIMPARK.SMK` | the ranger certificate: a plain 8-bit Windows BMP despite its name | [bmp.md](bmp.md) | `park_formats::bmp` |
| `SIMPARK.INI` | Windows INI: data paths, options | todo | — |
| `*.PRK` | saved parks | todo | — |

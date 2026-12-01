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
| animation definitions in `.SPD` (type 1) | `Key value` lines: base sprite ID, frame lists, speed, entrance | [text-resources.md](text-resources.md#animation-definitions-type-1) | `park_formats::anim_def` |
| credits, call text, identifier trees in `.SPD` (type 2) | three text formats told apart by group | [text-resources.md](text-resources.md#type-2-call-text-credits-and-identifier-trees) | `park_formats::call_text` |
| encyclopedia pages in `.SPD` (type 6) | five `*`-terminated sections | [text-resources.md](text-resources.md#encyclopedia-pages-type-6) | `park_formats::encyclopedia` |
| email in `.SPD` (type 7) | marker, sender, subject, one-line body | [text-resources.md](text-resources.md#email-type-7) | `park_formats::email` |
| Rizzo scripts in `.SPD` (types 8, 9) | comma-separated token streams | [text-resources.md](text-resources.md#rizzo-scripts-types-8-and-9) | `park_formats::rizzo_script` |
| object table in `.SPD` (type 3) | one record per object type (207): name, price, life history, footprint | [object-table.md](object-table.md) | `park_formats::object_table` |
| `DATA/*.SMK` | Smacker 2 video (public format; 19 files, no audio) | [smk.md](smk.md) | `park_smacker` (port of FFmpeg's) |
| `DATA/SIMPARK.SMK` | the ranger certificate: a plain 8-bit Windows BMP despite its name | [bmp.md](bmp.md) | `park_formats::bmp` |
| `SIMPARK.INI` | Windows INI: video directory, archive paths, tutorial | [ini.md](ini.md) | `park_formats::ini` |
| `SIMPARK.EXE` (`.rsrc`) | PE cursor resources (`RT_GROUP_CURSOR` / `RT_CURSOR`) | [pe-cursor.md](pe-cursor.md) | `park_formats::pe_cursor` |
| `*.PRK` | saved parks: a reversed-ID chunk file (terrain, money and calendar, individuals, visitors, species histories, email, graph slots) | [prk.md](prk.md) | `park_formats::prk` |

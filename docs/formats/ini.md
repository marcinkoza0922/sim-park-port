# `SIMPARK.INI`

A plain Windows INI file in the game directory that tells the game where its data lives.
Parser and writer: `park_formats::ini`; tool: `park-tool ini [FILE]`.

## The shipped file

Windows-1252 (all ASCII), CRLF line endings, a final CRLF, no comments, no quoting:

| Section | Key | Value | Meaning |
|---|---|---|---|
| `[smacker]` | `path` | `.\data` | directory of the `.SMK` videos |
| `[spud]` | `main` | `.\data\simpark.spd` | main archive |
| | `soundz` | `.\data\soundz.spd` | sound archive |
| | `pda` | `.\data\computer.spd` | in-game computer archive |
| | `rizzo` | `.\data\rizzo.spd` | Rizzo archive |
| `[TUTORIAL]` | `path` | `C:\WAREZ\S\tutorial\RizzTut.exe` | the tutorial program, absent from this copy; the path is on the original author's drive |

Section and key names are mixed case (`[TUTORIAL]` vs `[spud]`), and the paths are lower
case while the files on disk are upper case: the game relies on Windows ignoring case.
Blank lines separate the sections.

## Syntax

The reader follows the conventions of the Windows profile functions, as far as the file
needs them:

- A line is trimmed of surrounding whitespace before it is classified. Lines end at LF; a CR
  before it is dropped.
- `[name]` starts a section; the name is what lies between `[` and the first `]`, trimmed.
  Anything after the `]` is ignored.
- Inside a section, `key=value` is an entry, split at the first `=`; key and value are
  trimmed, and one pair of double quotes around the whole value is removed.
- A line starting with `;` is a comment. There are no inline comments: `k = v ; x` has the
  value `v ; x`.
- Blank lines, lines without `=`, and anything before the first section are kept but ignored.
- Section and key names match ignoring ASCII case. The first matching entry wins; a section
  that appears twice is searched in file order.

## Paths

Values are Windows paths with `\` (or `/`) separators. They are mapped onto the game
directory (`GameDir`):

| Form | Example | Mapping |
|---|---|---|
| relative | `.\data\simpark.spd`, `data` | resolved under the game directory, ignoring case; *not found* if missing |
| drive | `C:\WAREZ\…`, `C:foo` | unresolvable: the player's drive layout is unknown |
| UNC | `\\server\share\…` | unresolvable |
| rooted | `\data` | unresolvable (root of the current drive) |
| contains `..` | `.\data\..\x` | unresolvable: would leave the game directory |

Unresolvable paths are reported as such, never guessed.

## Writing

`Ini::set` changes one value and keeps every other line byte for byte, including comments,
blank lines, unknown sections and keys, and the original spelling of names. A changed entry
is rewritten as `key=value` with the existing key spelling; a new key goes after the last
entry of the first matching section; a new section goes at the end, after a blank line.
Output uses CRLF line endings and Windows-1252; characters that Windows-1252 can't hold are
an error. An unchanged file is written back identical, except that a missing final line
ending is added.

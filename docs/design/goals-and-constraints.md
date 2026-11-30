# Goals and constraints

## Goals

- Play SimPark on modern systems with the original game's look, sound and simulation behaviour.
- The player supplies the original files; the port contains no original code or data.
- Licence: GPL-3.0-or-later (`LICENSE`).

## Clean-room policy

*Not legal advice. This follows the two-team clean-room method long used for compatible
reimplementations: the people who study the original code never write ours, and the people who
write ours only ever see plain-language specifications.*

### Sources of knowledge

| Source | Who may use it | Output |
|---|---|---|
| Game data files (`.SPD`, `.SMK`, `.DWD`, `.INI`, saved parks) | everyone | format specs in `docs/formats/`, code |
| Running the original game (observation, measurement, screenshots, recordings) | everyone | notes in `docs/research/observations/` |
| Public documentation (e.g. the manual, `TEKTIP95.WRI`, published format docs such as the Smacker format) | everyone | cited in docs |
| Executable metadata only (PE headers, version resources, import/export tables, RTTI class names, embedded strings) | everyone | facts in docs |
| **Original code**: disassembly or decompilation of `SIMPARK.EXE` and the shipped middleware DLLs (`SMACKW32.DLL`, `DWSW*.DLL`) | **research role only** | behaviour specs in `docs/research/behaviour/` |

### The two roles

Every task that touches original code is given one role in its brief, and an agent or person
never holds both for the same subsystem.

- **Research role.** May use Ghidra, REA or any disassembler/decompiler on the original
  executables. Its only output is **behaviour specs**. Research agents are run as separate
  subagent sessions, never by the coordinating session.
- **Implementation role.** Writes everything in `src/`, `crates/` and the tests. Never uses
  Ghidra/REA (or any other disassembler) on original executables, and never reads decompiler
  output, research scratch files or research hand-off transcripts. Works from data files,
  behaviour specs and observation only.
- **Coordinator** (the main session that assigns and merges work) stays on the implementation
  side. It reads research output only after it has become a reviewed spec in the repo.

**Taint is permanent per session.** An agent session or person that has seen original code
counts as research for that subsystem for good, and must not later write or edit implementation
code for it. Use a fresh session for the implementation.

**What counts as touching original code:** using Ghidra/REA or another disassembler or
decompiler on a shipped executable, beyond the metadata row above. Using REA or other tools on
*data files* is ordinary format research and open to everyone.

### What a behaviour spec may contain

Specs describe *what the game does*, at the level a tester or designer would describe it, so
that an independent implementation produces the same behaviour.

Allowed:
- Observable behaviour, rules and their conditions ("a tree reaches its next growth stage after
  N months if its happiness stays above H").
- State machines, as states, transitions and triggering conditions in prose or a table.
- Formulas in mathematical notation, with the meaning of each term.
- Constants and tuning values, saying where each comes from: hard-coded values are noted as
  such; values that live in the data files are given as their location (archive, resource ID,
  field) rather than restated.
- Order of events and timing.
- Which data a behaviour reads, and how it interprets it.
- Names that also appear in the data files or the game's visible text.

Not allowed:
- Code or pseudocode in any language, including "cleaned-up" decompiler output, and
  line-by-line paraphrases of control flow.
- Function, variable, member or class names taken from the original code, unless they also
  appear in data files or visible text. Describe things by what they do.
- Addresses, offsets into executables, or decompiler-generated names. These stay in the
  research scratch area.
- Struct or class layouts of the original code's in-memory data. Describe what's stored, not
  how it's laid out in memory. (On-disk formats are data, and belong in `docs/formats/`.)

### Process

1. **Research task.** A subagent with the research role, in its own session, scoped to one
   subsystem. Ghidra projects, decompiler output, notes and addresses live **outside the
   repository**, under `~/simpark-research/<subsystem>/` (never in a worktree, never committed).
2. **Spec.** The research agent writes `docs/research/behaviour/<subsystem>.md` from the
   template in [`../research/README.md`](../research/README.md), with a provenance header:
   binary, version, date, research task ID, and the confidence for each claim.
3. **Hand-off.** The research agent's hand-off report contains only the spec and spec-level
   notes, never code, addresses or decompiler excerpts.
4. **Spec review.** A separate reviewer session (no access to research material) checks the
   spec against the rules above before it's merged. Anything that reads like code, or names
   internal symbols, goes back to research for rewriting.
5. **Implementation.** A fresh implementation-role session implements from the merged spec,
   the data files and observation. Questions go back to research **in writing**, as a
   "Questions from implementation" section in the spec, answered there under the same rules.
6. **Log.** Every research task is logged in `docs/research/README.md`.

### Compatibility tooling for the original game

Patches or shims that make the *original* executable run on modern systems (used as a
reference for observation) are research-role work. They live under `~/simpark-research/`, are
never committed, and the port never depends on them. Their hand-off states what was changed
in behavioural terms ("skips the 256-colour display check") and how to apply it.

### Other rules

- Format findings are written up in `docs/formats/` as descriptions, and code is written from
  those descriptions.
- Tests may read the player's game files, but fixtures committed to the repo must be synthetic.
- **Third-party open-source code is different.** It may be ported when its licence is
  compatible with GPL-3.0-or-later (e.g. LGPL-2.1+, MIT, BSD, Apache-2.0, MPL-2.0), such as
  FFmpeg's Smacker decoder (LGPL-2.1+). The ported code keeps its original licence and
  copyright notices in a header, the crate's `license` field states that licence, and a
  `PROVENANCE.md` names the upstream project, version and files. This applies only to
  independent open-source projects, never to code derived from the original game.
- Game data never enters git. `.gitignore` excludes `/SIMPARK`.

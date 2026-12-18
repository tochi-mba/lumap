---
id: tool-hang-it-straight
title: Set-up tool: Hang It Straight, level lines and nail marks from one sheet of paper
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/handles.rs, crates/lumap-core/src/geom.rs, crates/lumap-session/src/square.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: the whole projector, on the main wall.

Pitch: Tape one sheet of paper to the wall, fit a box of light to it, and the wall becomes a
ruler: level lines, centimetres and marks for where the nails go.

The moment: You hang three frames, evenly spaced and level, without a tape measure.

How it works: A sheet of A4 has a known size. Drag four corners of light on to its corners and
lumap knows how its pixels lie on the wall and how big they are. Type in the frames ("three, 40 by
50 cm, 8 cm apart, middle at eye height") and their outlines appear at full size, with a cross at
each hook. It can also answer "how big is the picture", "is this screen straight", and measure
anything on the wall between two points. Which way is up comes from the long edges of a real door
or window in the scan, or from a spirit level against the bottom line. No scan: the sheet alone is
enough.

Settings: `Sheet` (A4 / Letter / bank card, default A4); `Frames` (number, size and gap); `Middle
at` (100 to 200 cm, default 150); `Units` (cm / inches, default cm).

Built from: corner dragging in `crates/lumap-app/src/editor/handles.rs`; `Homography` in
`crates/lumap-core/src/geom.rs`; `crates/lumap-session/src/square.rs`; the door edges in
`ScanData::found`.

Hard part: A pixel of error on a 30 cm sheet grows to several millimetres two metres away. After
the first fit, ask for a second sheet at the far end and fit both together; print the likely error
on the wall ("within 4 mm").

Done when: a test with 1 px of shake on the corners keeps a line two metres long level to 5 mm
with two sheets; on the rig, a spirit level agrees.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-hang-it-straight.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

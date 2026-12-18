---
id: look-advent-door
title: New look: Advent door, twenty-four shutters and one more open every day
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/banner/layout.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The door has twenty-four little shutters, and one more is open every day of December.

The moment: Today's shutter is rattling, and something inside is trying to get out.

How it works: The shutters fit the shape: four across and six down on a door, eight by three on a
wide front. Each is numbered. Days gone by stand open with a small lit scene inside: a candle, a
robin, a train, a snow globe. Today's shakes and swings open with a spill of warm light shortly
after the look starts, and again each hour. Tomorrow's shows a crack of light. With music the open
scenes glow on the beat. Set another date and it counts the last twenty-four days to a birthday or
a wedding. Outside that time all the shutters are shut and one peeps.

Settings: the day it leads to (any date, as `text`; default 24 December); lamp warmth (0 to 1,
default 0.7, the dial); shutter tint (default painted red and green); Move with the music (off).

Built from: the hour part with `civil_from_unix_secs` in `sun.rs`, digits from the fonts in
`crates/lumap-sources/src/banner/layout.rs`, a grid of cells as `Windows` in `generator/looks.rs`
has.

Hard part: twenty-four small pictures is real work, and each is only about 45 pixels across. Draw
them as two-colour shapes, ship eight that repeat with changed colours, and add more.

Done when: with the date held at 1, 15 and 24 December a test counts 1, 15 and 24 open; every
number can be read from the sofa on a real door.

Cost: light. A baked sheet, rebuilt once a day, and one or two moving shutters.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-advent-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

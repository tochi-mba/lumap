---
id: projector-opens-on-the-right-display
title: A projector is known by its monitor, not by the number Windows gives it today
status: open
priority: 2
area: rig
files: [crates/lumap-session/src/displays.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-core/src/project/mod.rs]
depends: []
added: 2026-12-15
---
From reading the code, not seen happen: `placed_on_index` (displays.rs) looks for the display's name
(`\\.\DISPLAY2`) first and its place second. Windows may number its displays afresh when one is
plugged in, taken away or made by a program (an extra-screen driver, a remote desktop). The name
then belongs to another display, and the projector window opens there: the show is on the laptop, or
on a screen nobody can see.

What to do:
- Keep the monitor's own identity with the placement (the device path from EnumDisplayDevices, which
  names the model and the connection) beside the old fields: an optional field, no new schema. Match
  by it first; then the name **and** the size; then the place and the size.
- Two equal projectors: the same model on two connections differs in the path; when the path is not
  enough, take the one whose place fits, and say "Two displays look the same: check left and right".
- The identity is gone (another cable, another port): use the old ways, and say once "left opened on
  another connection than last time", with **Move it**.
- A virtual display is never offered as a free display in Rig, and never used by "One projector per
  display".
- The identity may hold a serial number: never in a log, a report, the phone or the lab.
- macOS and Linux keep matching by name and place.

Tests, with made-up lists: a display added in front that takes the old name; two equal projectors;
an old show without the field; a virtual display in the list.

Done when: all of those open the projector window on the projector.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-projector-opens-on-the-right-display.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-20, claude/lumap-todos-1f7576): lumap-todos: since continue-last-night a window waiting for an unplugged display is kept in open_outputs; placed_on also matches by desktop position alone, so a different screen plugged in at the same place would get the window. Require the same size or ask with a flash.

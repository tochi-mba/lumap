---
id: parts-of-the-day-cross-over
title: One part of the day fades into the next instead of cutting
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient.rs, crates/lumap-core/src/project/ambient_ops.rs, crates/lumap-core/src/ambient.rs]
depends: []
added: 2026-12-15
---
When a part of the day ends with nothing after it, the scene now fades to black (Look::light, Editor::ambient_drawn_hour). Between two parts that both have a piece the swap is still a cut, on the hour, in a dark room.

Wanted: the piece that goes and the piece that comes cross over the fade length. with_ambient_look can be given two hours and a share; the sounds already fade by themselves.

Done when: a test steps from Dusk to Evening and finds both pieces part way in, never more light than one of them at full, and the same for a rule that hides one piece.

## Added 2026-12-22 (todo review: as the code stands, UI/UX, done; read from the code, not run)

Check first: most of this seems to be built. `Project::day_part_crossing` in
`crates/lumap-core/src/project/ambient_ops.rs` returns the two hours and the share inside
the crossfade just before a boundary, `with_ambient_look` uses it, the length is
`part_cross_minutes` in `crates/lumap-core/src/project/ambient.rs`, and the Ambient settings
have the control "Day-part crossfade" (minutes, 0 swaps at once) in
`crates/lumap-app/src/editor/panels/steps/ambient_sections.rs`. `docs/ambient/day-parts.md`
speaks of it. What grep does not find is the test this to-do asks for (no test names
`day_part_crossing`; the tests that exist are for the sound's fade). So what is left is to
prove it and close this, or to find what is missing.

UI/UX, to check rather than build.
- Where: Ambient workspace, the settings with "Day-part crossfade". The name on the control
  and the name in the guide (`docs/ambient/day-parts.md` says "Crossfade parts") must be the
  same words.
- 0 means a cut on the hour; the hover says so. The default is a fade, since a cut in a dark
  room is the fault.
- The fade never makes the wall brighter than either piece at full: no flash on the hour.
- During a show ambient pieces are not on the wall, so nothing here touches a show.

Done looks like, as the to-do says: a test steps the editor's clock from Dusk to Evening and
finds both pieces part way in and never more light than one of them at full, and the same
with a rule that hides one piece; a UI test changes "Day-part crossfade" and finds the value
in the project. If both pass on the code as it is, delete this to-do in that change, with a
`CHANGELOG.md` line only if a person would notice something new.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-parts-of-the-day-cross-over.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, crew4-parts-of-the-day-cross-over): Written 2026-12-22, not built or run: see docs/plans/untested/parts-of-the-day-cross-over.md

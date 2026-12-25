---
id: parts-of-the-day-cross-over
title: A test in the app that Day-part crossfade reaches the project
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient_sections.rs, crates/lumap-app/src/editor/ui_tests/ambient_tests.rs]
depends: []
added: 2026-12-15
---

The crossfade between two parts of the day is built and tested on the wall through the editor's
tick, its clock and `scene_for` (`crates/lumap-session/src/state/ambient_tests.rs`, from
`dusk_crosses_into_evening_and_the_wall_is_never_brighter_than_one_of_them` on). What is left
is in lumap-app only.

Wanted: a UI test that changes "Day-part crossfade" (Ambient, Timing, style & daylight) and finds
the minutes in `project.ambient.part_cross_minutes`, and that 0 is kept.

UI/UX: nothing to build. The control's name and the guide's (`docs/ambient/day-parts.md`) are
the same words now, and the hover already says that 0 swaps at once.

Done when: that test passes, and fails when the control does not write the value.

## Docs & ADRs to update

- User documentation pages: none, `docs/ambient/day-parts.md` is up to date.
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: keep this list current.

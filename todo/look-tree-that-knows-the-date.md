---
id: look-tree-that-knows-the-date
title: New look: The tree that knows the date, a year in a minute and then today
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: A tree grows up the door, runs through a whole year in one minute, and stops at today.

The moment: It slows down, the leaves settle, and it looks exactly like the trees outside.

How it works: Trunk and branches rise from the real bottom edge and fork to fit the shape: tall
and narrow on a door, wide and low on a shelf back. Blossom, green, orange, bare, snow on the
twigs, then blossom again, each leaf with its own days for opening and falling. After the first
run it stays on today and lives there: a bud opens, a leaf lets go and lies along the bottom. With
music leaves shiver with the bass and a few let go on a beat. South of the equator the year is
turned half round, when the show knows its place.

Settings: day of the year (today, or held anywhere; default today, the dial); speed of the year
(0.5 to 4, default 1); light tint (default warm); Move with the music (on).

Built from: the hour part with `day_of_year` in `sun.rs`, `project.ambient.location`, a baked set
of branches, petals from `CherryDrift` in `seasonal.rs`, the restart part for the run through the
year.

Hard part: a bare tree in January must still be worth looking at. Frost glints on the twigs and
one robin do that. Branches thinner than two pixels of the drawing are left out, not drawn faint.

Done when: with the date held at 15 January, 20 April, 10 July and 25 October four renders are
told apart at a glance; the last day of December meets the first of January with no jump.

Cost: light to medium. Branches are baked; four hundred leaves of a few pixels each are drawn.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

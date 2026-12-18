---
id: look-midnight-over-the-shelf
title: New look: Midnight over the shelf, rockets that light the wall around them
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: Rockets go up from the top of the shelf and burst on the wall, and each one lights up the
wall around it.

The moment: It is five to twelve and you notice they are coming faster.

How it works: A spark climbs from the surface's bottom edge on a wobble, slows, and opens into one
of five shapes (ball, willow, ring, crackle, heart). Every burst throws a soft wash of its colour
over the wall that fades before the surface ends and dies away, as a real one lights a house. On
each hour it fires as many as the clock strikes. From eleven to midnight the gap between rockets
shortens every ten minutes, and at twelve there is a two minute finale. With music launches are
timed so the burst, not the launch, is on the beat. With none, one every eight seconds.

Settings: seconds between rockets (2 to 60, default 8, the dial); speed (0.5 to 1.5, default 1);
tint (default white, which keeps the mixed colours); Move with the music (on).

Built from: the hour part, sparks as in `hearth.rs`, `Canvas::around`, the beat count and beat
phase.

Hard part: a wall washing bright on every burst is a flash. Let the wash rise over 0.2 seconds,
hold it to a quarter of full light, and never start more than two a second.

Done when: with the clock held at 12:00 a test counts twelve launches, and never more than three
washes in any second, even in the finale; three renders of one burst.

Cost: light to medium. At most five bursts of eighty sparks at once.

Size: small. Wow: 4.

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

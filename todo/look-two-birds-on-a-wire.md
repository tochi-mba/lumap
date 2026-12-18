---
id: look-two-birds-on-a-wire
title: New look: Two birds on a wire, far apart at dusk and asleep on each other by midnight
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: A wire sags across the top of the panel with two small birds on it, far apart.

The moment: You look up half an hour later and they are sitting close, and one has fallen asleep
on the other.

How it works: The wire hangs between the surface's two top corners. The birds preen, look about
and look at each other. Over the set time one shuffles along, stops, and pretends to look at
something. At the end they touch, and the wire sags a little more in the middle. After that, one
fetches a twig. With music both bob, and the shyer one is always slightly late on the beat. With
none, only the evening passes.

Settings: how long it takes (2 to 120 minutes, default 30, the dial); tint (default warm
moonlight); speed of the small movements (0.5 to 2, default 1); Move with the music (on).

Built from: `off_line` for the wire, a bird of four soft shapes, the beat count, the restart part.

Hard part: everything is in the timing and the poses. Six poses for each bird, long pauses, and
never two things at once. Dark birds do not show on black: draw the lit rim and the pale breast,
not a silhouette.

Done when: a test shows the gap only ever closes until they touch, and both sets of feet stay on
the wire while it sags; renders at 0, 50 and 100 %.

Cost: light. One line and two birds.

Size: small. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

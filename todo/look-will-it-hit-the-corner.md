---
id: look-will-it-hit-the-corner
title: New look: Will it hit the corner?, a badge that bounces inside the door's real edges
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: A smiling badge bounces round inside the door's real edges, and nobody can stop watching
for the corner.

The moment: It goes exactly into the corner, and the whole room shouts.

How it works: The badge moves in straight lines and bounces off the surface's true edges, changing
colour each time. The path is chosen with whole numbers so it does hit a corner, dead on, once
every few minutes, with several near misses before it. When it hits, light runs out along both
real edges from that corner and confetti falls. Its face follows the action: it looks where it is
going and winces on a near miss. With music it blinks on the beat. With none it needs nothing.

Settings: minutes between corners (1 to 10, default 4, the dial); speed (0.5 to 2, default 1);
first colour (default signal green); Move with the music (off).

Built from: one shape drawn with `Canvas::around`, the border measure of `EdgeChase`, the petals
of `seasonal.rs` as confetti.

Hard part: the corner of the mapped surface must be the corner of the real door, so this shows up
a careless fit. Keep the badge a hair inside, and have the blurb say to line the corners up first.

Done when: a test shows the badge touches a corner to within half a pixel at the set time for
square, tall and wide shapes, and never leaves the surface.

Cost: next to nothing. One badge.

Size: small. Wow: 4.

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

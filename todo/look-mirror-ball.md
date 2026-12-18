---
id: look-mirror-ball
title: New look: Mirror ball, the lamp turns and its spots sweep over every wall and door
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The lamp becomes a turning mirror ball, and its spots sweep over every wall and door.

The moment: You cannot tell it from a real one, because a real one is also just spots of light on
a wall.

How it works: Two looks that share one clock. *Mirror ball* draws the tiled ball, for anything
round. *Mirror ball spots* draws what it throws: each small mirror sends one spot, and the sums
for where it lands and how it stretches are the true ones, so spots race and grow towards the ends
of the wall. If the ball is on a surface, the spots fan out from where it sits in the projector's
picture. With music the colour steps every fourth beat and spots flare on the beat. With none they
turn slowly in warm white.

Settings: spots (40 to 200, default 110, the dial); turning speed (0.2 to 3, default 1); tint
(default warm white); Move with the music (on).

Built from: `Canvas::around`, `configure_project` to find the ball's surface, the turning of
`KineticColumn` in `illusions.rs`, the beat count.

Hard part: both looks must turn together or the trick fails, so the spots take their speed from
the ball's source when there is one. A spot must dim as it stretches, or the far end glares.

Done when: a test shows a spot leaves one side and returns after one full turn with no jump; a
side by side with a film of a real ball fools somebody.

Cost: light. A hundred and ten soft ovals.

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

---
id: look-the-door-is-a-loudspeaker
title: New look: The door is a loudspeaker, its cones move with the bass
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The door turns into a stack of speakers, and the cones move with the bass.

The moment: Someone puts a hand flat on the door to feel it thump.

How it works: The shape picks the cabinet: three cones down a door, two side by side on a wide
front, one on a square. Nothing is lit but cones, rings and screws. A cone going in and out is
only its shading shifting, a small depth that holds from every seat. The big cone follows the bass
and the beat, small ones shiver with the level. Two paper ribbons tied to the grille blow out on
each thump. In silence the cones rest, one lamp glows, and every few minutes a cone gives one
small jump, as if somebody plugged something in.

Settings: how far the cones move (0 to 1, default 0.6, the dial); cone tint (default warm grey and
copper); speed of the ribbons (0.5 to 2, default 1); Move with the music (on).

Built from: `AudioPulse::bass` and `beat_hit`, `set_shown_aspect`, baked rings.

Hard part: the shading must move, not the brightness, or it is a flashing disc. The total light of
a cone stays the same through a thump.

Done when: a test shows a cone's mean light changes under 5 % between rest and full push while its
rings move; renders of the three cabinets.

Cost: light to medium. A distance and one table lookup inside the cones, about half the surface.

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-look-the-door-is-a-loudspeaker.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

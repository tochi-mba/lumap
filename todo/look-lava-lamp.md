---
id: look-lava-lamp
title: New look: Lava lamp, the lamp or the whole door
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The lamp, or the whole door, is a lava lamp.

The moment: Two blobs stretch, touch and become one, and the room goes quiet watching it.

How it works: Seven soft blobs warm at the bottom, stretch, rise, cool and sink, joining and
parting on the way, with a pool below and a cap above. They glow hottest at the bottom and darken
as they climb. A tall shape gets slow columns; a round one gets two lazy blobs. With music the wax
swells with the bass and glows on the beat, never faster. With none it is what it always was.

Settings: how much wax (0 to 1, default 0.5, the dial); speed (0.2 to 2, default 0.6); wax tint
(default orange to pink); Move with the music (off).

Built from: `cover` in `canvas.rs` for the edge where blobs join, `blackbody` as the idea for hot
and cool.

Hard part: the water between the blobs is not black in a real lamp, and here it must be. Give each
blob a soft halo that dies inside the surface, so it reads as lit liquid without a lit rectangle.

Done when: a test shows the wax's total area stays within 10 % over ten minutes and never touches
the sides; renders on a round and a tall shape.

Cost: medium. Seven distances per pixel. If many are up, draw it at half size, since it has no
fine edges.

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

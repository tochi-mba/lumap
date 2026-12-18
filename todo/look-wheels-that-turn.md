---
id: look-wheels-that-turn
title: New look: Wheels that turn when you look away
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: A panel of still wheels that all slowly turn, except the one you are looking at.

The moment: You say "it's a video", someone holds a phone to the wall, and nothing in it is
moving.

How it works: Rings of four steps (black, dark grey, white, light grey) in that order make the
edge of your sight see rotation; neighbouring rings run opposite ways. The shape picks how many
wheels: six down a door, two on a box. The picture is truly still. Only its contrast fades slowly
out and back each minute, which makes the effect fresh. Music does not touch it.

Settings: wheel size (8 to 40 cm on a door, default 20, the dial); tint of the light steps
(default warm, turning blue every other ring); minutes between fades (1 to 5, default 1, through
speed).

Built from: the recipe in `any-angle.md` 2.1, `generator/illusions.rs`. Give it its own
`native_size` of 512, since it is drawn once.

Hard part: the steps must land as four clearly different greys on a real wall. Choose them in
light, not in byte values, and check with a photo that the order survives.

Done when: a test reads the four levels back in order round a ring; two frames a second apart are
the same bytes while the contrast holds.

Cost: next to nothing. One drawing, then a held frame, as speed 0 does in
`GeneratorSource::frame`.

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

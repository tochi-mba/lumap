---
id: screens-film-lights-the-room
title: Idea: the film on the wall lights the rest of the room in its own colours
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/room_light.rs, crates/lumap-core/src/project/source_def.rs, crates/lumap-app/src/editor/panels/steps/room.rs]
depends: []
added: 2026-12-15
---

An idea, not asked for. On a film night the picture is on one surface and everything round it is
dark, though the projector reaches it.

What: a look, *Light from the film*: the edges of a chosen screen or film become a soft glow on the
surfaces round it, as lamps behind some televisions do. One slider, *How much*, starting low, with a
top brightness so that the film keeps its blacks. The room lamp (docs/ambient/room-lamp.md) may take
the same colour.

How: read the newest picture's edge strips at a tiny size (16 x 9), smooth over about half a second,
at most three changes of brightness a second (flashing can trigger seizures), and draw a wide soft
field from the film's place. It works on lumap's own films at once and on captured windows when they
exist.

Edges:
- Covered screen or blackout: the glow goes too, or it would tell what is hidden.
- Black bars: skip rows that stay black for five seconds.
- A protected film arrives black: no glow, and the panel says why.
- No light on the film's own surface: the glow is cut by its outline.

Done when: a made-up film with a red left and a blue right side lights its two neighbours so in a
golden test, and the owner likes it on the wall.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-lamp.md` -- already named in task; update behavior and examples to match final code.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-film-lights-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

---
id: room-the-draught
title: New room effect: The draught, streamers on every shelf swing when somebody walks past
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/widget/weather.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [media-photos-on-a-line]
added: 2026-12-15
---

Shares the rope that Photos on a line builds.

Pitch: Long paper streamers hang from every real shelf and door frame, and when somebody walks
past they swing a moment later, as they would.

The moment: You feel for the draught.

How it works: 6 to 14 streamers hang from each ledge. The air is a slow breeze plus gusts. A
person moving sends a gust outward from where they are, and air takes a second or two to arrive,
so the camera's 1.5 s is part of the physics. Several people stir it from several sides. Music:
the loudness of the bar is a breeze. No camera: gusts come by themselves. No scan: they hang from
the mapped surfaces' top edges. The weather widget already asks a free service for the sky; the
wind speed could come with it, so the streamers move with the wind outside.

Settings: What hangs (streamers, bead curtain, washing line, or grass growing up instead); length
(20 to 120 px, default 70); breeze (0 to 1, default 0.3); wind from outside (off).

Built from: the rope solver of The outlines fall off, the leaning ledges, people's shadows, and
`crates/lumap-sources/src/widget/weather.rs` for the wind.

Hard part: Motion measured over the whole picture sees the streamers themselves and would blow for
ever. Use people's shadows, or only the camera pixels that the projector does not light.

Done when: With the streamers themselves as the only movement in front of a fake camera the air
dies down within 10 s, and a person passing left to right swings the left ones first (tests).

Size: small (after the rope solver). Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-the-draught.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

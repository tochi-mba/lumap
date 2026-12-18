---
id: light-soft-box
title: Light: Soft Box, the wall is a big soft lamp for calls and photos
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/room_light.rs, crates/lumap-core/src/levels.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: scenery you can use. Goes on: one surface or the whole projector.

Pitch: The wall in front of you becomes a large soft lamp that makes your face look good on a call
or in a photo.

The moment: Look at the photo closely and there is a little window reflected in each eye.

How it works: A big soft-edged patch of white, with a shape that shows as the sparkle in the eyes:
a window, a ring or a heart. You face the wall and the light comes back off it, so nobody looks
into the projector. It matches the colour of your real lamps, read from the scan's photo with the
projector dark, so the face does not look blue against an orange room. One side can be brighter,
as a photographer would set it. A button gives a three-second closing ring for a timed photo. No
scan: you set the warmth yourself.

Settings: `Warmth` (match the room, or 2700 to 6500 K, default match); `Level` (10 to 100 %,
default 60); `Brighter side` (left / even / right, default slightly left); `Shape` (window / ring
/ heart, default window).

Built from: the `Solid` source with the new soft edge; `ScanData::photo` and `black`;
`crates/lumap-sources/src/room_light.rs`; the levels work in `crates/lumap-core/src/levels.rs`, so
a white door does not glare beside a darker wall.

Hard part: A person who faces the projector is dazzled. The tile shows a one-line picture of where
to sit, and with a camera on, light that would fall on a person is taken out.

Done when: the render's edge falls to black with no step over 2 %, warmth values match a table of
known lamp colours, and before and after photos on the rig show the difference.

Size: small. Wow: 3.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-soft-box.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

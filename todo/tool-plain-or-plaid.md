---
id: tool-plain-or-plaid
title: Set-up tool: Plain or Plaid, shows when the projector is resizing the picture
status: open
priority: 2
area: library
files: [crates/lumap-core/src/project/output.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: the whole projector.

Pitch: A field that should be perfectly plain; if it turns into tartan, your projector is
squashing the picture and spoiling every fine line.

The moment: You turn off the projector's own keystone and the plaid vanishes from the whole wall
at once.

How it works: The field is made of lines one pixel wide, black and white, so it sends out half of
full light. Any resizing on the way mixes neighbours into greys, and those greys send out far less
light, so bands appear that can be seen from across the room, even out of focus. I tried it in
numbers: an honest picture is an even 50 %; one resized by one per cent shows bands from 23 to 40
%; one squeezed to 1280 wide is an even 29 %. So there are two things to read. Stripes or plaid:
something is stretching it slightly (keystone, zoom, overscan, or a window that does not fill the
display). Plain but darker than the solid patch beside it: the projector has fewer pixels than it
claims. Each comes with what to change. The second use: slide the solid patch until it matches the
field, and that gives the gamma correction for this projector, saved.

Settings: `Patch level` (0 to 100 %, saved as gamma); `Lines` (both ways / across / down, default
both ways).

Built from: `paint_pattern`, which draws unscaled; `ColorAdjust::gamma` in
`crates/lumap-core/src/project/output.rs`; the window size check in
`crates/lumap-app/src/editor/outputs.rs`, which this would also prove from the wall.

Hard part: People will read plaid as a fault in lumap. The words on the wall come first, large:
"Plain is good. See checks? Turn off keystone on the projector." From normal distance the lines
are too fine to bother the eyes, but the bands may not be, so it comes down by itself after two
minutes.

Done when: a test resizes the field to 1900, 1366 and 1280 px and the light of each band matches
the numbers above; on the rig, keystone on and off are told apart in a phone photo.

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-plain-or-plaid.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

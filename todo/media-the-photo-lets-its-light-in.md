---
id: media-the-photo-lets-its-light-in
title: Project Media: The photo lets its light in, a door panel becomes the window in your holiday photo
status: open
priority: 3
area: library
files: [crates/lumap-core/src/sun.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life, look-window-light]
added: 2026-12-15
---

Pitch: Your holiday photo fills a door panel like a window, and its sunshine falls on the real
shelf beside it.

The moment: You follow the patch of light on the shelf back to the sun in your own photo.

How it works: The photo is split into far, middle and near, which drift very slightly. The
brightest part of its sky sets the colour and side of the sun, and a window-shaped patch of that
light lies across the wall and bends over what stands off it. It follows the clock: long and amber
in the evening, dark with a few lit stars at night. The second thing you notice: a bird crosses
the sky in the photo, and a moment later its shadow crosses the patch on your shelf. No scan: the
patch lies flat beside the surface. No people or music needed. Kept: the split photo, with the
show, until the piece is removed.

Settings: Light into the room 0 to 100 % (60); Follow the clock (on); Drift 0 to 3 % (1); Window
bars: none, one, four panes (four).

Built from: `RoomFields` (`relief_grad`, `edge_dt`), `crates/lumap-core/src/sun.rs`, the surface's
own outline, `installer/fetch-models.ps1` if a depth model is added.

Hard part: The split. Ship first with a simple one by height (sky, middle, ground), which suits
most landscapes. A small depth model could come later; its licence, its size and whether lumap's
model runner can run it are all unchecked. Keep the drift small, because depth only looks right
from one seat and the patch of light looks right from all of them.

Done when: a render of three landscapes shows no torn edges at 3 % drift; the patch moves and
warms with the hour in a test.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-the-photo-lets-its-light-in.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

---
id: screens-a-piece-of-one
title: Idea: cut a piece out of a screen and put it elsewhere, such as a game's map on the cupboard
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-core/src/project/mod.rs]
depends: [screens-card-for-several]
added: 2026-12-15
---

An idea, not asked for. The game is on the wall and its map sits in a corner, too small to read. Or
only the steps of a recipe page belong over the worktop, not the adverts.

What: on a screen's small picture, **Cut out a piece**: draw a box, name it ("Map"), choose the
surface; it is outlined before the press. Both surfaces read one capture; the piece is an ordinary
surface crop (`set_crop`).

Edges:
- The window changes its shape: the box is kept in parts of the window, and the card says "The
  window changed: check the piece".
- The piece is enlarged: capture at the size the larger of the two needs, and say when it is coarser
  than its surface.
- Covering a screen covers its pieces. Taking the big one off asks: **Both** or **Only this**.

Done when: one fake window feeds two surfaces with two crops from one capture, and covering hides
both.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- Screens on surfaces: the picker `crates/lumap-app/src/editor/panels/steps/screens_picker.rs` (the tile hint is "Show a window or display live on a surface"; *Take off* is there), the capture backend `crates/lumap-sources/src/live_input/screens/` (`win.rs` uses ffmpeg `gfxcapture`), go-live's *Cover* row in `crates/lumap-session/src/state/live_checks.rs`.
- The crop: `Editor::set_crop` in `crates/lumap-session/src/state/editor_ops.rs`.
- "Cut out a piece": not found by grep; it is new. The plan is `docs/plans/screens-on-surfaces.md`; the guide `docs/design/screens.md`.

## UI/UX

- Where: on the screen's small picture in the picker (and on the Screens card once screens-card-for-several exists), a button *Cut out a piece*. Drag a box on the small picture; the box has handles and can also be set by four number fields (left, top, width, height in per cent) for the keyboard and for an expert. Name field "What is this piece?" (for example "Map"). Then *Put it on...* with the surfaces by name; the target surface is outlined on the canvas before the press.
- Messages, each with a next step: "The window changed: check the piece" with *Show me*; "This piece is enlarged 3 times: it will look coarse. Make the window larger or the surface smaller."; removing the big one: "Take off the whole screen, or only this?" *Both* / *Only this* / *Cancel* (Esc).
- One undo step per piece made, moved or removed.
- A piece is covered whenever its screen is: there is no way to cover one and show the other, so a private window cannot leak through a piece. Blackout hides both. Nothing of the picker is drawn on the projector.
- Accessible names: the box ("Piece of Chrome: Map"), each handle, each field; no state by colour alone (the outline also has a label).
- Phone remote: nothing new; *Cover* there, if it exists, covers pieces too.
- Guide: `docs/design/screens.md`. `docs/terms.json`: "piece". CHANGELOG under Added.

## Done looks like

The fake-window test in the task, plus a UI test (egui_kittest) that makes a piece with the number fields, puts it on a surface, reads the crop back from the project, covers the screen and finds both surfaces covered, and undoes it in one step.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-a-piece-of-one.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

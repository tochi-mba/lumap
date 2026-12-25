---
id: focus-you-can-see-and-menus-without-a-mouse
title: Keyboard: focus shows on bright and danger buttons, and nothing needs a right-click or a drag
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/theme/primitives.rs, crates/lumap-app/src/theme/switches.rs, crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/panels/steps/storyboard.rs, crates/lumap-app/src/editor/panels/steps/cue_menu.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. primary_button, danger_button and pills override fill and stroke (theme/primitives.rs 89-90, 126-127), so a focused 'Delete for good' looks unfocused. Cue reordering is a 10 pt drag grip or a right-click menu (steps/storyboard.rs 626, steps/show.rs 316); about a dozen other menus are right-click only (theme::more is used in three places); the canvas has no accessible name (editor/canvas.rs 426). Control borders (LINE) are 1.36:1 against the panel; eighteen painted labels are 9 to 10.5 pt. Done: a focus ring on every branded widget; every context menu also opens from a 'more' button and the menu key; Alt+Up/Down move a cue; the canvas is named; borders reach 3:1; no text under 12 pt.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): `primary_button` and `danger_button` in
`crates/lumap-app/src/theme/primitives.rs`; `more(ui, what, menu)` in
`crates/lumap-app/src/theme/switches.rs`; `LINE` in `theme.rs`; "Move up" and "Move down"
(`MOVE_UP`, `MOVE_DOWN`) in `crates/lumap-app/src/editor/panels/steps/cue_menu.rs`; the canvas in `crates/lumap-app/src/editor/canvas.rs`
(no `widget_info` found by grep there); accessibility tests in `crates/lumap-app/src/editor/ui_tests/a11y_tests.rs`
and `every_control_tests.rs`.

UI/UX (this task is one):
- A focused button looks focused whatever its colour: a 2 px ring in the text colour with a
  gap, the same on plain, primary, danger and pill widgets. Never signalled by colour change
  alone.
- Everything a right-click offers is also behind a small "More" button (`theme::more`, with
  the accessible name "More for <thing>") and opens with the menu key and Shift+F10 when the
  thing has the focus.
- A cue moves with Alt+Up and Alt+Down; the status line says "Moved Cue 3 up", and it is one
  undo step. The drag grip stays for the mouse.
- The canvas has the accessible name "Canvas" and a description that says how to use it
  without a mouse ("Tab moves between handles. Arrows move the selected one.").
- Borders of controls reach 3 to 1 against the panel; no text is under 12 pt.
- Changing `LINE` changes every screenshot: rerun the ignored `render_doc_screenshots` test
  and commit the pictures. New keys go in the shortcut list the guide is made from.
  `CHANGELOG.md` line.

Done looks like, added: a UI test tabs to "Delete for good" (or any danger button) and
compares its picture focused and unfocused; a test walks every place with a context menu and
finds a "More" button with the same items; a test presses Alt+Down on a cue and reads the
order; a contrast test for `LINE` and the smallest text size (beside `theme/tests.rs`).

Split when taken:
1. The focus ring on the branded widgets.
2. "More" buttons and the menu key for every context menu; Alt+Up/Down for cues; the canvas
   named.
3. Border contrast and the 12 pt floor, with the pictures redone.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

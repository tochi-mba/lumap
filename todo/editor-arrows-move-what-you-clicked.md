---
id: editor-arrows-move-what-you-clicked
title: Editor: arrow keys move the surface you just clicked; new and duplicated ones do not hide the old
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/handles.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-core/src/project/mod.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Arrow keys do nothing after clicking a surface until a handle is clicked or Tab is pressed (handles.rs 526, 643). '+ surface' makes a full-frame surface exactly over the last (objects.rs 184) and Duplicate lands exactly on the original (lumap-core project/mod.rs 569). There is no Ctrl+C / Ctrl+V for surfaces. Names are ids and Escape applies a rename; no rename or thumbnail in the tree; zoom and pan have no visible controls or clamp; undo labels are parameter addresses. Done: arrows nudge the selected surface (Shift 10x, Alt 0.1x); a new or duplicated surface is offset and selected; Ctrl+C/V/D work on surfaces; Escape cancels a rename; undo says what it undoes in words; zoom has + / - / fit.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep; the line numbers above have moved): arrow keys are read in
`crates/lumap-app/src/editor/handles.rs` (`key_pressed(egui::Key::ArrowLeft)` and its neighbours);
`add_surface` and `duplicate_surface` are in `crates/lumap-session/src/state/objects.rs`, and the copy itself in
`Project::duplicate_surface`, `crates/lumap-core/src/project/mod.rs`; keys are in
`crates/lumap-app/src/editor/shortcuts.rs`; the tree is `crates/lumap-app/src/editor/panels/steps/outliner.rs`; selection is
`crates/lumap-session/src/state/selection.rs`.

UI/UX:
- Click a surface, press an arrow: it moves by one projector pixel. Shift is 10, Alt is 0.1.
  The status line says once "Arrows move it. Shift for bigger steps, Alt for finer."
- A new or duplicated surface lands 24 px down and right of the one it would cover, is
  selected, and the status line says "Added Surface 3. Ctrl+Z takes it back."
- Ctrl+C, Ctrl+V and Ctrl+D act on the selected surfaces when no text field has the focus;
  in a text field they keep their usual meaning. Paste with nothing copied says "Nothing to
  paste yet. Select a surface and press Ctrl+C first."
- Rename: double-click the name in the tree or press F2; Enter keeps it, Escape leaves the old
  name. An empty name is refused with words.
- Zoom has three small buttons at the canvas corner named "Zoom in", "Zoom out" and "Fit"
  (keys +, - and 0), and cannot be zoomed or panned so far that nothing is in view.
- The undo and redo menu lines say what they do: "Undo: move Left wall".
UI/UX rules for the editor tasks: every new control has an accessible name, a hover line in plain words and a key where it fits; a refused action says why in the status line with the next step; every edit is one undo step whose label is words ("Move Left wall"), not an address; nothing here changes what is on the projector during a show beyond the edit itself. New keys go in the shortcut list the guide page is made from (`docs/reference/shortcuts.md` is generated) and in `docs/design/canvas.md`; a `CHANGELOG.md` line each.

Done looks like, added: UI tests in `crates/lumap-app/src/editor/ui_tests/canvas_tests.rs` and `shortcut_tests.rs`
click a surface on the canvas and press an arrow (the surface's corners moved by one pixel),
add and duplicate (two surfaces at different places, the new one selected), copy and paste,
cancel a rename with Escape, and read the Undo line.

Split when taken:
1. Arrows nudge the clicked surface; new and duplicated surfaces are offset and selected.
2. Ctrl+C / Ctrl+V / Ctrl+D for surfaces.
3. Rename in the tree with Escape to cancel; names apart from ids.
4. Undo labels in words.
5. Zoom buttons, fit and the clamp.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

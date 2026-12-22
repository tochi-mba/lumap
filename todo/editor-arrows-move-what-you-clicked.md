---
id: editor-arrows-move-what-you-clicked
title: Editor: copy and paste keys, rename in the tree, undo in words and zoom buttons
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/handles.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-core/src/project/mod.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. There is no Ctrl+C / Ctrl+V for surfaces (the canvas menu has *Copy surface* and *Paste surface here*). Names are ids and Escape applies a rename; no rename or thumbnail in the tree; zoom and pan have no visible controls or clamp; some undo labels are parameter addresses. Done: Ctrl+C/V/D work on surfaces; Escape cancels a rename; undo says what it undoes in words; zoom has + / - / fit.

Part 1 (the arrows move the clicked surface, a new or duplicated one lands beside the old) is written, not built or run: docs/plans/untested/editor-arrows-move-what-you-clicked.md.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep; the line numbers above have moved): arrow keys are read in
`crates/lumap-app/src/editor/handles.rs` (`key_pressed(egui::Key::ArrowLeft)` and its neighbours);
`add_surface` and `duplicate_surface` are in `crates/lumap-session/src/state/objects.rs`, and the copy itself in
`Project::duplicate_surface`, `crates/lumap-core/src/project/mod.rs`; keys are in
`crates/lumap-app/src/editor/shortcuts.rs`; the tree is `crates/lumap-app/src/editor/panels/steps/outliner.rs`; selection is
`crates/lumap-session/src/state/selection.rs`.

UI/UX:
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
copy and paste, cancel a rename with Escape, and read the Undo line.

Split when taken:
1. Ctrl+C / Ctrl+V for surfaces (Ctrl+D works). The keys are read in `shortcuts.rs`, `paste_keys` and
   `paste` (Ctrl+V takes files and pictures today); the copied surface is `canvas.menu.clipboard`.
2. Rename in the tree with Escape to cancel; names apart from ids.
3. Undo labels in words.
4. Zoom buttons, fit and the clamp.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-ac174c3fc209e569f): Written 2026-12-22, not built or run: see docs/plans/untested/editor-arrows-move-what-you-clicked.md

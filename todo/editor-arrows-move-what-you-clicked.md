---
id: editor-arrows-move-what-you-clicked
title: Editor: a surface has a name apart from its id; Paste surface here takes every copied one
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/handles.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-core/src/project/mod.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-22
---
Arrow keys on the clicked surface, the 24 px offset, Ctrl+C / Ctrl+V / Ctrl+D, renaming in the
list with F2 or a double-click, the zoom buttons and limit, and Undo in words are written
(2026-12-22) but not built or run: see `docs/plans/untested/editor-arrows-move-what-you-clicked.md`.
Check those first.

Left to write:

1. **Names apart from ids.** A surface's name is still its id (`left-wall`, letters, digits, `-`
   and `_`), so the status line says "Added surface-3" and Undo says "move left-wall", not
   "Left wall". It needs an optional `name` on `Surface` (`crates/lumap-core/src/project/mod.rs`,
   a serde default, no schema bump), shown in the list, the inspector, the status lines and the undo
   labels, while addresses, cues and rules keep the id.
2. **Paste surface here** in the canvas menu (`crates/lumap-app/src/editor/canvas_menu.rs`) pastes
   only the first of several surfaces copied with Ctrl+C (`MenuState::copied_with` holds the rest).
3. **A small picture of the content** on each row of the list
   (`crates/lumap-app/src/editor/panels/steps/outliner.rs`), as the audit of 2026-12-22 asked.
4. **F2 in a narrow window**: with room for one side panel the list is not shown while a surface
   is selected, so F2 opens a field nobody sees (`rename_key` in
   `crates/lumap-app/src/editor/surface_keys.rs`).
5. **Arrows in the projector's own window** (*Edit on the wall*): `arrows_move` is set only for the
   editor's canvas (`crates/lumap-app/src/editor/frame.rs`), not for the windows drawn by
   `crates/lumap-app/src/editor/outputs.rs`. A window embedded in the editor must not move twice.

Done looks like: UI tests that name a surface "Left wall" and read it in the list, the status line
and the Undo line while `/surface/left-wall/opacity` still works, and that paste two copied
surfaces from the canvas menu.

## Docs & ADRs to update

- `docs/design/canvas.md`, `docs/design/align-lock-order.md` and `docs/reference/shortcuts.md` are
  written for what exists; add the name apart from the id. An ADR is not expected.

Note (2026-12-22, worktree-agent-a5cf9941b20a54db7): Written 2026-12-22, not built or run: see docs/plans/untested/editor-arrows-move-what-you-clicked.md

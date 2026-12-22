---
id: editor-delete-removes-only-what-is-shown
title: Editor: Delete removes what is shown as selected, and asks before a projector
status: open
priority: 1
area: ui
files: [crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-session/src/state/selection.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/handles.rs, crates/lumap-app/src/editor/panels/confirm_delete.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Escape clears the main selection but not the Shift/Ctrl-added surfaces (lumap-session state/session.rs 522 'self.selection = Selection::None'), so a later Delete removes them. With a cut-out selected and other surfaces Ctrl-selected, Delete removes the surfaces and keeps the cut-out (handles.rs 512, objects.rs 361). Backspace deletes too (shortcuts.rs 630-631); the same one-press path runs from six buttons; a deleted projector's window is not reopened by Undo; a surface delete writes no status line. Delete on a point of a three-point cut-out deletes the whole cut-out (selection.rs 424, shortcuts.rs 474). Done: Escape clears everything selected; Delete acts on exactly what is drawn as selected; a projector asks first and Undo brings its window back; every delete says what went and that Ctrl+Z brings it back; Backspace does not delete; a triangle refuses to lose a point with words.

Added 2026-12-22 (to-do review).

Where it lives (seen by grep; line numbers have moved): `self.selection = Selection::None` in
`crates/lumap-session/src/state/session.rs` clears only the main selection; the added ones are `extra_selected`
(`crates/lumap-session/src/state/selection.rs`, `SelectionSet`); `delete_selection` is in `crates/lumap-session/src/state/objects.rs`;
Backspace is consumed as delete in `crates/lumap-app/src/editor/shortcuts.rs`
(`consume_key(Modifiers::NONE, Key::Backspace)`); the confirm sheet is
`crates/lumap-app/src/editor/panels/confirm_delete.rs`.

UI/UX:
- What is drawn as selected is what Delete removes, and nothing else. Escape leaves nothing
  selected.
- Deleting a surface, a cut-out or a pin does not ask; the status line says what went and how
  to get it back: "Deleted Left wall and 2 more. Ctrl+Z brings them back."
- Deleting a projector asks, because its window closes and its surfaces go with it: "Delete
  Projector 2? Its 3 surfaces go too. Ctrl+Z brings it back." Buttons "Delete projector"
  (danger) and "Keep it" (the default, and what Escape does). Undo reopens its window on the
  same display.
- Backspace no longer deletes. Delete does; on a Mac keyboard without Delete the menu item and
  Fn+Backspace do (say so in the shortcut list).
- A cut-out with three points refuses to lose one: "A cut-out needs three points. To remove
  the whole cut-out, select it and press Delete."
- During a show Delete on a projector is refused: "Not during a show. Leave show mode first."
UI/UX rules for the editor tasks: every new control has an accessible name, a hover line in plain words and a key where it fits; a refused action says why in the status line with the next step; every edit is one undo step whose label is words ("Move Left wall"), not an address; nothing here changes what is on the projector during a show beyond the edit itself. New keys go in the shortcut list the guide page is made from (`docs/reference/shortcuts.md` is generated) and in `docs/design/canvas.md`; a `CHANGELOG.md` line each.

Done looks like, added: UI tests (`crates/lumap-app/src/editor/ui_tests/canvas_tests.rs`, `context_menu_tests.rs`)
Shift-click two surfaces, press Escape then Delete and find all surfaces still there; select
a cut-out with surfaces Ctrl-selected and find Delete acting on what is drawn; press
Backspace and find nothing gone; delete a projector through the sheet and undo it (the output
and its window state are back); each of the six delete buttons goes through the same session
function, shown by a test per button.

Size: one change (priority 1: it loses people's work).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead, 2026-12-22: keep Backspace as Delete (a Mac keyboard has no Delete key). The cure is that Delete and Backspace act only on what is drawn as selected and that a projector asks first, not taking the key away. Ignore 'Backspace does not delete' above.

Note (2026-12-22, worktree-agent-a5cf9941b20a54db7): Written 2026-12-22, not built or run: see docs/plans/untested/editor-delete-removes-only-what-is-shown.md

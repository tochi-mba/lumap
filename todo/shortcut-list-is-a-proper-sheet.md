---
id: shortcut-list-is-a-proper-sheet
title: Keyboard shortcuts opens in the middle, fits the window and lines up
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/ui_tests/shortcut_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Help, Show keyboard shortcuts (or ?). At 1400 x 860 and 1280 x 720 the list opens in the top left corner over the top bar, with nothing dimmed behind it; every other dialog of the app is centred on a dimmed window. At 1280 x 720 it is 940 points wide with all its words in the left half. At 911 x 512 it is wider than the window and both its edges are cut off. The second column starts at a different place in each group, because "Ctrl+Shift+S" is wider than "I".

Where it lives (read). `panels/dialogs.rs`, `if state.help`: an `egui::Window` with no anchor and `default_width(... 300 to 520)`, a scroll area with `auto_shrink([false, false])`, which takes any width it can get, and one `Grid` per group.

What is wanted. The same `egui::Modal` with `theme::modal_frame()` the dialogs beside it use, at most 520 points wide and never wider than the window less 48. One width for the key column in all groups (measure the widest keycap once). Escape and a click outside close it, as they do for the other sheets; what live keys do while it is open belongs to `blackout-always-works`.

UI/UX: the group for the workspace a person is in comes first. "Close" stays in view under the scrolling list. The "Ctrl+K" line says "Find anything" in the words of the palette.

Done looks like: a UI test opens the list at the three sizes and finds it inside the window and centred; the text column of every group has the same left edge; Escape closes it.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/reference/shortcuts.md` is generated and stays as it is; `docs/get-started/window.md` if it says where the list opens.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

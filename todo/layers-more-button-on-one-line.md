---
id: layers-more-button-on-one-line
title: Layers: the ... button shows three dots in a row, inside its row
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/outliner.rs, crates/lumap-app/src/theme/switches.rs, crates/lumap-app/src/editor/ui_tests/map_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Design, Surfaces, one surface selected, at all three sizes: the "..." button of the row in hand has its three dots stacked one under another. The button is about 56 points high on a 24 point row, so it hangs over the row below and hides that row's end.

Where it lives (read). `surface_more` in `steps/outliner.rs` gives the button a rectangle 24 points wide (`more_rect`) and calls `theme::more` (`theme/switches.rs`), which is `ui.menu_button("...", menu)` with the usual 10 point padding on each side. Four points are left for the text, so it wraps by letter.

What is wanted. `theme::more` draws one 24 x 24 button with the dots in a row, whatever width it is given: an icon painted like the eye and the lock beside it, or no-wrap text with no side padding. Its other callers (the library tiles, the cards) must look the same as now.

UI/UX: the button keeps its accessible name "More for <surface>" and its menu. It lines up with the eye and the lock in height and centre.

Done looks like: a UI test with two surfaces selects the first and checks that "More for <surface>" is at most 24 points high, lies inside its own row, and does not touch the second row; it opens the menu by a click. The same check for a library tile's button.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/design/surfaces.md` if its picture shows the row.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

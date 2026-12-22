---
id: on-now-ring-stays-in-the-library
title: Library: the ring round the tile that is on now stays inside the list
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/library_menu.rs, crates/lumap-app/src/editor/ui_tests/library_menu_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Design, Library, with a look on the surface. The tile that is on has a bright ring. When the list is scrolled so that the tile is out of sight or half out, the ring is still drawn in full, over whatever is there: across the top bar round the word "Ambient" (1400 x 860), over the status bar together with its "on now" mark (1280 x 720), and over a dialog that is open. It looks as if a workspace tab were selected.

Where it lives (read). `LibraryMenu::attach` in `steps/library_menu.rs` paints with `r.ctx.layer_painter(r.layer_id)`, which has no clip rectangle, and the `rect_stroke` comes before the `ui.is_rect_visible` check. The mark under it is inside that check but has no clip either.

What is wanted. Paint the ring and the mark with the painter of the scroll area (`ui.painter()`, or `with_clip_rect(ui.clip_rect())`), and draw neither when the tile is not visible.

UI/UX: a tile half in view shows half a ring, cut where the list ends. Nothing else changes.

Done looks like: a UI test puts on a look, scrolls the Library until the tile is above the list, and checks that no painted shape in the Signal colour from the tile reaches outside the list's rectangle (or compares the picture of the top bar with and without the look on). The same at the bottom edge with the tile half in view.

Size: one change.

## Docs & ADRs to update

- User documentation pages: N/A (nothing to describe).
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

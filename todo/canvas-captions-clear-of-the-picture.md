---
id: canvas-captions-clear-of-the-picture
title: Canvas: captions and floating buttons never cover a corner or the status bar
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/panels/steps/map_actions.rs, crates/lumap-app/src/editor/ui_tests/canvas_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Design at 911 x 512 with a surface selected: the caption "Projector picture - left 1920x1080 100%" is written across the picture and through the number of corner 1; the floating bar with Lock, Duplicate and More lies over the status bar and hides the start of its text. In Perform at 1280 x 720 the caption runs along the surface's top edge. In Perform at 911 x 512 the line between the left panel and the canvas is drawn on down through the status bar.

Where it lives (read). `show` in `editor/canvas.rs` writes `header_text` at `avail.min + (6, 4)` with no ground, whether the picture is there or not. `action_bar` in `steps/map_actions.rs` puts its bar under the surface and holds it inside `ctx.content_rect()`, the whole window, not the canvas (`canvas.last_rect` is known there).

What is wanted.
- The caption gets a small dark ground, as the "locked" mark in the same function has, and moves to the top right when corner 1 is under it. Or keep a 20 point strip for it above the picture: choose the one that costs less height at 911 x 512.
- The bar is held inside the canvas: below the surface when it fits, above it when not, and inside the surface at its bottom edge when neither fits. It never covers a handle of the selected surface.
- The panel's line ends where the panel ends.

UI/UX: no new controls and no new words. The bar must not jump while a corner is dragged: it goes away on press and comes back on release, if it does not do so already.

Done looks like: a UI test at the three sizes selects a surface that fills the picture and finds the bar's rectangle inside the canvas, clear of the status bar and of the four handles; a second one drags a corner to the top left and finds the caption clear of it.

Size: one change.

## Docs & ADRs to update

- User documentation pages: N/A unless a picture in `docs/design/` shows it.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

---
id: canvas-toolbar-tidy-at-every-width
title: The bar above the canvas: nothing twice, and tidy when it wraps
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/editor/panels/steps/map_views.rs, crates/lumap-app/src/editor/panels/status_bar.rs, crates/lumap-app/src/editor/ui_tests/map_toolbar_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. In Design, Ambient, Interactive and Perform the bar over the picture has nine to eleven controls. It takes two rows at 1400 x 860 and 1280 x 720 and three or four at 911 x 512, where it takes a quarter of the canvas. The first row starts 8 points in and touches the strip above it; the second and third start at the very edge, so the rows do not line up. In Rig it holds "Stage view" twice side by side: the View combo says "Stage view" and the button beside it says "Stage view". Snap is there as "Snap" and again in the status bar as "Snap corners", so one setting has two names on one screen. "Practice wall" has no frame when it is off, so it reads as a caption and not as something to press.

Where it lives (read). `toolbar` in `steps/map.rs`: `horizontal_wrapped` with one `add_space(8.0)` before the first item; the plain "Practice wall" is `Button::selectable` while its neighbours are `theme::toggle`; `view_group` draws `map_views::view_switcher` and then a "Stage view" toggle. "Snap corners" is in `panels/status_bar.rs`.

What is wanted.
- Things used once a session go into one menu "View": Overlays, Magnifier, Snap, Show all of it, Layout, Practice wall. The bar keeps the projectors, the view combo, + Add, Tools, Edit on the wall and View.
- "Stage view" once: in the combo. T still switches to it.
- Snap once. `quiet-screen-until-you-ask` takes snap out of the status bar; if that is not done yet, use the word "Snap" in both places.
- A margin of 8 points on all sides, the same on every row. One row at 1280 x 720 and 1400 x 860, two at most at 911 x 512.

UI/UX: a menu item that is on has a tick, and the View button says how many overlays are on, as "Overlays (1)" does now. Every item keeps its accessible name, its hover line and its key, and `Ctrl+K` still finds it. Practice wall keeps its key.

Done looks like: a UI test at the three sizes counts the rows of the bar (by the top of each button), finds every row at the same left edge, finds one control named "Stage view" and one named "Snap" in the window, and switches each item of the menu on and off.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/design/canvas.md`, `docs/get-started/window.md`, `docs/design/screens.md` (where the controls are).
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

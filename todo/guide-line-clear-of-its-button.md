---
id: guide-line-clear-of-its-button
title: The guide line under the top bar wraps instead of running under its button
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/ui_tests/layout_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. At 911 x 512 the guide line is cut by the button at its right: in Rig "...flashes every projector's name on its wal" then "Use every display"; in Ambient "All of it is o" then "Open Interactive". The words that matter most ("All of it is optional.") are the ones lost.

Where it lives (read). `coach` in `panels/shell_chrome.rs`: a `horizontal_wrapped` row with the title, a wrapped label, and then a right-to-left layout for the buttons. The label is laid out over the whole width first and the buttons are placed on top of its end.

What is wanted. Lay out the buttons first, at the right, then give the text the width that is left and let it take a second line. If two lines are still not enough, end in "..." with the whole text on hover.

UI/UX: the button and the x stay at the top right, in the same place on every workspace. The strip is at most two lines high.

Done looks like: a UI test draws the five workspaces, empty and with the demo show, at the three sizes, and finds that the rectangle of the guide's text does not cross the rectangle of "Hide coach bar" or of the button beside it.

Size: one change.

## Docs & ADRs to update

- User documentation pages: N/A.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

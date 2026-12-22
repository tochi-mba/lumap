---
id: one-button-height-and-centred-words
title: Buttons in the editor: one height, and words in the middle of a wide one
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/theme/primitives.rs, crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/panels/golive.rs, crates/lumap-app/src/editor/ui_tests/a11y_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. On every screen there are two heights of button side by side for things of the same weight: 24 points and 16 points. Rig: "Add a projector" (16) over "Use every display" (24), "Look for displays again" (16) over "Turn this projector on" (24). The go-live check: "Open Rig" and "Save the show" (16), the way to mend what is wrong, next to a "?" (24). The guide line's x, "+ surface", "Reveal in layers", "It looks wrong", "Refresh" are 16 too. They look like tags and are hard to hit. The wide bright buttons ("Light up my wall" on the start page, "+ Save current room as moment" in Perform) have their words at the left edge, not in the middle, unlike the large plain ones on the start page, which are centred.

Where it lives (read). `ui.small_button` is used on about 200 lines under `editor/`; egui's small button drops the vertical padding. `theme::TARGET` is 24 and `row_height` is 24. The wide buttons are `primary_button_wide` and `primary_button_large` in `theme/primitives.rs`: `min_size` with the words laid out from the left.

What is wanted.
- One theme helper `quiet_button`: 24 points high, small text, a thin edge. Take it wherever a small button is an action. Leave 16 points only for a mark inside a line of text.
- Centre the words of `primary_button_wide` and `primary_button_large`.
- In the go-live check the button that mends the first open line is the bright one, and "Go live anyway" stays plain.

UI/UX: rows with a quiet button may grow by up to 8 points; check the three sizes for anything pushed out of the window. Words and accessible names do not change.

Done looks like: a UI test walks the five workspaces, the go-live check and the start page and finds no named button lower than 24 points (a short written list of exceptions is allowed); a test that the words of the two wide buttons are centred to within 2 points.

Size: one change.

## Docs & ADRs to update

- User documentation pages: N/A for words; most pictures of the manual change, so rerun them once at the end.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

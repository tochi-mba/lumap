---
id: look-previews-fill-in-on-a-slow-computer
title: Library: every look gets its picture, also when the computer is slow
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/content_previews.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_looks.rs, crates/lumap-app/src/editor/ui_tests/looks_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Design, Library, with software drawing: the first three looks have pictures and the rest (Infinite shaft, Northern lights, Laser lissajous and on) stay black boxes, also after 25 seconds. A person on a slow computer sees an almost empty library and thinks the looks are broken.

Why (read, and it fits the picture). `library_contents` in `steps/content.rs` allows `PREVIEWS_PER_FRAME` = 3 drawings a frame, and `look_preview` in `steps/content_previews.rs` spends them in list order: a tile that has a picture older than `PREVIEW_EVERY` (0.12 s) is drawn again before a tile further down that has none. When a frame takes longer than 0.12 s the first three are always due, take all three turns, and the others never get one. At 20 frames a second the tail still waits behind the front.

What is wanted. A tile with no picture goes first. Spend the turns of a frame on visible tiles without a picture, and only what is left on moving the others on, the oldest first. When a frame is slow (the pace readout knows), do not move the pictures at all: a still picture is enough.

UI/UX: until its picture is there a tile shows the look's own colour and a quiet mark, not a black box that looks like the look. No spinner.

Done looks like: a unit test drives `look_preview` for 12 tiles with frames 0.2 s apart and finds a picture for all of them after 4 frames; today it fails. A second test at 60 frames a second finds that no more than three are drawn in a frame. Check the pattern and widget pictures for the same fault.

Size: one change.

## Docs & ADRs to update

- User documentation pages: N/A.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

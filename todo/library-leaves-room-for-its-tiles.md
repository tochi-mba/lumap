---
id: library-leaves-room-for-its-tiles
title: Library: the tiles start near the top, also on a small window
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-app/src/editor/ui_tests/content_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Design, Library. Above the first tile stand "Asset browser", + Add, the "Apply to" line, the search field, eight filters in three rows (four at 1280 x 720 and 911 x 512), a heading "Looks (59)" and under it "Best looks (12)". At 1280 x 720 the first tile starts more than half way down the panel and two rows and a half can be seen; at 911 x 512 not one whole tile. When a filter is chosen a line "Reset filters" comes in between and pushes the filters down under the pointer, though "All" beside it does the same. "Asset browser" and "Room FX" are trade words, and the tab above already says Library.

Where it lives (read). `render_library_header` in `steps/content.rs` and `filters` in `steps/content_features.rs`.

What is wanted.
- The search field and + Add on one line; "Asset browser" goes.
- The filters are one row: All, Looks, Room effects, and a "More" menu with the others, which shows the chosen one's name in its place. Or a combo "Show: All". Choose what fits 911 x 512.
- "Reset filters" goes; "All" does it. "Clear search" becomes an x in the field.
- Two headings become one: "Best looks (12 of 59)".
- "Apply to: wall-left" stays; it is what tells a person where a click goes.

UI/UX: the filters never move when one is pressed. Each keeps its accessible name so tests and Ctrl+K find it. "Room effects" in full.

Done looks like: a UI test at the three sizes opens the Library and finds at least one whole tile at 911 x 512, four at 1280 x 720 and six at 1400 x 860 without scrolling; it presses each filter and finds the filter row at the same height before and after.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/design/library.md`, `docs/room-effects.md`, `docs/terms.json` (Room effects).
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

---
id: save-spot-says-what-is-missing
title: Saving a room spot: an example that looks like one, and the real reason Save is grey
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/ui_tests/core_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Room mappings, Save. The field "Spot name" shows "Desk shelf" in grey and the reminder field a whole sentence, so the form looks filled in. Save is grey and says why only on hover (`SPOT_NEEDS_A_NAME`). The only line in sight that explains anything is "Needs a scan of the room", which stands right above it and is about a tick box, so a person goes off to scan the room when all that is missing is a name.

Where it lives (read). `panels/dialogs.rs`, `if state.save_mapping_open`: `hint_text("Desk shelf")`, the tick box "Include camera scans (wall photos & optical alignment maps)" with `missing::row` under it, and "Save spot", which waits for a name and for nothing else.

What is wanted.
- The hints start with "For example": "For example: Desk shelf".
- Beside a grey Save stands the reason: "Give it a name first."
- With no scan the tick box and its row become one quiet line: "No scan to keep yet. The shapes are kept." with a small "Scan the room".
- The tick box says "Keep the wall photos and the scan too".

UI/UX: the name field has the cursor when the sheet opens, and Enter saves once there is a name. The words "spot", "mapping" and "Place" are settled in `one-word-for-one-thing`; use its word if that is done.

Done looks like: a UI test opens the sheet with no scan, finds the reason beside Save, types a name, and finds Save ready and the reason gone.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/rig/room-spots.md`.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

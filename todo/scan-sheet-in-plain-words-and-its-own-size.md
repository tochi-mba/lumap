---
id: scan-sheet-in-plain-words-and-its-own-size
title: The scan sheet before a scan: plain title, its own size, nothing said twice
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/scan/studio.rs, crates/lumap-app/src/editor/panels/scan/mod.rs, crates/lumap-app/src/editor/panels/steps/camera_wifi.rs, crates/lumap-app/src/editor/ui_tests/scan_first_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Rig, "Scan the room" or "Check & fine-tune...": before the scan runs, the sheet is as wide as the window (1217 points at 1400 x 860) and holds one button, two tick boxes and a few lines at its left edge; the rest is empty. Its title is "Room Calibration Studio", which says nothing to a newcomer and clashes with "Studio", the name of the mode with more tools in the top bar; under it stands "Wi-Fi cameras (Studio)", shown in Starter too. "Scan carefully" and "Keep this scan's photos" are the same two boxes as on the card just behind it.

Where it lives (read). `studio_tabs` and `quick_scan_idle` in `panels/scan/studio.rs`; the width is in `sheet` in `panels/scan/mod.rs`: `(vp.width() - 64).clamp(320, 1180)` for every phase, right for the camera picture during a scan and too wide before it; the Wi-Fi line is `steps/camera_wifi.rs::section` with the word "Studio".

What is wanted.
- Title "Scan the room". Tabs "Scan" and "Check & fine-tune". The start button says "Start the scan".
- Before a scan and on the check tab the sheet is about 560 points wide; it takes the wide size only when a camera picture is shown. No jump in the middle of a scan.
- The two tick boxes are in one place: this sheet. The card in Rig keeps the button and the time it takes.
- Wi-Fi cameras folds under "Another camera" and has no "(Studio)" in its name.

UI/UX: with something in the way (no camera, blackout) the reason stands beside the start button as words. The old words stay findable with Ctrl+K. `scan-buttons-that-do-what-they-say` changes the buttons after a scan: do not touch those here.

Done looks like: a UI test opens the sheet at the three sizes and finds it under 600 points wide before a scan and with one "Scan carefully" in the whole window; one that starts a scan with the test camera finds the wide sheet. No string on screen says "Calibration Studio".

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/rig/calibration-studio.md` (title and words), `docs/terms.json`, `docs/get-started/window.md`.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.

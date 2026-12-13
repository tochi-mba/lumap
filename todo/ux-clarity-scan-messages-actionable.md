---
id: ux-clarity-scan-messages-actionable
title: Make scan errors and scan results actionable: slow-editor fix button, named surfaces, clickable trouble spots
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/pace.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/adjust.rs, crates/lumap-vision/src/find/mod.rs]
depends: []
added: 2026-12-13
---
Problems seen in user screenshots. (1) pace.rs:283 "Editor is running too slowly to time scan stripes (12 fps < 20 fps; slowest part: panels (64 ms); heaviest sources: ...)" is a dead-end error. Replace with plain copy ("lumap is busy drawing your looks, so the scan could lose timing") plus a primary button "Pause looks and scan", which suspends heavy sources and editor previews for the scan and restores them after, so the user never has to work out what to pause. (2) done.rs lists "1. Object ... 12. Object" (find/mod.rs:64 always labels "Object"). Name found surfaces by shape and position ("Tall panel, left", "Frame, top right"), highlight a surface on the preview when its row is hovered, and allow rename. (3) Trouble lines "Blurred near (560, 432)" / "Washed out by room light near (512, 528)" show raw camera pixels. Group them ("3 blurry spots, 1 washed-out spot") and make each one hoverable/clickable so it rings the spot on the preview. Show the "cut off at the right" advice as an arrow overlay on the picture. (4) adjust.rs "Fix the camera first": the advice list should point at the problem on the preview (outline colour legend). Explain the buttons: Check again = re-test after moving the camera; Scan anyway = continue with a partial view.

Source: UI/UX clarity audit 2026-12-13 (scan/setup and show/live panels, user screenshots).

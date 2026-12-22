---
id: scan-the-room-is-first-on-its-card
title: Scan the room stands first on the camera card, and lumap picks the camera that sees the light
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/camera.rs,crates/lumap-app/src/editor/panels/scan/studio.rs,crates/lumap-app/src/editor/panels/scan/preflight.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. On a fresh Rig at 1400 x 860 the Scan button is below the fold, under eleven controls, and from the Studio it is a second page called Step 0 Pre-Flight Check. The camera is simply the first in the list: choose the one that sees the projector's light with the most pixels and say so.

## Docs & ADRs to update
docs/rig/scan.md, docs/get-started

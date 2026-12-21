---
id: say-when-a-scan-could-not-find-the-light
title: The scan says when it read too little to tell where the light ends
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/reach.rs]
depends: []
added: 2026-12-21
---
Under READ_SHARE of the picture (5 %) lumap cannot tell where the projector's light ends and uses the frame, so effects may show the picture's rectangle. Say so in the scan's result, in one line, with what helps: darken the room or face the wall more squarely, and Scan again.

## Docs & ADRs to update

docs/rig/scan-details.md.

---
id: a-scan-is-never-burnt-or-from-too-far
title: A scan never keeps a burnt photo, and says come closer when the wall is small in the picture
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/graycode.rs,crates/lumap-vision/src/exposure.rs,crates/lumap-vision/src/framing.rs,crates/lumap-vision/src/trouble.rs,crates/lumap-session/src/scan/session_tick.rs,crates/lumap-session/src/scan/sync.rs,crates/lumap-app/src/editor/panels/scan/adjust.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. One saved scan kept a white photo with 80 % of the lit wall at 250 or more. Four faults: a burnt picture passes for a still one (sync.rs); framing has no word for burnt; the good white taken again goes to the decoder but not to the colour photo (session_tick.rs, white_color); the decoder's own division cuts everything over 107 to 255 and the scan then reports clipped = 0. The hand-tuned map was scanned with the light over 7 to 9 % of the picture, and lumap only speaks under 4 %. Wanted: the retaken white is the photo; no cut at 255; Burnt is named, waited out and mended by dimming the projector before anybody is asked; Far is advice under about 35 %, never a block. Proof: a fake camera that burns and comes down slowly.

## Docs & ADRs to update
docs/rig/scan.md

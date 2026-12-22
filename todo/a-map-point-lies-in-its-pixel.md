---
id: a-map-point-lies-in-its-pixel
title: Every reading of a photo through the scan's map takes the pixel the point lies in
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/merge.rs, crates/lumap-vision/src/focus.rs, crates/lumap-vision/src/glare.rs, crates/lumap-vision/src/outline.rs, crates/lumap-vision/src/spots.rs, crates/lumap-vision/src/wall_lint.rs, crates/lumap-session/src/scan/surface/mod.rs, crates/lumap-session/src/scan/text_bands.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. Map points have pixel middles at +0.5, and many places round() them, which takes the next pixel right and down. The room photo itself is mended (photo.rs). The same habit is in about twenty lines of the files named here. One helper that says which pixel a point lies in, used everywhere, with a test for each file that a drawn map of its own reads its own pixel.

## Docs & ADRs to update
none

Note (2026-12-22, claude/lumap-todos-1f7576): photo.rs is done: projector_eye takes the pixel the point lies in, with a test.

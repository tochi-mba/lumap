---
id: beam-over-the-window-dims-by-share
title: What the window draws over the show is dimmed by the same share as the show in the beam
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/outputs_paint.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/ui_tests/beam_tests.rs]
depends: []
added: 2026-12-22
---
`beam_boxes` (outputs_paint.rs:55) knows only dark and clear: a raster value of 128 or more is painted solid black over the whole window, one under 128 is not painted at all. Today every raster is 0 or 255, so it is right. The moment any raster holds a value between (30 % when the camera is lost, a soft edge, 40 % where people walk), 30 % becomes black and a 60 % edge lets reveals, countdowns and flashes through at full.

The scene under it is already dimmed by the post pass, so painting black at the share over everything would dim the show twice (30 % of 30 %). Either dim only what the window draws itself, or give the scene no raster in a window that paints it.

Done looks like: at raster 178 the show and a white flash drawn over it both reach the wall at 30 %, and at 255 both at nothing. A UI test reads the window's pixels at both. Needed before any other part puts a value between 0 and 255 in a raster.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.

---
id: widgets-sharp-at-the-projectors-size
title: A widget is drawn at the size it has on the projector, so its edges are sharp
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/mod.rs, crates/lumap-sources/src/widget/still.rs, crates/lumap-sources/src/source_set.rs]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
Split out of widgets-drawn-for-the-wall on 2026-12-22 (that one gave widgets their surface's shape and the kept still layer). Lines checked against the code that day; nothing was run.

A widget knows the shape of its surface but not its size: shaped_size (widget/mod.rs) gives it about as many pixels as the old 448 x 288 panel, so on a wall 1500 projector pixels wide each of its pixels is three of the projector's and every edge is soft. The still part is now drawn once and kept (widget/still.rs), so a larger picture costs little for what does not move.

Wanted: the source is told how many projector pixels its largest surface covers (shape_of in crates/lumap-sources/src/shape.rs already works out the area; FrameSource::set_shown_aspect in lib.rs carries only the shape), and the widget is drawn at that size, up to a bound. Lengths in fixed pixels (strokes, glows and the .clamp(..) limits of type sizes in draw.rs, words.rs, media.rs, productivity.rs, telemetry.rs and wellness.rs) must grow with the picture, or a sharper widget has thinner lines and smaller words. Photo frame blits its photo again every second: keep the resting photo too.

Done looks like: a test that an edge on a 1500 px surface is at most one or two projector pixels soft; the same widget at two sizes has the same layout (the smaller one scaled matches within a small difference); the still layer is drawn once (still_drawn, as in widget/shape_tests.rs); frame time for every widget at 1920x1080 over 200 frames written in the change, 8 ms the target; the memory one kept layer takes is written down (12 bytes a pixel today: 25 MB at 1920x1080).

UI/UX: nothing new to press; old shows keep their settings.

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Changed.

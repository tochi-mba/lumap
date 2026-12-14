---
id: companion-view-draws-zone-outlines
title: The companion's AI view annotates an outlined dead zone by its outline, not its box
status: open
priority: 3
area: vision
files: [crates/lumap-session/src/state/companion_view.rs, crates/lumap-core/src/companion/vision.rs]
depends: []
added: 2026-12-14
---
A dead zone made by Block surface now carries the surface's outline (DeadZone.outline) and only the outline is kept out; the canvas draws it. The view the AI model sees (companion_view.rs, annotate_dead_zones) still draws draw_rect_outline(img, z.rect, ...) for every zone, so the AI is shown a red box round a tilted or curved surface and is told the bare wall inside the box is off-limits when it is not. Draw the polygon (a line between each pair of outline points) when z.has_outline(), the rectangle otherwise. Done: a test in companion_view.rs that renders the annotated view of a diamond zone and finds no red pixel at the box's corner and red on the diamond's edge.

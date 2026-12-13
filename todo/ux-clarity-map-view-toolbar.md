---
id: ux-clarity-map-view-toolbar
title: Merge Map view switchers, declutter the Design toolbar, and fix stacked canvas tool strips
status: open
priority: 1
area: canvas
files: [crates/lumap-app/src/editor/panels/steps/map.rs]
depends: []
added: 2026-12-13
---
Merge the Projector / Whole room buttons and the "Seen from" dropdown into one switcher; hide Room camera until a scan exists (it currently bounces back silently, canvas.rs:316-322). Group toolbar into + Add / Tools / Overlays / Snap / Edit on wall; Hands only as a sub-toggle of Edit on wall; Fit view tooltip shows "0" by mistake. Dock Found areas / Pick Surface / Room Optics Sim strips so they do not overlap (canvas.rs, wall.rs) and stop Focus map from hiding the active-tool banner (canvas.rs:602). Rename "Output Space" / "Room Camera Space" headers to plain words. Use one name ("Simulate room optics") for the Room preview checkbox, its tooltip and the canvas pill.

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).

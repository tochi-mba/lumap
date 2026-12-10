---
id: ui-content-library-overhaul
title: Overhaul Step 3 Content Library grouping, search, tile previews, and Room Features geometry
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_widgets.rs, crates/lumap-app/src/editor/thumbs.rs, crates/lumap-app/src/editor/panels/mod.rs]
depends: []
added: 2026-12-10
---
Replace the 13-chip wrapping filter bar and flat 45-tile All grid with compact grouped category subheaders/counts and a global No matches empty state. Ungate room_features_section from room_fx/paint_fx so searching ledge, corner, or clutter returns matching features, include category names and source descriptions in search, and filter OWN_SOURCE out of In this show. Replace the 10 blank white rectangles for Room/Paint/Camera tiles with distinct dark themed previews, wrap or ellipsis long tile names instead of clipping, preserve preview aspect ratio with box-filtered downscaling and safe cache keys, stop unconditional 8 Hz repaints when no animated tiles are visible, and replace raw Debug generator names in describe(). Fix feature_quad to compute a bounding quad for >4-vertex contours, show all room features with canvas hover highlight, collapse multi-surface apply and Put light here into single undo steps, and make surface scan warnings clickable. Done when the library is fast, searchable across all categories, and free of clipped names or blank white placeholders.

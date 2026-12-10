---
id: ui-map-geometry-and-spots-unify
title: Unify surface geometry actions, preserve Bezier corners on flatten, and deduplicate Room Spots UI
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/shell.rs]
depends: []
added: 2026-12-10
---
Expose Square to the object, Share one picture, and Across the room directly inside the Surface Inspector instead of hiding them in layer right-click menus only. Move Check this surface alignment and Scan closer into a Verify & refine section above Delete surface, and rename Camera card Check alignment to Check projector drift so it no longer collides with closed-loop edge alignment. Fix Back to four corners / Corners to preserve the Bezier mesh outer corners instead of resetting to full frame, and make action_bar Curve button use mesh_cols x mesh_rows. Deduplicate the 3 diverging Saved Room Spots menus (Menu, Map toolbar, left panel) into one shared component and collapse the left-panel copy by default. Done when all surface geometry and mapping-spot operations are discoverable and consistent.

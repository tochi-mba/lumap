---
id: overhaul-p3-honest-viewport-spaces
title: Collapse 9 canvas views into 3 honest Coordinate Spaces and unify Viewpoints
status: open
priority: 2
area: map
files: [crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/room_canvas.rs, crates/lumap-app/src/editor/room_view.rs, crates/lumap-app/src/editor/panels/steps/map_views.rs, crates/lumap-app/src/editor/panels/steps/companion_canvas.rs]
depends: [overhaul-p3-selection-direct-manip]
added: 2026-12-12
---
Eliminate the coordinate-space confusion across Projector, Whole Room, SeenFrom, AudienceView, Companion, and Focus Preview.

What & Why:
- `SeenFrom` (`map_views.rs:199-293`, `canvas.rs:327-337`) paints the projector photo/hatching while projecting Quad-only handles into camera coords, drops lock/visibility/Bezier/mask/snap guards, and commits 60 undo steps/sec.
- `WholeRoom` (`room_canvas.rs`) runs 320px/480px CPU threads every 200ms with click-only support while displaying 7 dead `Overlays` checkboxes; `"Room preview"` hides blur under a tag erased by `Focus map`; `RoomView` silently ignores surface corners (`scene.rs:338-356`); `Companion` overlay draws & eats clicks on unrelated outputs (`companion_canvas.rs`); `AudienceView`, `IllusionViewpoint`, and `Walkaround` maintain 3 unlinked viewpoint models; and `add surface` defaults to `outputs.first()`.

Changes:
1. Collapse canvas modes into 3 mutually exclusive Viewport Spaces (`Output Space: <id>`, `Room Camera Space: Main | <Aux> | Audience`, `Stage Layout`) + optional `Room Optics Sim` toggle (default OFF in mapping) with explicit always-visible badge.
2. When in `Room Camera Space`, render the actual camera's white photo + live projected overlay and support coalesced quad/Bezier editing obeying locks and visibility; isolate `Overlays` & `Companion` dead zones strictly to applicable views/outputs.
3. Unify `AudienceView`, `IllusionViewpoint`, and `Walkaround` seats into `Project::viewpoints`, add `"Corners locked by Room View (Convert to Quad)"` badge, and default `+ surface` to `current_projector()`.

Done looks like:
- `multicam_map_tests` proving Camera Space renders camera framing, obeys surface lock/visibility, coalesces corner drags into 1 undo step, and isolates `Companion` dead-zone overlays per output.

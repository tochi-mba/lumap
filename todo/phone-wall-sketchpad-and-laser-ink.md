---
id: phone-wall-sketchpad-and-laser-ink
title: Live phone wall sketchpad and fade-out Laser Ink
status: open
priority: 1
area: control
files: [crates/lumap-core/src, crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets, crates/lumap-render/src/scene.rs, crates/lumap-session/src/state, crates/lumap-session/src/helpers.rs, tests/remote]
depends: [phone-wall-inventory-and-item-menu]
added: 2026-12-18
---
Turn the Phone Remote into a dark-mode **Live Wall Sketchpad** so users can circle something on a projected diagram, trace a cooking step, leave a handwritten wall note, or doodle on a party wall with friends from the sofa -- staying geometrically flat and true on any angled wall.

**What to build & every edge case to handle:**

1. **Exact Flat-Plane Surface Mapping (Aspect Ratio + UV Homography/Bezier Warp):**
   - Pick any mapped surface (`surface_id`); the phone canvas automatically sizes itself to that surface's **true physical aspect ratio** (using `Room3d` calibrated physical width/height when scanned, or quad edge ratios when uncalibrated) and shows a subtle faint outline/label of what sits on that wall.
   - Phone pointer coordinates are captured purely in clamped **surface-local UV coordinates `[0.0..=1.0] x [0.0..=1.0]`** (never raw projector screen pixels).
   - `lumap-render` samples and warps those UV strokes directly through the surface's exact `Quad` perspective homography or `Bezier` mesh warp (`surface.warp`) onto the projector output, ensuring flat strokes drawn on the flat phone screen appear **completely flat and perspective-true on angled, curved, or oblique walls**.

2. **Two Brush Modes (`Laser Ink` & `Keep Sketch`) + Spatial Audio Feedback:**
   - **Laser Ink (`~4 s` ephemeral fade):** Glowing high-contrast laser stroke with smooth cubic/Catmull-Rom smoothing that gracefully fades to zero after ~4 seconds; creates zero undo history or `.lumap.toml` churn. Perfect for pointing out a detail on a diagram, recipe, or RPG map.
   - **Keep Sketch (persistent layer):** Pins strokes onto that wall as an undoable overlay (`Save`, `Undo stroke`, `Clear wall`), stored cleanly via `Project::extra` (no `SCHEMA_VERSION` bump).
   - Brush controls: thickness (`Fine`, `Medium`, `Marker`), high-contrast projector palette + `Eraser`. Soft spatial brush whisper / laser shimmer plays subtly from that wall's stereo/surround `Place` when drawing starts (respecting Focus/Mute).

3. **Multi-Guest Party Sketching, Rate Limiting & Safety:**
   - Optional host toggle **Allow guests to sketch** (`Guest` role allowed when enabled, restricted to designated surfaces when scoped); assigns each connected phone client a subtle distinct accent colour.
   - Cap active points per stroke / total strokes per wall with smooth decimation so fast scribbling never stalls 60 fps rendering. Disable wall overlays cleanly during `blackout` or `NightPhase::Asleep`.
   - Test UV aspect scaling, perspective homography flatness invariance, 4 s Laser Ink fade expiration, undoable Keep Sketch persistence, and JS pointer throttling in Rust + `tests/remote/sketchpad.test.mjs`.

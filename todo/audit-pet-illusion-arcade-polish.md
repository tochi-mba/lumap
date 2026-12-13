---
id: audit-pet-illusion-arcade-polish
title: Audit polish -- Upgrade Mote Pet, 3D Illusions (wire Depth & aspect), and Room Breaker (fix wave loop, tunneling, double-tick & 32:9 stretch)
status: open
priority: 2
area: game
files: [crates/lumap-core/src/pet.rs, crates/lumap-sources/src/pet.rs, crates/lumap-core/src/illusion.rs, crates/lumap-sources/src/illusion.rs, crates/lumap-core/src/arcade/mod.rs, crates/lumap-core/src/arcade/render.rs, crates/lumap-core/src/arcade/types.rs, crates/lumap-core/src/game/mod.rs, crates/lumap-session/src/state/game.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs]
depends: []
added: 2026-12-13
---
Polish Mote Pet, 3D Viewpoint Illusions, and Room Breaker Arcade to eliminate physics/cache bugs, aspect distortion, ignored Depth controls, and low-resolution aliasing.

What & Why:
- `PetSource` (`pet.rs:61`) defeats its 24 FPS cache via `(t - last_t).abs() < 1e-6`, adds `Walk` bob downward into the ledge (`+Y`), buries feet below the path center, uses non-arclength segments, renders low-res `480x270` hard dark eyes, has zero autonomy, and lacks a `"Snap to scanned ledge"` inspector picker.
- `IllusionSource` (`illusion.rs:90`) discards `cfg.position[2]` (`_depth`!), stretches spheres 1.78x horizontally on 16:9 (`384x216`), draws misaligned `#` lines instead of `BoxHole` corner depth rays, double-darkens `Sprite3d` via premultiplied+straight alpha, wastes CPU with `is_live() == true` when static, uses fragile 4-index homography (`illusion.rs:36-45`), and `walkaround_ui::sample_spot_frames` clones stale/fake `corr`.
- `Room Breaker` enters a 60 Hz infinite wave runaway when surfaces sit in the lower 21% of stage (`bricks.iter().all(|b| !b.alive)` vacuously true!), double-ticks and double-renders per frame (`shortcuts.rs:123` + `outputs.rs:477`), tunnels through bricks at `dt=0.05s` (`5.2x` ball radius!), stretches 2x wide on dual-projector 32:9 stages (`960x540` fixed + wrong `wf` vs `hf` portal scaling), draws axis-aligned bricks spilling outside perspective `bank.corners` quads, bleeds unwarped `__game-stage-*` backdrop, and draws `6x10px` 3x5 HUD glyphs & un-antialiased lines.

Changes:
1. Mote Pet (`pet.rs`, `lumap-sources/src/pet.rs`, `ambient_inspectors.rs`):
   - Fix 24 FPS cache key (include color/path, drop `last_t < 1e-6`); integrate arc-length `point_along_path`; anchor feet atop path & subtract upward `-bob`; add autonomous Walk patrol; upgrade to smooth-min SDF body + glowing cyan/gold eyes + blinks + Curious head-tilt + directional facing at `>= 720x405`; add `"Snap path to scanned ledge"` one-click inspector picker.
2. 3D Illusions (`illusion.rs`, `lumap-sources/src/illusion.rs`, `walkaround_ui.rs`):
   - Wire `depth` (`position[2]`) into `Globe` perspective scale/parallax, `BoxHole` recess + true corner depth rays + shaded cavity, and `Sprite3d` layered parallax (fixing straight-alpha export); fix 16:9 aspect correction + `>= 768x432` SDF AA; set `is_live() == false` for static shapes; upgrade viewpoint fitting to least-squares DLT across all points and fix `walkaround_ui::sample_spot_frames`.
3. Room Breaker (`arcade/*.rs`, `game/mod.rs`, `state/game.rs`, `shortcuts.rs`, `outputs.rs`, `live_camera.rs`):
   - Fix empty-bricks infinite wave runaway; tick `tick_builtin_game` strictly once per frame; add 120 Hz physics substeps & dt-normalized trails; size framebuffer to `StageKit` aspect + aspect-normalize circular ball/portal physics; confine bricks strictly inside perspective `bank.corners` and suppress backdrop bleed around warps; upgrade renderer to AA glowing geometry + scaled readable HUD + calibrate camera hand/spot X via `scan.corr` and honor `kit.controller_location`.

Done looks like:
- Tests prove `PetSource` hits 24 FPS cache & stands above ledges, `IllusionSource` visibly scales/recesses with `depth` at clean 16:9 proportions (`is_live() == false` when static), and `Room Breaker` passes non-runaway low-surface wave tests, high-`dt` anti-tunneling tests, 16:9/32:9 circle symmetry checks, single-tick-per-frame assertions, and perspective quad brick containment.

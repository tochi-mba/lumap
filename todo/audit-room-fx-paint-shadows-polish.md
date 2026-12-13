---
id: audit-room-fx-paint-shadows-polish
title: Audit polish -- Fix Snow/MarbleRun dead shadows, Trace speed^2 & invisible lines, Shadow feedback strobe, Hand Paint X-mirror & multi-projector Room FX
status: open
priority: 2
area: scan
files: [crates/lumap-core/src/project/camera.rs, crates/lumap-vision/src/trace.rs, crates/lumap-vision/src/letters.rs, crates/lumap-vision/src/physics/mod.rs, crates/lumap-vision/src/physics/snow.rs, crates/lumap-vision/src/physics/balls.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-session/src/room.rs, crates/lumap-session/src/room_view.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-session/src/vision.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/steps/room.rs]
depends: []
added: 2026-12-13
---
Fix every physics, vision, Paint, shadow-pipeline, and multi-projector continuity defect in existing Room-Aware FX and Paint modes.

What & Why:
- `RoomEffect::needs_camera()` (`camera.rs:293`) omits `Snow` and `MarbleRun`, leaving live shadow shedding/shoving completely dead.
- `Trace` squares the `speed` slider (`room.rs:301` + `trace.rs:113`), draws faint 1px un-glowed 10%-alpha dots (`trace.rs:124`) that teleport across branches, and clones `state.edges` every frame (`room.rs:304`).
- `Letters` collision probes a single top-left pixel `(d.x, d.y + 8.0)` while drawing a `15x21` glyph (`letters.rs:78-85`), tunnels at high speeds, ignores `state.edges`, and wastes its 512-drop cap on spaces.
- Raw poster/wallpaper Canny edges bloated 3x3 keep snow settling on flat wall art and snag marbles on staircase pixels; `Bounce` spawns before `set_static` causes frame-1 explosions.
- `ShadowFill`/`ShadowMonsters` strobe every 150ms because `live_camera.rs:120` feeds `ShadowFill`'s own projection back into `expected`, and `ShadowFill` is blind on a dark wall; monster eyes/teeth escape masks & jitter; `Paint` mirrors X backwards in selfie `own_camera` mode, retroactively repaints old strokes when settings change, self-tracks Neon Light Paint via `expected = None`, and `reload_sources()` wipes running Paint & Snow threads via unconditional `sources_epoch += 1`; `"WHOLE ROOM"` applies only to 1 projector.

Changes:
1. Enable `needs_camera()` for `Snow` & `MarbleRun`; prioritize `features` (ledges/lips) + `steps` over raw poster Canny texture clutter; spawn `Bounce` balls *after* `set_static` in open cells; add smooth grid slopes/nudges for `MarbleRun` and varied flake radii + sub-cell jitter for `Snow`.
2. Fix `Trace` `speed^2` double-multiply & stop cloning `state.edges` per frame; draw anti-aliased glowing comets (`paint::light::segment`) over branch-free architectural chains.
3. Fix `Letters` full `5*s x 7*s` baseline collision against both `edges` and live `shadow` with fixed substeps and skip `' '` spawns.
4. Fix `ShadowFill`/`ShadowMonsters` self-emission feedback (`live_camera.rs`), dark-wall fallback, `color[3]` alpha, AA silhouettes, mask-clipped eyes/teeth, and per-blob temporal smoothing/independent blink phases.
5. Fix `Paint` & Persistence: mirror `own_camera` X cleanly in `pen_position`/`map_hand_to_projector`, store per-stroke `brush/color/size` on `paint::Stroke`, pass expected luma into `SpotTracker` to block self-tracking, warn when built without hand-tracking models, preserve unchanged `Room`/`Paint` threads across unrelated `reload_sources()` edits, apply `WHOLE ROOM` across *all* scanned projectors (with inspector projector/Whole Room selector), and blend `scan.photo`/`steps` with `scan.black` in `RoomEdges`.

Done looks like:
- Deterministic tests verify linear `Trace` speed, full-baseline non-tunneling `Letters` collisions, `Snow`/`MarbleRun` shadow interaction, non-strobing `ShadowFill`/`ShadowMonsters`, mirrored `own_camera` Paint X, per-stroke Paint style isolation, Paint/Snow survival across unrelated `reload_sources()`, and multi-projector `WHOLE ROOM` coverage.

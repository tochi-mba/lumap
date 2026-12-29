# 0026: Keep your shadow (glow-in-the-dark paint and kept silhouettes)

- **Status:** Accepted
- **Date:** 2026-12-29
- **Related:** [room-effects](../../docs/design/room-effects.md), [room-keep-your-shadow](../../todo/room-keep-your-shadow.md)

## Context

*Keep a shadow* (`RoomEffect::KeepShadow`, planned as Keep your shadow or Leave Your Shadow)
lets people hold a pose inside a closing ring of light so their shadow stays dark on the wall
after they step away, then turns sideways and walks off to stand in line along the room's longest
ledge.

Because the effect actively raises wall brightness to charge the wall and displays dark human
silhouettes on a bright field, it has two sharp failure modes:

1. **Feedback loops with camera person detection:** dark kept shapes on a glowing wall read as
   people to the camera's shadow detector unless accounted for.
2. **Photosafety and late cameras:** a fast charge flash, repeated rapid triggers, or a phone
   camera lagging by over a second can either exceed safe flash rates or miss the pose entirely.

## Decision

1. **Glow-in-the-dark paint first, using a split-resolution model.**
   The paint charge, lamp colours, and crossing-lamp shadows live on a coarse grid (~135 rows,
   bilinearly interpolated at render time) for fast per-frame updates, while brush thickness and
   captured silhouette masks stay at full source resolution.
2. **Temporal shadow integration tuned for delayed cameras.**
   During `Phase::Hold`, the wall waits for the camera's reported delay (`Watch::delay`, clamped to
   `LIT_MOST = 4.6` s) before integrating the live mask with an exponential decay (`FORGETS = 0.35`
   s over `LOOKS = 1.15` s). People who walk through fade out; people who hold still produce a
   sharp shadow (> 95 % overlap in unit tests). A camera that has stopped (`!Watch::camera`) or
   reports implausible coverage (`< 0.4 %` or `>= 60 %`) keeps nobody.
3. **Memory-only signed-distance outlines.**
   Each kept figure (up to `12` per pose, `30` total in line) is stored in memory as a `96 x 144`
   signed-distance field in straight-alpha rendering coordinates. No camera photo is retained, and
   nothing is written to disk.
4. **Stay inside the camera's expected picture (`steady`).**
   `lumap_session::room::keep_shadow::steady(RoomEffect::KeepShadow)` returns `true`, so the
   effect's picture is kept inside what the camera expects. Kept dark shapes therefore do not
   re-trigger as live people.
5. **Hard photosafety invariants.**
   - Rise time `0.8` s and fall time `1.3` s (both slower than the 0.5 s minimum).
   - Minimum `APART_LEAST = 8.0` real seconds between charge starts, tracked with `Watch::real`
     independent of the source's *Speed* multiplier.
   - Channel output capped below pure white: `hot` and closing ring capped at `0.92`, `flood`
     capped at `0.92`, and final straight-alpha blended RGB (`screen`, `brighten`, `wall`) capped
     at `0.94` effective brightness per channel.
   - `lumap-session` applies `Reach::fade_rgba` after rendering so picture borders stay pure black.
6. **No-camera fallback paths.**
   Without a camera, a crossing lamp sweeps the wall and records the room's own edge shadows;
   located controllers charge the paint in their light-bar colours; a held controller trigger or
   tracked torch writes on the paint once the wall is dark again. On the Simulated Wall, a shadow
   pointer stands in for a zero-delay camera and a light pointer acts as a lamp.

## Consequences

- Memory allocation is bounded and fixed after `KeepShadow::new` (tested via `capacity()`).
- The same effect runs safely with zero camera, a delayed phone camera, or multiple controllers.
- A separate pool-only look, user-editable countdown/keep-count/walk-off controls, and opt-in
  persistence of outlines inside the show file remain future follow-ups.

# 0027: Your things go for a walk (photo cut-out extraction and safety)

- **Status:** Accepted
- **Date:** 2026-12-29
- **Related:** [room-effects](../../docs/design/room-effects.md), [room-your-things-go-for-a-walk](../../todo/room-your-things-go-for-a-walk.md)

## Context

Your things go for a walk (`lumap_vision::room_fx::things_walk`, folding in It comes loose)
picks up 1 to 6 real objects found in a room scan, fades the light on the real object, walks a
photo cut-out along the nearest level ledge or floor, and brings it home (swapping places between
returning objects on alternating rounds).

Earlier code on this branch drew only a tinted oval sampled from a single pixel, had no real
outline cut-out extraction, did not walk onto ledges, and did not swap homes on return.

## Decision

1. **Keep `RoomFields` unchanged in this slice.**
   Dozens of modules and test fixtures across `lumap-vision` and `lumap-session` construct
   `RoomFields { ... }` literals directly without `..Default::default()`. Adding a colour-photo
   field directly to `RoomFields` would cause wide cross-crate churn outside this task's scope.
   Instead, `ThingsWalk::with_cutouts` accepts `&Rgba`, `proj_size`, `&[Suggestion]`, and
   `allowed: &[Option<bool>]` directly.
2. **Inset and feathered polygon cut-outs (`things_walk_cutout.rs`).**
   - `may_walk(score, area_fraction, user_allow)` enforces `MIN_SCORE = 0.35` and
     `MIN_AREA_FRACTION = 0.01`, with `Some(true)` / `Some(false)` ready for the editor's
     allow or prevent walking menu item.
   - Each polygon is rasterized into a sprite at most `1:1` real size, pulled inward by
     `INSET_PX = 2.0` source pixels so no rim of wall clings to it, feathered by
     `FEATHER_PX = 2.0`, mildly lifted in dark tones while preserving hue, and given a thin rim
     stroke so dark objects remain legible on pale walls.
   - `draw_home_white` illuminates the exact real outline at `home` with soft plain white.
3. **Never both home and copy at full light.**
   During `StepOut` (`0.6` s), the home spotlight fades `1.0 -> 0.0` while the copy rises
   `0.15 -> 1.0`. Once walking starts, the real object's spot is pure black (`[0, 0, 0, 0]`).
4. **Ledge walking, pale-wall targeting, and alternating home swaps.**
   `nearest_walk_y` drops walkers onto the nearest level ledge or lip (preferring `sure` rails),
   falling back to the foot of the wall. `pick_walk_target` prefers pale, flat wall. When 2 or more
   walkers return together on alternating rounds, `assign_return_homes` rotates destination slots
   so they come back in each other's places.
5. **Photosafety and determinism.**
   - 2 s real-time fade-in/out and instant `cut_black()`.
   - Peak caps: `2/3` on dark/mid walls, `1/3` on pale walls.
   - 8x6 coarse block brightness-rise limiter (`0.25/s`) and `>= 0.45` s beat-hop cooldown.
   - Smooth bilinear upsampling masked against people, keep-dark clutter, and `Reach::fade_rgba`.

## Consequences

- Real red-square tests prove the home spot goes black after leaving, the red cut-out appears
  elsewhere, wall rims are excluded by the 2 px inset, and home/copy are never both fully lit.
- Remaining integration lives in `lumap-core` / `lumap-session` / `lumap-app`: adding the
  `RoomEffect` variant, Library tile, missing-scan prompt, canvas right-click menu override, and
  optional `RoomFields` photo colour if shared by multiple effects later.

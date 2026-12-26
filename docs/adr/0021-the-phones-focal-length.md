# 0021: Learning the phone's focal length from right angles and a turned pair

## Status

Accepted (2026-12-26)

## Context

When measuring rooms from a single scan, the phone camera's focal length is the main assumption
that cannot be read from a flat wall or from projector stripes alone. A 10 % error in focal length
hardly shifts the projector pose or room angles, yet it distorts a surface's width-to-height ratio
by roughly `sin^2(turn) * error` (about 4 % on a wall viewed at 40 degrees).

Three constraints shaped this design:

- No projector assumptions: real projectors apply keystone, screen fit, or aspect crops, so the
  turned-phone solve must use camera-to-camera geometry only once pairs are matched through the
  projector's pixel coordinates.
- No pure-rotation shortcut: a phone that is nudged by hand always translates slightly (for example
  2 to 3 cm at 3 m, ~1 % of distance). Ignoring that translation biased a measured real lens from
  911 px to 987 px.
- Honesty and plain language: steady-video crops or zoom changes alter the effective focal length
  between captures, so estimates must be keyed by camera name and picture size. User-facing text
  never says "focal length" and never raises an alarm when a measurement is refused.

## Decision

1. **Calibration maths (`crates/lumap-vision/src/calib/focal.rs`):**
   - **Default guess:** `0.70 * width` on 16:9 (scaled by diagonal for other aspects via
     `CameraIntrinsics::guess`), with 15 % one-sigma relative error (`GUESS_ERROR_SHARE`).
   - **Right angle:** two level vanishing directions 60 to 120 degrees apart from the image middle
     yield `f^2 = -(v1 . v2)`. Each pair carries a 1 degree squareness uncertainty floor, and a
     single pair that differs from the guess by more than 2 errors is rejected.
   - **Turned phone:** matched pairs from two same-size scans linked through projector pixels are
     solved camera-to-camera for shared `ln(f)`, shared `k1`, relative rotation (3), and unit
     translation direction (2) via Huber-weighted Levenberg-Marquardt minimizing Sampson error in
     pixels. Seeds cover the median-shift pure-rotation estimate, a linear translation estimate,
     canonical axes, and three focal multipliers, then re-center at the optimum for clean
     covariance.
   - **Projector-still gate:** accept only if `sigma`, `rms_95`, and `p90` are all below 1.0 px
     per pair, refusing otherwise as `FocalRefused::ProjectorMoved`.
   - **Inverse-variance combination:** `combine` weights estimates by `1 / sigma^2`.
   - **Camera-size key:** `LensKey { camera, width, height }` keeps zoomed or resized captures
     separate until `lenses-remembered` persists lenses across sessions.
2. **Stereo entry points (`crates/lumap-vision/src/stereo_pose.rs`):**
   - Extract `collect_matches` and expose `focal_from_pair` and `focal_from_scans` while keeping
     the existing `NotKnown` unit variants intact for full compatibility with `pose()` and `room()`.
3. **Session cache and trust wiring (`crates/lumap-session/src/scan/room3d.rs`):**
   - Add `LensOutcome` (`Guess`, `Known { key, estimate }`, `ProjectorMoved`) cached inside
     `RoomJob::lens`. `judge_trust` uses the measured focal length and error share when the key
     matches.
4. **Finish sheet and details (`crates/lumap-app/src/editor/panels/scan/trust_ui.rs`):**
   - Show `"lumap now knows this camera's lens. Sizes are right to about 3 %."` on the finish sheet
     only when `LensOutcome::Known` holds.
   - Keep `ProjectorMoved` quiet on the finish sheet and explain in the folded
     **Room measurement details** section: `"The projector moved between the two scans, so the
     lens was not measured."`
   - Show experts `"Lens: {px:.0} px, +/- {pct:.1} %, {source}"` inside the same details fold.

## Consequences

- Two synthetic scans turned 5 degrees and moved 1 % of distance recover the focal length within
  2 % without loosening tolerances, while a ~10 camera-pixel projector shift is refused.
- Different picture sizes or camera names never reuse another capture's lens estimate.
- Existing `stereo_pose::pose` and `stereo_pose::room` callers and `NotKnown` matches remain
  unchanged.
- Cross-session persistence (`lenses-remembered`) and physical wall verification ("scan, nudge the
  phone, scan again") remain follow-up work.

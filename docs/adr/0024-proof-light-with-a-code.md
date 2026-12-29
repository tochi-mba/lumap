# 0024: Coded Inset-Light Proof Check

- **Status:** Accepted
- **Date:** 2026-12-29
- **Related todo / PR:** `proof-light-with-a-code`

## Context

The legacy alignment check projected a thin bright line over a plain grey field and measured its
distance from an intensity-step edge found in the plain photo. On rooms with depth (such as a box
in front of a far wall) or sharp paint-colour jumps at a boundary, the intensity-step edge detector
was biased by up to 1.6 camera pixels or more, and neighbouring surfaces had to be split into
separate single-line captures.

## Decision

Implement and wire coded inset-light measurement directly in `crates/lumap-vision/src/align/` and
`crates/lumap-app/src/editor/scan/align/run.rs`:

1. **Proximity graph and smallest-last colouring (`align::code`)**:
   - Flatten valid surface polygons by stacking order (`z` ascending, `id` tiebreak).
   - Link any two surfaces whose true polygon Euclidean gap is under `16` projector px (bbox gap
     acts only as a fast lower-bound filter).
   - Colour smallest-last. Colours `0..6` receive distinct 2-of-4 pair codes (`4` pairs, `8`
     photos). Colours `>= 6` receive `[0, 4 + (color - 6)]` so they remain bidirectionally
     separated from all other colours and keep dual insets.
   - Rooms needing `1..=3` colours use one pair per colour and extrapolate a single inset using
     the scan's local Jacobian scale.
2. **Paired inverse frames and linear-light decoding (`align::inset`)**:
   - Standard dual insets are `6` and `14` projector px; narrow faces (`16..40` px oriented minimum
     width) use `3` and `6` px; faces below `16` px return `Why::TooNarrow` ("too narrow to check").
   - Frame `A` lights each scheduled surface's inset polygon at an exposure-safe level (never full
     white, capped at `220`) over dim base `40`; frame `B` is the exact inverse so overall frame
     brightness stays steady and phone auto-exposure does not drift.
   - If any surface lit in a frame clips at or above `BLOWN`, that pair repeats once at half
     contrast above base.
   - Both frames are bilinearly sampled in linear light (reusing `CameraResponse::linearize` with
     gamma `2.2` fallback), the scan's `black` frame is subtracted, and the zero crossing of
     `(A - B) / (A + B)` locates each inset edge on the object's own face.
   - Dual readings extrapolate to zero inset via `(far * l_near - near * l_far) / (far - near)`.
3. **Verification guards and plain UI (`align::measure`, `align::run`)**:
   - Interior unoccluded points must match the surface's assigned on/off code (`Why::WrongTarget`
     when mismatched).
   - Observed dual-inset separation must fall within `0.5..=1.5` of the scan's local scale
     (`Why::WrongTarget` when mismatched).
   - Each side's search window is capped by half the surface's oriented minimum width so narrow
     faces never latch onto the opposite inset edge.
   - Progress copy stays plain English: `"Checking every edge: photo k of N (about X s left)."`
     with no internal terms (`code`, `colour`, `graph`, `inset`).
   - Cancelling stops immediately, clears `editor.scan_pattern`, and leaves the project untouched.

## Alternatives Considered

- **Adding a dedicated extra black photo per run**: rejected because `ScanData::black` already
  stores the room's dark frame, keeping a 4-pair room at exactly 8 photos.
- **Replacing `align::measure` outright**: rejected so the thin-line path remains intact for
  comparison in `scan-bench` and legacy callers.
- **Modifying `align::Reading` struct fields**: rejected to avoid breaking struct literals outside
  this track; `measure_coded` returns `CodedReading { checks, sigma_px }` alongside the existing
  `Check` type.

## Consequences

- Synthetic depth-edge and colour-jump tests measure within `0.3` camera px across 8 photos and
  reject swapped codes and too-narrow surfaces cleanly.
- Physical camera/projector verification (measuring a real box in front of a far wall three times
  running within `0.3` px) and full `cargo xtask docs` / `scan-bench` runs remain for the
  coordinator and hardware rig.

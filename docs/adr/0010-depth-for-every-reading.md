# 0010: One two-view rule and one lens bend for the whole room

- **Status:** Accepted
- **Date:** 2026-12-20
- **Related todo / PR:** `depth-for-every-reading`

## Context

A scan pairs camera pixels with projector pixels. lumap used to fit the camera's lens bend by
assuming one flat wall: it kept every reading within 57 camera px of one plane, so in a room with
boxes and shelves it took relief for bend, and on real scans where the bend is 25 to 30 px in the
picture's corner it answered "no bend". Planes were told apart by tolerances (9 to 11.5
projector px) wider than the depth between them. Every later stage of the scan (planes, edges,
focal length, sizes, proof; `docs/plans/one-scan.md`) needs straight lines and a depth per
reading, and needs them from one place.

## Decision

- One rule, fitted once. `lens::fit_from_scan_with_photo` (`crates/lumap-vision/src/lens.rs`)
  fits the fundamental matrix `F` between undistorted camera pixels and projector pixels
  (`Y^T F X = 0`) jointly with k1, and keeps `F` in `TwoViewRule`
  (`crates/lumap-vision/src/homography.rs`) inside `LensInfo` in `scan.toml`. Every other stage
  reads it from `ScanData`; nothing else fits a rule or a bend.
- Coordinates. Camera points are in camera pixels with pixel centres at `+0.5`, undistorted by
  `LensDistortion` (centre and radius scale `max(w, h) / 2` of the camera picture) before `F`;
  projector points are projector pixels. `F` is solved in Hartley-scaled coordinates and stored
  unscaled, rank 2, unit Frobenius norm. `e` is the camera's epipole in the projector picture,
  `S = -[e]_x F`, and relief `k` solves `Y ~ S X + k e` on the epipolar line, so `k` is linear on
  every flat 3-D plane. Only the camera's bend is modelled; the projector's is left out (no ring
  pattern over 0.5 px was seen in what is left).
- Robust by sampling, then refined. 400 draws of 14 readings from different cells of a 24 by 16
  grid, scored with a loss capped at 2.5 errors, then 8 rounds of reweighted least squares on
  perpendicular distances with the cap shrinking from 4 to 2. A least-squares start was tried
  and stopped at 4.0 px instead of 1.4 on a daylight scan.
- Errors per reading come from the band: `sigma = max(band_width / sqrt(12), 1)` projector px.
  The finest bands only (4 px or finer, else the finest 40 %) take part.
- More terms only when they pay. k2, and a bend centre moved off the middle, are added only when
  an F-test at 1 % says the misfit fell by more than chance. Straight photo edges (plumb lines)
  are weighed against the light's k1 by their errors; when the two differ by more than 3 errors,
  the edges win only with three or more lines in different parts of the picture.
- Misreads are a by-product: a reading over 3 errors off its line is flagged in
  `ReliefMap::misread` and left out of the relief picture.
- What the person sees: the results' **Grey by depth** switch, the relief over the photo.

## Fallbacks

- The gate refuses a rule when the middle reading lies over one error from its line, or when
  10 % or fewer of the grid cells stand off the main plane by 3 errors (one flat wall, or the
  camera almost at the projector, where the rule is not defined by the data). Then the old
  flat-wall fit runs, with bands and their tolerances: an 8-number plane and the bend from it,
  `LensSource::FlatWall`, and no relief.
- Near the epipole, when it lies in the picture, relief is weak; its error grows by itself.
- A different phone, picture size or zoom changes the bend: it is fitted again with every scan,
  never carried over.
- Bend and focal length trade off when the phone turned; `the-phones-focal-length` fixes the
  bend from here, not the other way.

## Alternatives Considered

- Keeping the flat-wall lens fit and widening its tolerance: the room's own relief still drowns
  the bend (bending the lens changed the error from 18.10 to 18.09 px on a real scan).
- A plane per face first and the bend from the planes: needs the faces, which need the bend.
- Full self-calibration of camera and projector from the light alone: several answers fit
  equally well (`docs/plans/one-scan.md`, "Dropped").
- A separate relief module (`relief/{mod,epipolar}.rs`) as the task first named: the fit already
  lived in `homography.rs` and `lens.rs` with the lens it is joint with; splitting it would have
  made two places that know `F`.

## Consequences

- Later stages become straight-line fits on `k`: `planes-that-count-themselves`,
  `depth-from-one-scan`, `the-phones-focal-length` and the rest read the one rule.
- `scan.toml` gains optional fields only (serde defaults), so no schema bump; older scans load
  with no rule and show no **Grey by depth**.
- The joint fit costs a few seconds per scan (a coarse k1 grid with 110 draws per step, then the
  full fit), once per scan.
- The tests are synthetic rooms built in code (`crates/lumap-vision/src/lens/tests.rs`); the
  numbers from real rooms are from one room, one phone and one projector and need a second room.

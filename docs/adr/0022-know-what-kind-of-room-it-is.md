---
updated: 2026-12-26
related: [0013-honest-error-on-every-reading.md, 0021-the-phones-focal-length.md]
---
# 0022: Know what kind of room a scan can measure

- Status: Accepted
- Date: 2026-12-26

## Context

From a single camera-and-projector scan, projective reconstruction can produce confident-looking
numbers even when the room geometry leaves depth or tilt unobservable. For example, a single bare
flat wall contains no depth information, yet a naive solver still outputs a 3D pose and sizes.
Likewise, a room with fewer than three distinct level edge directions leaves each face's tilt
unchecked by other faces.

Downstream stages (surface naming, physical sizing, room modeling, and the finished scan sheet)
need one shared answer describing what a scan can actually prove before trusting any measurement.

## Decision

Introduce a single `Knows` enum (computed by `calib::trust::judge(&Scan) -> Trust`) shared by
every stage, paired with plain-English sentences (`Knows::says`) and expert numbers (`Tested`):

1. `Nothing`: fewer than 60 clean readings.
2. `OneFlatWall`: one plane holds 95% or more of fine cells. No depth is claimed, while surfaces
   remain usable.
3. `Disagrees`: a face is more than 3 degrees off its own photo edges, or reconstructed points lie
   behind the camera.
4. `Full`: at least two planes above 10% of cells, smallest eigenvalue and face depth exceed 5x
   their error, residual agrees within 3 errors, no face tilts over 3 degrees under a 2-sigma lens
   perturbation, and every face stays within 3 degrees of its own level edges when faces along that
   same direction are excluded from locating infinity (`others_off_deg`, guarding non-finite angles).
5. `FacesUnchecked`: equations fit, but excluding co-directional faces leaves infinity unsure for
   at least one face (for example, two walls or halves of one wall).
6. `DepthUnsureTilt`: equations are weak or unchecked, but a prior infinity estimate passes both
   checks.
7. `FacesOnly`: no depth, only up and level edges on a face.

UI surfaces show one plain sentence per case with distinct icon shapes (never exposing internal
math terms like rung, eigenvalue, plane, or misfit), and place the measured `Tested` numbers under
the folded **Room measurement details** section.

## Consequences

- Every stage reads the same `Knows` decision instead of inventing conflicting thresholds.
- Halves of one wall never validate each other against a shared wrong level edge.
- Two-wall rooms report `FacesUnchecked` honestly until a third non-parallel face or a remembered
  prior lens provides an independent check.
- Non-finite intermediate angles inside `others_off_deg` return `None` rather than letting `NaN`
  slip past the 3-degree threshold.

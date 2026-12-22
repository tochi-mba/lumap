# 0001: Straight-on squaring from the room's own edges

- **Status:** Accepted
- **Date:** 2026-12-18
- **Related todo / PR:** `straight-on-by-the-rooms-own-edges`

## Context

Previously, `lumap_vision::square::square_with_lens` made a corner-pinned quad into a rectangle in the camera's straightened image ("square as I see it"). On a wall viewed at an angle, a true square narrows by `cos(angle)` in the camera picture (`cos 40 deg = 0.77`, a 23 % foreshortening error), and any quad tilted in the wall plane is skewed in camera pixels. Meanwhile, `level_surface_on_wall` in `lumap-session` picked the first intersecting pair of `scan.features` in 2D pixel space, which broke when lines were parallel (vanishing point at infinity on straight-on walls) or belonged to unrelated objects.

## Decision

1. **Full-photo line extraction with lens straightening (`lumap-vision/src/calib/directions.rs`):**
   Extract straight edge segments longer than 40 px from the full-size grayscale camera photo (`scan.white` / photo input), undistorting ridge samples with `LensDistortion` before fitting and merging, with endpoint 1-sigma uncertainty `0.3 / sqrt(points)`.
2. **Ray-space vanishing directions (`S^2` tangent IRLS):**
   Represent every vanishing direction as a unit 3D ray `K^-1 v` instead of a 2D pixel vanishing point so near-straight-on faces (vanishing points near infinity) never divide by small homogeneous `z`.
   - Find one room-wide **up** direction from near-upright lines (within 30 deg of vertical) using deterministic/seeded pair intersections plus parallel-at-infinity seeds scored with capped angular residuals and refined via tangent-plane Gauss-Newton IRLS.
   - Find one **level** direction per face from non-upright lines lying on that face's readings/polygon, constrained within 3 deg of perpendicular to `up` under the camera intrinsics (`CameraIntrinsics::guess` using `0.70 * width` on 16:9 scaled by diagonal, or a supplied/polished focal length). Require at least 3 supporting lines or total supporting length >= 25 % of the face's width, returning `None` otherwise so slanted books or sparse crooked edges cannot skew a wall.
3. **Wall-plane projection and user choice (`lumap-vision/src/square.rs`, `lumap-session`):**
   Compute `FacePlane` with normal `n = K^-1 v_level x K^-1 v_up` oriented toward the camera view, project quad corners onto `dot(n, P) = 1`, rectify on that plane (`square_on_wall` preserving the quad's tilt on the wall, `level_on_wall` aligning to `(level, up)`), and unproject back through `K` and the surface homography. Keep `square_with_lens` ("Square as I see it") available as an explicit user choice alongside wall-plane squaring ("Square to the object").

## Alternatives Considered

- **2D pixel vanishing point intersection (`line_intersection` in `seen_cam`):** Rejected because straight-on walls put the horizontal vanishing point near infinity (`z ~ 0`), causing numerical blowups and noisy depth axes, and first-pair selection had no outlier cap or orthogonality check.
- **Forcing every surface to use `square_on_wall` without keeping "Square as I see it":** Rejected because a surface meant to look rectangular from an audience/sofa viewpoint near the camera intentionally wants camera-space squaring.
- **Waiting for full multi-view 3D triangulation (`stereo_pose`):** Rejected because single-wall edge directions work with one camera, zero depth baseline, and no user measurements, while feeding cleanly into focal refinement (`polish_directions`).

## Consequences

- Surfaces on slanted walls (0 to 60 deg) square accurately on the wall (within 1 % with exact focal, and within ~0.6 % at 20 deg / ~2 % at 40 deg under 5 % focal error) without failing on straight-on walls.
- Squaring uses `polish_directions` on the surface's own face: `level` square to `up` corrects the focal guess, weighted by how far both vanishing points are from infinity, and never by more than changes a shape's proportions by 1 %: an edge out of level cannot be told from a wrong focal, and without the cap edges 1 degree out took a right guess from 0 to 3.7 % at 60 degrees. With a 5 % focal error, level edges and the camera looking about 4 degrees down, a square stays within 3 % up to 60 degrees. A level camera has `up` at infinity and keeps the guess (about `error x sin^2(turn)`, 3.8 % at 60 degrees).
- Faces with insufficient or conflicting non-upright edges safely return `None` from `find_face_level` / `square_surface_on_wall`, letting `square_surface` fall back to `square_with_lens` and `level_surface_on_wall` fall back to camera plumb/level.
- No changes to `SCHEMA_VERSION`, `room.toml` format, or `#[forbid(unsafe_code)]`.

# showtools.py

The geometry helpers the fitting steps use. They are real, tested code now: the module
`lumap_assistant.fit` in `python/lumap-assistant/` (its tests check the numbers quoted below).
Import from the package:

```python
from lumap_assistant.fit import *     # after: pip install -e python/lumap-assistant
```

Scripts that say `from showtools import *` still work: `scripts/showtools.py` is a small shim
that finds the package from the repository (copy it into `$RUN` as before, or set `LUMAP_REPO`).
Standard library, Pillow and `ffmpeg` on the path (for `ScanMap`); no numpy. Change the geometry
in `fit.py`, with a test, never in a copy.

| Name | What it does |
| --- | --- |
| `ScanMap(folder)` | Loads a scan folder (`scan.toml`, `cam2proj.png`). `.reading(x, y)` is one camera pixel's decoded projector point or `None`; `.readings(poly)` the pairs inside a camera polygon; `.local(x, y, r, keep)` a plane fit to nearby readings, for points on curved things and rims. About 2 s at 1280x720. |
| `face_h(map, cam_poly)` | Camera to projector homography of one flat face, from the readings well inside it, outliers dropped. Returns `(H, pairs, rms)`; rms under ~1 projector px means a flat face. |
| `apply_h(H, x, y)`, `inv3(H)` | Use and invert a homography. |
| `gray(path)` | Sub-pixel sampler over a photo (pixel `i` spans `i..i+1`). |
| `snap_side(at, a, b)`, `snap_polygon(at, rough)` | Moves rough sides onto the photo's real edges and rebuilds corners from neighbouring lines, with a report per side (rms, samples). |
| `snap_rim(at, centre, rx, ry, angle)`, `fit_ellipse(pts)` | Rim points snapped radially; robust ellipse fit `(centre, a, b, angle, rms)`. Repeat snap and fit two or three times, feeding each fit back in. |
| `snap_outline(at, rough)`, `densify(poly)` | Any closed silhouette (a vase, a bowl from the side) snapped point by point along its normals and smoothed; returns the points and the fraction that found an edge. |
| `ellipse_points`, `ellipse_quad`, `circle_mask` | Outline points; the quad along the ellipse's axes in lumap corner order; the circle window mask in surface space. |
| `order_quad(pts)` | Orders four points top-left, top-right, bottom-right, bottom-left. |
| `outline_png`, `grey_png` | Projector-sized pattern PNGs for the closed-loop check. |
| `line_offsets(lit, grey, cam_poly)` | Per side, where the projected outline landed relative to the object's edge, in camera px (positive = outward). |
| `grow(poly, d)` | An outline moved outwards by `d` px (negative shrinks), along its normals. |
| `curve_offsets(lit, grey, cam_pts)`, `nudge_curve(proj_pts, offsets, k)` | The same for a curved outline (a rim, a silhouette), point by point, and the projector outline moved by what was measured (`k` = projector px per camera px there). |
| `stray_light(lit, grey, cam_polys, pairs or scan)` | Light that landed off the objects, anywhere in the picture, as separate spots: each with its camera box and the projector pixels that sent it. |
| `map_scale(f, x, y)` | Projector px per camera px of any map near a point: the steady `k` for `nudge_curve`. |
| `fit_poly_map(pairs)` | Camera to projector as two quadratics, for a small curved object where no single plane fits. Feed it pairs read on the object only (from `ScanMap.readings` or a local scan). |
| `to_norm(pts)`, `toml_points(name, pts)` | Projector px to the show file's 0..1 numbers, and TOML for them. |
| `outline_surface(id, source, proj_poly)` | A complete `[[surfaces]]` table for an object of any shape: its bounding box as the warp and its outline as a window mask. |
| `camera_shift(scan_at, now_at, sides)` | How far the camera has moved since the scan `(dx, dy, sides used)`: the same object edges snapped in the scan's `camera.png` and in a photo taken now. Add it to every scan-time camera coordinate before measuring in a new photo. |
| `side_samples(lit_at, base_at, a, b, centre)`, `end_offsets(samples)` | Where a projected line landed along one edge, sample by sample, and that as the offsets at the side's two ends `(ka, kb)`: a line that landed slanted is straightened, not only moved. `None` when fewer than 5 samples saw the line. |
| `adjusted_line(a, b, centre, k)` | The camera line through `a`, `b` with its ends moved in by `k = (ka, kb)`: what the wall check measured, taken out before the line is carried to projector px. |
| `curve_samples(lit_at, base_at, cam_pts)`, `smooth_ring(vals)` | `curve_offsets` on photos already loaded, and its readings with gaps filled and a running median, so one bad reading cannot kink an outline. |
| `line_through(a, b)`, `vanish(lines)`, `angle_off(v, line)`, `towards(v, q)` | Lines as `(point, direction)`; the vanishing point of a family of parallel edges in the projector's picture; how far an edge is from that family, in degrees. |
| `rectified(poly, vh, vv)`, `cam_aspect(quad, H)`, `tex_face(quad, outline, aspect, inset)`, `in_tex(face, p)` | A true rectangle on the object's own plane round a projector polygon; its width over height as the camera sees it; the drawing surface `filmtools.py` takes; a projector point in that surface's texture px. See `filmtools.md`. |

The wall-check helpers after `outline_surface` and the squared textures were proved on the rig
(33 sides to within 0.5 camera px after two rounds; a film's `faces.json` rebuilt from them
bit for bit). The rest is tested on synthetic shapes (straight edges within 0.5 px, ellipses within 0.1 px after two
rounds, outline offsets within 0.15 px, a free-form silhouette snapped to a median 0.15 px, a
curved outline 4 px off nudged to 0.4 px in one round, a curved map with 6 % wild readings fitted
within 0.3 px), on a real 1280x720 scan of the rig, and `outline_surface` output through `lumap
validate` and `lumap render`.

The code is `.claude/skills/lumap-show/scripts/showtools.py` (773 lines): read it there when a
name in the table needs more than its one line.

# Fitting surfaces to real objects

The goal: every surface's corners, and every mask, sit on the object's real edges to within a few
projector pixels. Hand-typed upright boxes were measured 10 to 38 px off, and over 100 px where a
face leans (an open door's top edge leans about 18 degrees in projector space). Faces are
perspective quads or polygons. Measure them.

Tools: `references/showtools.md` (copy it to `$RUN/showtools.py` first).

## Coordinate spaces

| Space | Size | What lives there |
| --- | --- | --- |
| Camera px | the camera's picture, e.g. 1280x720 | `camera.png` (sharp colour photo), `white.png`, `black.png`, `cam2proj.png` in `<show>.scan/<projector>/`; live `snap` photos |
| Projector px | the output, e.g. 1920x1080 | `photo.png` (the camera photo resampled into projector pixels), `GET /lab/vision/edges-<id>.png`, `GET /lab/found/<id>` (`points_px`) |
| Normalised output | 0..1, origin top-left, y down | quad corners and bezier control points in the show file (projector px / output size) |
| Surface space | 0..1 across the surface itself | masks (`u, v`); `(0,0)` is the first corner, `(1,0)` the second |

`cam2proj.png` is a 16-bit RGBA PNG the size of the camera picture: for each camera pixel, R and G
are the projector x and y scaled to 0..65535, B is a confidence, A is 0 where nothing decoded
(`crates/lumap-vision/src/correspondence.rs`, `to_rgba16`). Pillow cannot read 16-bit RGBA, so
`ScanMap` decodes it through ffmpeg.

What the map is like (measured on the rig): readings are stripe-band centres good to about 2.4
projector px, only 22 to 26 % of camera pixels decode, and dark or saturated objects are holes.
`coverage` in `scan.toml` counts the interpolated fill, not what was read. One camera pixel is
about 3 projector pixels, so that is the floor for any edge.

**Never trace shapes on `photo.png`.** It is a nearest-neighbour resample through a mostly
interpolated map and its edges are sawtoothed by 5 to 15 px. Use it to orient yourself (it shows
roughly what each projector pixel lands on). Trace in `camera.png`, which is sharp, and carry
points across with the map.

## 1. Look closely and name the faces

Crop and enlarge regions of `camera.png` with Pillow (3x to 4x, one object per crop, no grid
drawn over it: a grid hides the edges) and Read the crops. For each object write down, in camera px:

- each flat face it has that the projector can reach (a box's front and top, a door, a frame);
- a rough polygon per face, corners in order around it;
- which sides are real edges and which are hidden (behind something, in shadow, off the picture).

Things that fool you: shadows cast by the projector (they move with it), mouldings and panel
grooves inside a door, the rim of the projector's light cone, reflections on glossy things, and
holes in the map on dark objects.

## 2. Snap each side to the real edge

```python
RUN = "C:/.../lab-runs/<run>"                    # the run folder
SCAN = RUN + "/shows/<name>.scan/<projector>"    # what the output's `scan` names
import sys; sys.path.insert(0, RUN); from showtools import *
at = gray(SCAN + "/camera.png")
corners, report = snap_polygon(at, rough, reach=8)
```

Read the report. A side with rms under about 0.5 px over many samples found one clean edge. A side
with rms over 1 px, or few samples, latched onto something else or found nothing: look at a crop
with the snapped line drawn on it, move the rough line, and snap again. A good rms is not proof:
sides have snapped cleanly onto the wrong neighbour (a moulding, a shiny trim). Always look at the
overlay; when it picked the neighbour, move the rough line closer and cut `reach` to 2. A hidden side has no edge
to find: keep its rough line, or leave that side of the face unlit, and say so. Never force a quad
onto a face with a hidden side; corners from a bad side fly off.

Draw the snapped polygons onto `camera.png` and Read the picture before going on.

## 3. Carry the corners to projector pixels

Flat face: fit the face's own homography from the scan readings inside it, then map its corners.

```python
m = ScanMap(SCAN)                      # once; about 2 s
H, pairs, rms = face_h(m, corners)     # readings well inside the face only
proj = [apply_h(H, x, y) for x, y in corners]
```

A flat face fits with rms around 0.5 to 1 projector px over thousands of pairs. A high rms means
the polygon takes in another surface (shrink it, or split the face) or the object is curved. A
face with few pairs is a map hole (a dark object): it cannot be mapped from this scan; brighten
the room or the object for a rescan, or leave it out.

Faces that look like one plane (a wall either side of a door frame) may not be: check by mapping
one face's corners through the other's homography. Two faces agreed to 0.2 px on the rig; a wall
slab extrapolated from its neighbour's plane was 22 px off and needed its own. An edge at a depth
step (a box's front against the wall) belongs to the nearer face: fit it with that face's
homography.

Corners that land outside 0..output size are off the projector's picture; the surface still
works, but that part will never be lit.

Curved objects and points on rims: use `m.local(x, y, r=8, keep=...)`, a plane fit to the readings
near one point, with `keep` restricting it to readings on the same object (for example inside its
camera polygon), so the wall behind does not pull the point.

## 4. Round things (a bowl, a plate, a lamp, a drum)

1. Rough ellipse in camera px from a crop: centre, the two radii, the tilt.
2. Snap and fit, two or three rounds, feeding each fit back in:

   ```python
   e = ((cx, cy), rx, ry, tilt)
   for _ in range(3):
       pts = snap_rim(at, *e, reach=10)
       c, a, b, th, rms = fit_ellipse(pts)
       e = (c, a, b, th)
   ```

   rms under about 0.5 px over most of the 96 rays is a clean rim. Draw it on the photo and look.
   Where the rim is hidden (the bowl's back edge seen from above, a dark side) the ray finds
   another edge: check the picture, not just the number.
3. Carry it to projector px point by point: take `ellipse_points(e, 64)`, map each through
   `m.local(x, y, keep=inside_the_object)` (or through `face_h` of the readings on the object's
   own face when it is a flat disc), then `fit_ellipse` again on the projector points.
4. In the show file: a quad surface with `corners = ellipse_quad(projector_ellipse)` and a window
   mask `circle_mask(64, inset=0.01)` with `subtract = false` and `feather = 0.01`. The ellipse is
   exactly the circle inscribed in that quad's surface space, so a square graphic with a round
   motif lands on the rim, and anything outside the circle is cut off cleanly. The quad follows
   the ellipse's axes, so it can be turned: fine for rings and spirals; for art with an "up",
   turn the artwork to match.

A bowl's rim and its inside are different depths. The rim fit above is right for the rim; content
meant for the curved inside is better as rings and radial motion that tolerate the curvature than
as a picture that has to look undistorted. A bezier mesh only pays once the map has better than
band-width readings, which it does not today.

## 5. Write the surfaces

```python
print(toml_points("surfaces.warp.corners", to_norm(order_quad(proj))))
print(toml_points("surfaces.masks.points", circle_mask(64, 0.01)))
```

Corner order is top-left, top-right, bottom-right, bottom-left as seen on the projector's
picture. `order_quad` does it without mirroring the surface. For a polygon face with more than
four corners, use its bounding quad (in projector px) as the warp and the polygon, converted to
that quad's surface space (`(x - left) / width`, `(y - top) / height` for an upright bounding
box), as a window mask.

## 6. Closed-loop check (before any content)

The scan can be minutes old and the phone may have been nudged. Prove the geometry on the wall:

1. `outline_png($RUN/art/outline.png, [projector polygons], width=4, grey=40)` and
   `grey_png($RUN/art/grey.png)`. Bright lines on dim grey, not black: a phone camera's
   auto-exposure swings wildly on a black field.
2. On the Show step (4), never Setup:
   `{"do":"show_pattern","projector":"<id>","pattern":{"kind":"png","path":"<abs path>/grey.png"}}`,
   then `snap grey_photo.png --settle-ms 800 --frames 5`; the same with `outline.png` and
   `lit_photo.png`. Settle long enough for the phone's lag (1 to 3 s when the laptop is idle).
3. `line_offsets(lit_photo, grey_photo, cam_polygon)` gives each side's error in camera px
   (positive: the light landed outside the object). Read the lit photo too.
4. Nudge: move each side by its error (about 3 projector px per camera px, or map the corrected
   camera line through the face's homography and intersect again), rebuild the outline, repeat.
   Stop when every side is within about 2 camera px, or after three rounds; report any side that
   will not converge rather than hiding it.
5. `{"kind":"clear"}` to take the pattern down.

This also cancels any camera movement since the scan, because it measures the light where it
lands now.

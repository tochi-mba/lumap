# Fitting surfaces to real objects

The goal: every surface's corners, and every mask, sit on the object's real edges to within a few
projector pixels. Hand-typed upright boxes were measured 10 to 38 px off, and over 100 px where a
face leans (an open door's top edge leans about 18 degrees in projector space). Faces are
perspective quads or polygons. Measure them.

Tools: `references/showtools.md` (`cp .claude/skills/lumap-show/scripts/showtools.py $RUN/` first) and, for objects the
room scan is thin on, `references/localscan.md`.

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

When a scan has at least 60 % of its readings on flat planes, lumap's automatic finder
(`facets::Planes` and `find::in_scan_with_planes`) already extracts flat faces from the readings
first (including white-on-white objects) and labels them by shape and place, while falling back to
colour patches below 60 %. Per-face residuals (middle miss in projector px) are shown under
**Scan details**. When fitting or checking objects manually, inspect `camera.png` as below.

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
overlay; when it picked the neighbour, move the rough line closer and cut `reach`. Reaches that
worked on the rig: 6 px for rough lines carried from an older photo, 3 next to other edges (a
double moulding), 2 beside a shiny trim; good sides fitted at 0.13 to 0.55 camera px rms. A hidden side has no edge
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

A round thing that is really a flat disc (a lamp's face, a plate on the wall) is easier: a local
plane fit of the readings inside it (`face_h` over its polygon, or `m.local` at its centre with
`keep` inside it) carries the whole ellipse at once. On the rig a lamp disc fitted from 1,270
readings at 3.9 px rms gave a ring that sat on the disc by eye.

## 4b. Small, bright, curved or side-on objects

What went wrong on the rig with a small white bowl seen from the side (about 60x30 camera px):
the room scan had only a few readings on it, saturated where it was bright; local plane fits at
its edge were pulled by the wall behind; and an ellipse fitted to the readings was too tall, its
top arc on the wall and its bottom on the bag below. The camera saw the bowl well; the map was the
weak link. What works:

1. Snap the object's outline in the camera: a rough polygon typed from a 4x crop, then
   `snap_outline(at, rough, reach=4, sign=-1)` and again on its result with `reach=2`
   (`snap_rim` for a true ellipse). For a light object, snap on a photo taken with plain grey up
   rather than the room photo, and keep `sign=-1` (only bright-to-dark edges going outward):
   without it the snap latched onto the food piled above the bowl's rim and a white cloth beside
   it. Draw it on a crop and look, and cut away by hand what is not the object (clamp the
   points). Keep that camera outline: it is the truth.
2. Run a close-up scan of the object (`references/localscan.md`): dim stripes over a box around
   it, the rest of the picture held at grey so the phone's exposure stays put, levels chosen from
   a grey photo so the object does not clip. On the rig the first try (bright stripes, black
   around) clipped the white bowl and decoded 48 of its 1,291 pixels.
3. Keep only the pairs inside the camera outline, shrunk by a pixel or two, and fit
   `fit_poly_map` to them (a quadratic copes with the curvature). Map the outline through it.
4. Prove it on the wall with `curve_offsets` and nudge with `nudge_curve`, as below, with
   `k = map_scale(f, *centre)` worked out once (a ratio of outline sizes drifted from 2.96 to
   3.28 between rounds on the rig). Nudge only the edges where the object meets something
   behind it at a similar depth (the bowl's sides and bottom on the cloth: 1.6 camera px off
   before, about 1 after one round).
5. Depth edges (a bowl's lip with the room behind it, a vase's shoulder, a box's top edge in front
   of a far wall) are different. Where the projector can see past the object, an outline point a
   pixel too high skims over it and lands far off on the wall behind, often well away from the
   object in the camera. The closed loop reads those points as noise (+5, -5, +5 along the lip),
   and nudging them made spikes that threw more light over. Don't nudge them; read them from the
   close-up scan instead: compare the projector coordinates of readings on the object with those
   of readings just beyond the edge (on the food, the wall behind). The edge is where one set
   stops and the other starts. On the rig the lip came out flat at y 1014 to 1018 in projector
   px, while the fitted map had it wandering from 991 to 1027. Put the edge 2 to 3 px inside it,
   take the photo again, and run `stray_light` on it to catch anything still escaping: it lists
   each spot off the object with the projector pixels that sent it.
6. In the show file: `outline_surface(id, source, projector_outline)` writes the whole surface,
   the outline's bounding box as the warp and the outline as a window mask in it. Content drawn
   black towards its corners (a round motif in a square) keeps the last pixel or two of a
   corner from showing, whatever the mask does.

Tiny details (a switch rocker of 3x8 camera px) are below what any map resolves: place them by
proportion inside a verified parent quad.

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
   then `snap grey_photo.png --settle-ms 8000 --frames 5`; the same with `outline.png` and
   `lit_photo.png`. Every lab photo reopens the camera, and a phone sends a spinner for 5 to 8 s
   after each open, so settle 8000 ms; check each photo's mean brightness before using it.
3. `line_offsets(lit_photo, grey_photo, cam_polygon)` gives each side's error in camera px
   (positive: the light landed outside the object). Keep its `reach` at 3.5 to 4: at 10 it
   locked onto a neighbouring moulding and asked for bogus 17 to 23 px nudges. For a curved
   outline, `curve_offsets(lit, grey, cam_points)`. Read the lit photo too.
4. Nudge: move each side by its error (about 3 projector px per camera px, or map the corrected
   camera line through the face's homography and intersect again), rebuild the outline, repeat.
   A curved outline: `nudge_curve(proj_points, offsets, k)`. Stop when every side is within about
   2 camera px, or after three rounds; report any side that will not converge rather than hiding
   it. Measured on the rig: before any nudge the median side was 0.69 camera px off (worst 4.2);
   after one nudge 32 of 33 sides were within 0.9.
5. `{"kind":"clear"}` to take the pattern down.

At a depth edge (a door's free edge) or on a near-black surface the reading flips sign from
photo to photo (by 1.4 and by 4 camera px on the rig), because half the line lands on another
surface or nothing comes back: take the midpoint and judge from a 5x crop by eye. Check that
the lit and grey photos have the same mean brightness give or take a few levels; a spinner or a
person in one of them makes nonsense offsets.

### The camera moves, and what else the rig taught the check

The check measures the light where it lands now, but it measures it against edges you typed in
the scan's camera pixels, and a phone on a stand does not stay put. An hour after a scan it
had drifted (+1.7, +0.9) camera px. The signature: every left side reads about 2 px in, every
right side 2 px out, tops and bottoms the same way by less. Nudging by that makes every
surface wrong by 5 projector px in the same direction. So, every round:

```python
scan_at, now_at = gray(scan + '/camera.png'), gray('photos/loop/grey1.png')
dx, dy, n = camera_shift(scan_at, now_at, [(a, b) for a, b in snapped_sides])   # 26 edges on the rig
moved = lambda p: (p[0] + dx, p[1] + dy)
lit_at = gray('photos/loop/lit1.png')
for name, (a, b, centre) in sides.items():
    k = end_offsets(side_samples(lit_at, now_at, moved(a), moved(b), moved(centre)))
    # None: the line was not seen. (ka, kb): camera px, + = outside, at the side's two ends
```

Then rebuild each side with `adjusted_line(a, b, centre, k)` (scan camera px), carry it to
projector px through the face's homography, and intersect neighbours for the corners. Keep the
accumulated `k` per side in a file (`adj.json`) so a later refit uses it. More that held:

- **Measure the two halves of a side.** A line can land right at one end and 2 px off at the
  other (a corner carried through the wrong plane). `end_offsets` gives both ends; moving the
  whole side by its median leaves it slanted for ever.
- **Outlines that share an edge go in separate pictures.** Two neighbours' lines on one edge
  merge into one fat line and both read wrong. Split the outlines into two or three sets in
  which no two touch, one photo each, with one grey photo before and one after.
- **Take the grey photo with the outline photos**, seconds apart, and check their means agree.
  The grey photo is also where `camera_shift` and any re-snapping of pale objects happen.
- **A white object over-exposes** (255 under grey 40): the line's reading on it did not move
  when the line did. Don't nudge from it. Trust the snapped outline and the map, and judge by
  eye on a difference picture: `(lit - grey) x 5`, cropped and enlarged, the outline drawn on.
  Dropping the field to grey 15 for those objects helps the camera, not the method.
- **A surface the projector grazes cannot be placed.** Along a wardrobe's top, 20 projector
  rows landed in 6 camera px, and the outline's line fell on the wall behind. No fit finds that
  edge; keep 20 px dark on both sides of it and design nothing that needs it.
- **A face that runs out of the projector's picture** ends at the frame, not at its own edge.
  That side snaps beautifully (it is a hard light edge) and means nothing: clamp it to the
  frame (2 px inside), and never use it for a vanishing point.
- **The floor is about half a camera px**, 1.5 projector px. Sides at depth edges repeat only
  to about 1.5 camera px. After two rounds on the rig: 26 of 33 sides within 0.5 camera px,
  the door's free edges within 1.4; a third round moved nothing.
- Readings from 11 of 126 outline points are not a measurement. Require a third of a curved
  outline's points, or 5 samples on a side, before nudging.

A new scan with a moved camera invalidates every camera coordinate you typed, but not results in
projector px. Carry rough camera lines across with an affine fitted to six or so points you can
find in both photos, then snap them again.

## What went wrong on the rig, and the tell for each

- **Coarse readings poison a fit.** In dim parts of a scan thousands of camera pixels decode to
  the centre of one coarse stripe (5,806 camera pixels all reading projector (64, 384)).
  Before fitting, count how many camera pixels share each projector value (rounded to 0.1 px)
  and drop every value shared by more than 30. On the rig 251,277 readings became 182,860 and
  every face then fitted at 0.5 to 1.1 px rms, where some had been 30 to 43.
- **A rough polygon that takes in a second surface.** `face_h` then does not recover by
  trimming. Start it robustly: 300 random draws of four pairs, count the pairs within 3 px,
  refit on the best draw's inliers at 4, 3 and 2.5 px. The share of readings on the plane is
  worth printing (59 % and 88 % on two doors): a low share says the polygon is too generous.
- **The frame, taken for an edge.** A side that snaps beautifully (0.22 px rms over 226
  samples) can be the edge of the projector's picture, not of the object. Carried to
  projector pixels it is a straight line within about 25 px of the frame along its whole
  length, and it is not parallel to the object's other uprights. Clamp such a side to 2 px
  inside the frame, and leave it out of the wall check and of any vanishing point.
- **Two mouldings.** A side with rms over 1 that starts on a panel's outer moulding and ends
  on the inner one. The second tell: print how far every upright of one face leans, side by
  side. Edges of one plane lean alike, give or take the perspective; one that leans 71 px
  where its neighbours lean 10 to 18 is on the wrong moulding.
- **Reach.** Lines typed from a 3x or 4x ruler crop are good to about 2 px: reach 4 for free
  edges, 3 beside mouldings, 2 for a switch plate.
- **A close-up scan through a phone camera** needs `--coarse 4` (its sharpening eats the
  finest stripes). The pairs then fit at about 7 px rms, which is the coarse steps and not an
  error: the snapped sides carry the accuracy (0.3 px, and the wall check agreed within 1).

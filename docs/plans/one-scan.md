# One scan, finished surfaces: how it should work

A plan, not a description of today's lumap. The goal: press Scan once, touch nothing, and every door, panel, box face,
shelf front, frame and lamp is there as a surface. Sides sit on the real edges, corners where edges meet, flat things are
flat, round things round, sizes are in centimetres, and what lumap is not sure of is marked.

It was worked out on 2026-12-15 by eight studies, one for each stage, from the code and from saved scans of **one room, one
phone and one projector**. Nobody measured that room with a tape. Every number below needs a second room before a limit is
built on it. Each part is a task in `todo/`; this page holds what they share.

## The order inside one scan

```
1 Photos       one exposure, the patterns that help, spoiled pairs taken again
2 Stripes      direct light -> rough bits -> greys -> slide taken out -> an error on every reading
3 Depth, size  one rule and one lens bend -> planes -> where infinity is -> focal length -> centimetres
4 Planes       relief for every reading -> faces that count themselves -> creases and steps -> one solve
5 Edges        one clean photo in true light -> one line for each side -> corners from crossings -> kind of edge
6 Objects      faces that belong together -> small parts -> names -> what light does there
7 Surfaces     one drawing of the room -> the ten worth having -> four corners plus a cut-out
8 Proof        eight photos of coded light -> keep or undo -> spill -> "96 % proven"
```

Status, 2026-12-26: balanced coarsest Gray-code stripes (`graycode_balance.rs`) and the half-lit settle lead-in
(**Letting the camera settle**, continuing with a note if brightness keeps pumping) are implemented so the widest
stripe pair lights 45% to 55% of rows on 720, 768, 800, 1080, 1200 and 2160-row projectors; legacy unbalanced scans
still decode via `GrayCode::with_balanced_top(false)`. The half-lit white/black patchwork pair remains reasoned-only,
for rig comparison.

Status, 2026-12-29: carry-the-camera tag tracking and multi-view calibration (`tags-while-you-carry-the-camera`) are
wired across `lumap_vision::tags`, `lumap_vision::carry_tags` (including calm wall rendering capped under full
brightness), `lumap_vision::stereo_pose::solve_many` (Schur-complement multi-view bundle adjustment with one shared
lens, six pose numbers per view, free 3x4 projector matrix, Huber weights, and stray rejection),
`lumap_session::scan::walk_views` (background worker reading 4 pictures/s, small-to-large tag fallback, 2 s
hold-still auto-start), and the scan aiming and finish sheets. Physical rig verification of the walk remains pending.

Status, 2026-12-20: the first step of stage three is built (`depth-for-every-reading`, ADR 0010). One two-view rule and
one lens bend are fitted for the whole room in `lens::fit_from_scan_with_photo` and kept in `scan.toml`; every reading gets
a relief `k` with its error, readings that cannot be right are flagged (`ReliefMap::misread`), and the results show the
relief as **Grey by depth**. Nothing reads the flags yet: stage two's second pass (`one-second-pass`) is where they go.

Status, 2026-12-29: stage four's automatic plane finder (`planes-that-count-themselves`) is wired end to end through
`facets::Planes` (seed-based CAPE growing, cell labels `Plane` / `Curved` / `Mixed` / `Unread`, connected unread count,
and per-face residuals), `find::in_scan_with_planes` (geometry-first offers with non-overlapping colour patches after),
`scan::planes_job` (off-thread summary with the 60 % colour fallback), and the scan result sheet (**Found N flat faces,
M curved things and K places lumap could not read**, with per-face miss in projector px under **Scan details**).

Scanning again is built (`scan/rematch.rs`, `scan/rematch_surfaces.rs`): faces of the two scans are paired, a surface goes
with the face it lies on by the map from the face's old outline to its new one, a doubtful pair is asked, and what cannot be
matched stays and is named. Not built: carrying by the readings themselves when the camera stood still, which would be finer
than four corners, and the measured 95 % on the bench.

Written, not yet built or called by the app: how much a scan can know (`calib/trust.rs`, `judge`). It answers with one
enum, `Knows`: all of it, depth but not the tilt, single faces only, faces that nothing checks, one flat wall, nothing,
or "does not agree with itself". It also solves for where infinity is (step 3 of `depth-from-one-scan`). A flat wall or
a wrong focal length fits as well as the truth, so the misfit alone never decides: a flat wall is asked for first, and
a known depth must be sure, agree with each face's own photo edges, lie in front of the camera and survive the focal
length's own error. Two walls alone never give a known depth: level edges read wrongly on one of them fit just as well.
It takes a third face that turns another way, so that each face's edges are checked by faces of another direction. The
halves of one wall (a door in it is its own face) do not check each other. Level edges read wrongly in two of the three
directions at once, in a way that agrees, are still not seen.

Stages three and four lean on each other: planes first, depth second. The second pass (`one-second-pass`) comes after
stage two: it is the only place where extra photos are taken.

## Who owns what

Several studies found the same thing from different sides. Each is built once:

| Thing | Built in | Used by |
| --- | --- | --- |
| Exposure of each photo | `one-exposure-for-all-photos` | everything |
| Where the middle of a pixel is | `scan-planes-fitted-properly` | everything |
| Direct and bounced light | `direct-light-decides` | `light-layers`, `outline-from-the-shadow` |
| Sub-pixel stripe reading | `read-the-greys` (`graycode_softread.rs`, `focus.rs`) | planes, edges, lens fit, close-ups |
| Error of a reading | built: `reading_error.rs`, ADR 0013; used by wall fit, finder, lens/relief, local maps, snap, unsure | planes, edges, sizes, proof |
| The room's two-view rule and the lens bend | `depth-for-every-reading` (built: `lens::fit_from_scan_with_photo`, `TwoViewRule`, `ReliefMap`) | stages three to eight |
| Room `up` and per-face `level` rays | `straight-on-by-the-rooms-own-edges` (`calib/directions.rs`) | planes, squaring on the wall, focal estimation |
| Phone camera lens learning | `the-phones-focal-length` (built: `calib/focal.rs`, `stereo_pose.rs`, `scan/room3d.rs`, `trust_ui.rs`, ADR 0021; `directions.rs` reuses `from_right_angle` and `combine`) | depth from one scan, sizes, trust verdicts |
| Camera and projector in 3D | `depth-from-one-scan`; from two scans `stereo_pose.rs` | planes, sizes, touch |
| Flat against curved | `flat-or-curved-the-readings-decide` | planes, proof |
| The line of a side, its error and its rivals | `one-line-for-each-side` | corners, solve, proof |
| Edge between two faces | `creases-and-steps-meet-exactly` (core built: `facets/joins.rs`, `room_model/creases.rs`, `depth::from_joins`, `outline_surface::guard_with_joins`, ADR 0023) | solve, objects |
| The solver | built: `one-solve-for-the-whole-room` (`planes/{relations,solve}.rs`, `room_model/{lines,rules,solve,planes}.rs`, `align/surface.rs`) | surfaces, proof, corrections by hand |
| What belongs to what | `object-tree` | names, cut-outs, choice of surfaces |
| What is kept on disk | `one-model-of-the-room` (`room.toml`) | every screen, every rescan |
| Extra photos | built: `one-second-pass` (`second_pass.rs`, `second_pass_render.rs`, `second_pass_run.rs`) | clipped, coarse, glowing, step and undecided-plane cells |
| One more look prompt & phone photo door | `one-more-look-only-when-it-helps` (`next_look_decide.rs`, `next_look_ui.rs`, `web/photo_upload.rs`) | scan results, `phone-page-is-a-camera`, phone filming |
| Is it right on the wall? | `the-proof-pass` | score, spill, margins |
| A test room with known answers | `scan-bench`, the same room as `drawn-room-with-people` | every task here |

## What is built

- **Direct light decides** (`graycode_direct.rs`): a pixel counts as reached when the 8 to 64 px stripes switch it
  by over 4 times the noise on both axes and 3 of the 5 widest pairs swing alike; each bit is judged against the
  pixel's own direct and bounced light, and wide stripes flipped by bounced light are flagged as glow and left unread.
  The scan's trouble list names glowing areas (*lit by bounced light*). On the bench of a white wall lighting a side
  wall, the brightness rule read the whole side wall 128 px out and this rule reads none of it wrong, while the white
  wall reads as before. The direct light and the glow are saved with the scan (`direct.png`, `glow.png`,
  `scan/light.rs`), so after a reload too "not reached" means no direct light (a shadow that only glows from a
  bright wall is not reached, dark wood the projector lights is) and the close-up chooser sees the glow. A scan saved
  before them keeps the brightness rule. The bounced rest is not saved: nothing reads it.
- **Read the greys** (`graycode_softread.rs`, `focus.rs`): the rough bits place a pixel inside its band, then the
  grey of every pair, matched against the stripes smoothed by the tile's blur and slope, places it to a fraction of a
  projector pixel; a band's middle no longer carries an extra half pixel. Close-ups and careful scans use the same
  reader. On a synthetic wall with blur 2 px, exposure 1 % off and fresh noise per photo, at least 68 % of readings lie
  within 0.15 px with a mean shift under 0.05 px. Still to check: saved `room.scan` photos (under 0.8 px from their
  smooth patch) and a fine grid on a real wall, which need the rig.

- **Hold the picture still** (`steady.rs`, `steady_edges.rs`, `graycode_clean.rs`, `scan/data_steady.rs`): every stripe pair
  gets a smooth 64 px node slide field tied to the white photo frame. Round 1 checks Evidence B (`P_k/g + Q_k/h` against
  `white + black`) and splits a pair into separate pattern and inverse fields only when bar-interior shifts diverge by over
  0.2 camera px. Round 2 extracts Evidence A stripe zero-crossings at least 8 camera px from depth jumps using a
  leave-one-pair-out local plane, solves jointly with Tukey IRLS and bending regularization, re-decodes only when a field
  changes by over 0.02 camera px, and warps accepted colour stripe pairs before building the clean photo. Held-out
  observations must improve by at least 10 %; otherwise the photos stay untouched with a quiet note in scan details, and
  `scan.toml` records per-pair field sizes (`pair_shifts_px`, `pairs_split`, `rounds`, `evidence_a_edges`). Still to check
  by hand on the rig: saved-scan edge correlation under 0.2 on the two original tapes and two new tapes, plus before/after
  bench timing.
- **An error on every reading, first part** (`reading_error.rs`, `graycode_error.rs`): every reading the
  decoder makes gets two errors (across and down, projector px) and a chance of being plain wrong, saved as
  `cam2proj-error.png` beside `cam2proj.png` (`scan/light.rs` carries it through reload, shift, turn and
  close-ups). A reading the greys placed gets its fit's error, `sigma^2 = s / (A^2 * sum(w m'^2))`, with each
  pair's noise widened where the sum rule misses by over three of its sigmas, `s` the fit's remainder when
  clearly over one, and a floor per 32 px tile for how far readings stray from a plane through their
  neighbours; a band reading gets `sqrt((W^2 + S^2) / 12)`, an edge `max(1, S / sqrt(12))`, per axis. The
  chance wrong combines the bits whose flip would move the reading far (flipping Gray bit `b` mirrors it about
  that bit's edge), the fit's own chance of a place over 2 px away and "no neighbour agrees". A reading the median filter, an earlier
  scan or a close-up replaced falls back to its band, as does a scan saved before. *Snap to edges*
  weighs by it. `ScanData::build_with_light` (called by `workers::read`), `ScanData::load`,
  `ScanData::rebuild_with_corr`, and `ScanData::shifted` all hand `cam2proj-error.png` (after
  `forget_moved` or `remap`) into `ScanData::derive` -> `screen::wall_with_errors`,
  `find::in_scan_with_planes`, `ReliefMap::from_corr_with_errors`, and `depth::steps_with_errors`
  (falling back bit for bit to band weights on scans without errors or `KIND_OLD` pixels). Only the
  merge and room-wide solve still need follow-up. Still to build: noise per pixel from the spread of
  the frames
  (`camera.rs` drops it), the field's error from `hold-the-picture-still`, the 2 % line-rule check, frames
  finer than one level, and the "unsure" picture.
- **Check each pair and shoot it again** (`scan/verify.rs`, `verify_math.rs`): after every stripe pair the sum rule
  `e = (P/g + Q/h) / S - 1` is checked on a thumbnail; at 15 % over at least 2 % of the lit view the shape of `e` names a
  late photo (repeat, wait longer), a nudged camera (under 1 px carry on, up to 4 px correct the later photos, more start
  the stripes over), a change in the room's light (black and white again, nearest in time kept) or something in the light
  (repeat). Two repeats a pair, eight a scan; over a third failing turns the check off for the scan. The closing white
  and black are compared with the first. Pairs still off are handed on as `suspect_pairs`, and the scan sheet tells the
  person why it is taking photos again and what to do. In the studio a blob, a 2 px nudge at pair 12 and a late photo are
  each found and named, with no alarm in 20 clean runs. Still to check: walking through the light on the wall leaves no
  hole (try-out card `a-person-walks-through-a-scan`).

- **The scan bench, first third** (`lumap-vision/src/scan_bench/`): random rooms with depth, each drawn from one
  number, photographed with new noise in every frame, scanned by the real decoder and finder and scored against the
  known sides. `cargo xtask scan-bench` prints the table; run it before and after a change with the same numbers
  (`--help` lists the options, `--clean` leaves the camera's faults out). The test run scans three tiny rooms and
  guards only the easy one. Still to build: the faults a video stream adds, bounced light and gloss, more kinds of
  things, the saved baseline CI compares with, and the full-size nightly run. What it does not draw is listed at the
  top of `scan_bench/mod.rs`: a change to one of those cannot be judged by it.
- **The bench's real cameras** (`scan_bench/real.rs`, `film.rs`): `cargo xtask scan-bench --cameras all` photographs the
  same rooms at full size as a good webcam, a phone on its side, a phone upright, an action camera, a burnt wall and a
  dim projector in a lit room. It draws an exposure that follows the picture late, burnt light, a phone's tone curve,
  JPEG, noise that grows in the dark, a soft lens, black bars, glow, one bounce of light, a date stamp and uneven
  paint. For each
  camera the table gives the share of lit places read, the share of those that is fine (a band of 8 projector px or
  less), the share of readings wrong beyond their band, the faces found and the extras among the first six offers and
  among all twelve, and the corner error. A face half behind another thing is held against its part in sight. The last line
  holds the whole table, to lay two runs side by side. `--without jpeg,glow` leaves faults out to see what they cost,
  and `--photos FOLDER` writes what each camera saw. Judge a change to the scan by this table, not by the simple camera
  alone. The bench takes every photo once: it does not set the camera, wait, dim the light or repeat a photo.

- **A scan can be read again** (`scan/tape.rs`, `tape_writer.rs`, `taping.rs`): with *Keep this scan's photos* ticked,
  every photo goes on the disk on a thread of its own with its pattern, round, projector light, camera shift and
  camera settings; `ScanSession::read_again` puts them through the same `workers::read` as a scan, so the same lumap
  gives the same readings bit for bit and a changed one can be compared on a real room. Not kept: the frames a
  photo is the median of, and what extra cameras saw.
- **One clean photo in true light** (`response.rs`, `clean.rs`, `graycode_clean.rs`, `features/prepared.rs`,
  `align/measure.rs`): the decoder learns an 8-piece monotone brightness curve from half-lit stripe pixels and checks it
  with the swap test (excluding pixels above 245 and gating gradients by measured noise, with 4x3 local gamma strengths
  when pull varies by more than 0.3 px and a gamma 2.2 fallback under 200 usable edges). `Prepared` now exposes `f32`
  linear-light gradients in production builds (`Prepared::linear_grey`, `Prepared::from_linear_f32`,
  `Prepared::from_rgb16`), and `align::measure_with_response` measures edges in true linear light. `CleanPhotoBuilder`
  refines per-pair shifts with Gauss-Newton least squares on the image gradient, ignores shifts under 0.1 px, drops
  pairs over 4 px, skips clipped samples when tracking direct-light maxima, and saves the trimmed-mean 16-bit RGB
  `clean.png` when scan photos are kept (older scans fall back silently to `camera.png`). `ResponseInfo` round-trips
  through `scan.toml` with `to_camera_response()` and `error_with_pull()`. Still to check: saved `room.scan` swap-test
  pulls and white-box wall rim (try-out card on the rig).

## Build order

1. **Repairs that need no new method:** `scan-planes-fitted-properly`, `scan-finder-first-aid`, `scan-check-first-aid`,
   `cut-outs-sharp-as-the-projector`, `walkaround-stops-the-harm`.
2. **Yardsticks:** `scan-tape` (built), the first third of `scan-bench`.
3. **Better readings:** `one-exposure-for-all-photos`, `direct-light-decides`, `read-the-greys`, `hold-the-picture-still`,
   `honest-error-on-every-reading` (built; what uses it is `wall-fit-gets-the-scans-own-errors` and after), `check-each-pair-and-shoot-again`, `scan-shot-list`.
4. **Faces:** `depth-for-every-reading`, `planes-that-count-themselves`, `planes-with-three-numbers`,
   `creases-and-steps-meet-exactly`, `straight-on-by-the-rooms-own-edges`, `surfaces-in-true-perspective`.
5. **Sides:** `one-clean-photo-in-true-light`, `one-line-for-each-side`, `sides-carried-by-their-owner`,
   `corners-from-crossings`.
6. **The room:** `one-model-of-the-room` (its form first, with step 4), `one-solve-for-the-whole-room`, `object-tree`,
   `a-wall-minus-what-hangs-on-it`, `ten-surfaces-worth-having`, `the-room-appears-already-mapped`,
   `scan-again-and-keep-everything`.
7. **Proof:** `proof-light-with-a-code`, `the-proof-pass`, `proven-score`, `bumped-put-it-back` (built: guard
   spots kept with the scan, two dot photos, *Put it back*; see `docs/adr/0009-bumped-put-it-back.md`), `rim-light`,
   `margins-that-know-why`.
8. **True depth and size:** `know-what-kind-of-room-it-is`, `depth-from-one-scan`, `the-phones-focal-length`,
   `lenses-remembered`, `sizes-in-centimetres`, `one-more-look-only-when-it-helps`, `a-second-full-look`.
9. **The rest**, in any order.

`the-room-appears-already-mapped` can start on today's finder right after step 1. Each later step then only makes the same
screen better, and the person never waits for the whole plan.

## Facts every stage should know

- **The projector reshapes its picture here.** It is squashed to about 0.90 and leans by 2.4 to 3 degrees, worked out in
  three ways that agree. Any formula with a throw ratio or a plain projector lens fits well and is wrong by 17 to 25
  degrees. A good fit proves nothing by itself: compare with the photo's own level and upright edges.
- **The phone stands close to the projector**, 1/17 to 1/26 of the wall's distance. Depth from one scan is then 3 to 5 times
  weaker than in most sums (which take a fifth). The same closeness makes a depth error move the light less.
- **The lens bends by k1 = 0.026 to 0.035**, 25 to 30 camera px in the corner of the picture. Today's flat-wall fit says
  there is no bend.
- **The camera's picture slides** by about half a camera pixel from pair to pair, differently in different parts. Seen in
  both scans whose stripe photos were kept, and not in every scan. One shift for the whole picture does not repair it.
- **The exposure changes by up to a factor of two** inside one scan. White minus black in *saved* scans is wrong by as much:
  do not tune limits on old `white.png` and `black.png`.
- **Noise is not the limit.** It is under half a level. More frames bring little.
- **1 camera pixel is about 3 projector pixels.** Constants in camera pixels must grow with the picture's width.
- **2 px stripes are invisible** to a 720p camera. 4 px stripes placed a third of the readings in one scan and almost none
  in two others: try them, then decide.
- **No brightness curve helped.** A 2.2 curve made the sum rule worse in both scans.

## Edges worth lighting

What `lumap-vision::room_features` does, and why (2026-12-15). It feeds the **Library**'s list, the
lab, the phone and the room effects. `ledges-that-lean` is done with it.

- **Look in the photo, measure in the map.** The photo has the sharp edge, the stripes have the
  depth. The old finder looked at the photo carried into the projector's picture, where it is
  coarse, and only along exact rows and columns: a projector hung 4 degrees off had no ledges.
- **Segments at any angle** are grown from pixels whose brightness changes the same way, as LSD
  does (Grompone von Gioi and others, 2012). Its published code is AGPL, so this is written from
  the method, with the repository's own gradient. EDLines (MIT) and ELSED (Apache 2.0) follow a
  ridge instead, which is faster; speed is no problem here, once per scan.
- **Pieces of one edge are joined** when they lie on one line and the gap is short beside them
  (the proximity rules of perceptual grouping). A least-squares line through all the readings
  then gives both ends and the angle.
- **No vanishing points.** They would be 1 to 2 degrees wrong on the rig (below), and an edge
  measured by itself is better than that. Level and upright only sort the list.
- **A depth step decides.** A smooth face is fitted to the map on each side of the edge. Where the
  two disagree by 3.2 projector pixels or more, the room steps there. Where they agree and only
  the stretch changes, two faces meet. A step
  under 4.8 also needs a side that stands off the wall: an edge that runs along the
  stripes can be off by their width. Where nothing changes, it is paint or the lamp's shadow when
  the black photo shows it too, else the projector's shadow. Raskar's multi-flash camera (2004) tells them apart by the shadow a
  step casts; with one lamp beside the lens the map is the better witness.
- **What is not listed:** the border of the projector's picture, what its light does not reach,
  a second entry for the same edge. Out of focus, dim, slanted, painted or short ones are listed
  as less sure, with the reason.
- **Few.** At most six are offered first, and of two that run side by side (both sides of a
  door's frame) only the better one.
- **Clutter** is where many short edges run every way. Short edges inside it are not listed.

**Measured** on three drawn rooms with real depth (`lumap-vision::testroom`: shelves and a cabinet, a
doorway and a mantelpiece, a bare painted wall), with the projector turned 0, 4 and 12 degrees. The test
`real_edges_are_found_with_both_ends_and_nothing_is_invented` keeps it so.

| Of 18 edges worth lighting | Old finder | New, offered first | New, whole list |
|---|---|---|---|
| Found | 0 | 15 | 18 |
| Invented, nine rooms together | 10 | 0 | 57, each marked as less sure |
| Entries when turned 4 or 12 degrees | 0 | all of the above | all of the above |
| End error, 1920 px picture | - | 3 to 19 px, one at 43 | 3 to 19 px, one at 43 |

The three left out of the first list are the second side of a door's frame. The 43 px is the top of a
doorpost that the frame's own shadow crosses.

On 23 saved scans of real rooms the old finder listed 13 edges in all, in 6 scans, and none in the other
17. The new one offers up to 6 (`SURE = 6` in `crates/lumap-vision/src/room_features/mod.rs`) in each
and puts up to 10 more (`MORE = 10`) behind its button, with depth step limit `STEP = 3.2` px in
`crates/lumap-vision/src/room_features/evidence.rs`. Nobody has checked those against the rooms yet:
that needs the real rig (see `tryout/room-edges-judged-on-the-wall.md` to record real, false, missed,
and end-error counts before keeping or changing `STEP`, `SURE`, or `MORE`).

## Three rules

1. *Evidence beats neatness.* A wall is made square, two panels equal, a side straight, only if that moves the light by
   less than the readings can tell. An open door stays open.
2. *Planes first, depth second.* Splitting, fitting and creases never need the focal length. Centimetres do.
3. *Say what is not known.* No size without a known scale, no "aligned" for a side nobody saw, and always the reason.

## Dropped, and why

- **Edge, wireframe, plane and depth networks** as the measure: they guess where the scan can measure, and most may not be
  used in a product (research-only weights, AGPL code). A network may vote on what belongs together and what it is called.
- **Sine waves, colour-coded stripes, one-shot dots, single moving lines:** each needs steadier light, finer colour or more
  photos than a phone gives.
- **Making the camera and projector calibrate themselves from the light alone:** several answers fit equally well, and the
  textbook one was confidently wrong.
- **A 3D point cloud first, planes after:** one raw reading is good to about 5 cm in depth at this spacing.
- **A mesh for every surface:** it copies noise into flat walls and cannot share an edge exactly.
- **Snapping everything within 25 degrees to square:** it closes open doors.
- **One set of vanishing points for the whole room:** 1 to 2 degrees wrong on the rig.
- **Super-resolution and learned sharpening:** they invent the very edges that are being measured.
- **A phone's own depth sensor:** one maker's phones, and a second visit.
- **Any online service:** it would send pictures of somebody's home away.

## Read first

Patents that come near: merging pairs of regions by the smallest plane error (US9412040), unmixing video frames that show
two patterns (US11425358), correcting a projector from the show's own picture (US9659371, US12244977). The tasks name where
each matters. Hold patterns instead of mixing them, grow planes from seeds, and have the last two read by somebody who can
judge them before `projector-moved-seen-without-white` goes beyond a note on the screen.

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

Status, 2026-12-20: the first step of stage three is built (`depth-for-every-reading`, ADR 0010). One two-view rule and
one lens bend are fitted for the whole room in `lens::fit_from_scan_with_photo` and kept in `scan.toml`; every reading gets
a relief `k` with its error, readings that cannot be right are flagged (`ReliefMap::misread`), and the results show the
relief as **Grey by depth**. Nothing reads the flags yet: stage two's second pass (`one-second-pass`) is where they go.

Scanning again is built (`scan/rematch.rs`, `scan/rematch_surfaces.rs`): faces of the two scans are paired, a surface goes
with the face it lies on by the map from the face's old outline to its new one, a doubtful pair is asked, and what cannot be
matched stays and is named. Not built: carrying by the readings themselves when the camera stood still, which would be finer
than four corners, and the measured 95 % on the bench.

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
| Error of a reading | `honest-error-on-every-reading` | planes, edges, sizes, proof |
| The room's two-view rule and the lens bend | `depth-for-every-reading` (built: `lens::fit_from_scan_with_photo`, `TwoViewRule`, `ReliefMap`) | stages three to eight |
| Room `up` and per-face `level` rays | `straight-on-by-the-rooms-own-edges` (`calib/directions.rs`) | planes, squaring on the wall, focal estimation |
| Camera and projector in 3D | `depth-from-one-scan`; from two scans `stereo_pose.rs` | planes, sizes, touch |
| Flat against curved | `flat-or-curved-the-readings-decide` | planes, proof |
| The line of a side, its error and its rivals | `one-line-for-each-side` | corners, solve, proof |
| Edge between two faces | `creases-and-steps-meet-exactly` | solve, objects |
| The solver | `one-solve-for-the-whole-room` | surfaces, proof, corrections by hand |
| What belongs to what | `object-tree` | names, cut-outs, choice of surfaces |
| What is kept on disk | `one-model-of-the-room` (`room.toml`) | every screen, every rescan |
| Extra photos | `one-second-pass` | clipped, coarse, glowing and undecided places |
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

- **An error on every reading, first part** (`reading_error.rs`, `graycode_error.rs`): every reading the
  decoder makes gets two errors (across and down, projector px) and a chance of being plain wrong, saved as
  `cam2proj-error.png` beside `cam2proj.png` (`scan/light.rs` carries it through reload, shift, turn and
  close-ups). A reading the greys placed gets its fit's error, `sigma^2 = s / (A^2 * sum(w m'^2))`, with each
  pair's noise widened where the sum rule misses by over three of its sigmas, `s` the fit's remainder when
  clearly over one, and a floor per 32 px tile for how far readings stray from a plane through their
  neighbours; a band reading gets `sqrt((W^2 + S^2) / 12)`, an edge `max(1, S / sqrt(12))`, per axis. The
  chance wrong combines the bits whose flip would move the reading far (flipping Gray bit `b` mirrors it about
  that bit's edge), the fit's own chance of a place over 2 px away and "no neighbour agrees". A reading the median filter, an earlier
  scan or a close-up replaced falls back to its band, as does a scan saved before. Nothing weighs by it yet:
  stages three to five still read `band`. Still to build: noise per pixel from the spread of the frames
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
  guards only the easy one. Still to build: the faults a video stream adds, bounced light, gloss in the random rooms, more kinds of
  things, the saved baseline CI compares with, and the full-size nightly run. What it does not draw is listed at the
  top of `scan_bench/mod.rs`: a change to one of those cannot be judged by it.

- **A scan can be read again** (`scan/tape.rs`, `tape_writer.rs`, `taping.rs`): with *Keep this scan's photos* ticked,
  every photo goes on the disk on a thread of its own with its pattern, round, projector light, camera shift and
  camera settings; `ScanSession::read_again` puts them through the same `workers::read` as a scan, so the same lumap
  gives the same readings bit for bit and a changed one can be compared on a real room. Not kept: the frames a
  photo is the median of, and what extra cameras saw.

## A sharp reflection (decided 2026-12-22)

*Direct light decides* takes light that switches with 8 to 64 px stripes for direct light. That is right for light
bounced off a wall, which is smooth, and wrong for a glossy side that mirrors the stripes. The bench room for it is
`Room::cupboard` (`scan_bench/room.rs`): a white cupboard whose side, a strip about 15 camera pixels wide, mirrors the
wall beside it. The question was what should catch it: the glow check, or another set of stripe pairs.

The numbers are from a throwaway copy of the decoder in Python, without its sub-pixel step, not from lumap. The side has
772 camera pixels in the light and a gloss of 0.35; wrong is over 8 projector px off. "Lost" is what a rule takes from the
17,373 readings of the wall in the same photos.

| Rule | Side: read | of them wrong | Wall: lost |
| --- | --- | --- | --- |
| The same side matt, today's rule | 772 | 2 | - |
| Today, and the glow check as it is | 394 | 220 | 0 |
| The glow check without its "enough bounced light" gate | 326 | 214 | 3,171 |
| Direct light from the 8 and 16 px stripes only | 394 | 205 | 2 |
| Direct light from the 8 to 256 px stripes | 394 | 220 | 0 |
| **A wide stripe far from its edge must swing like the rest** | 265 | 106 | 2 |

- **Not the glow check.** The mirrored light is counted as direct, so no bounced rest is left (0 of 255 in the middle)
  and the check never looks there. Looking everywhere costs a fifth of the wall at this size and catches next to nothing.
- **Not another set of pairs for the direct light.** Wider ones change nothing, finer ones hardly anything, and the
  finest are what a soft lens loses first.
- **The swing check.** Where the paint's light and the mirrored light disagree on a stripe, that pair swings by their
  difference and the others by their sum. On plain paint a wide pair swings less only close to its own edge. So: a
  pair of 32 px or wider that swings under three quarters of the direct light, over 12 projector px from that pair's nearest
  edge at the place read, makes the reading unsure. On a plain wall it cost nothing up to a lens blur of 7 px, and at
  11 px a third of the few readings left.
- **What it leaves** are readings where the mirrored light swamps the paint, or agrees with it on every stripe. One pixel
  cannot tell those from direct light. Their neighbours can: a mirrored picture runs the other way.

It marks a reading unsure and does not remove it: where the paint is brighter than the reflection the reading is right and
the swings look the same. Not built: `wide-stripes-swing-alike`.

## Build order

1. **Repairs that need no new method:** `scan-planes-fitted-properly`, `scan-finder-first-aid`, `scan-check-first-aid`,
   `cut-outs-sharp-as-the-projector`, `walkaround-stops-the-harm`.
2. **Yardsticks:** `scan-tape` (built), the first third of `scan-bench`.
3. **Better readings:** `one-exposure-for-all-photos`, `direct-light-decides`, `read-the-greys`, `hold-the-picture-still`,
   `honest-error-on-every-reading`, `check-each-pair-and-shoot-again`, `scan-shot-list`.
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
17. The new one offers 6 in each and puts 10 more behind its button. Nobody has checked those against the
rooms yet: that needs the rig.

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

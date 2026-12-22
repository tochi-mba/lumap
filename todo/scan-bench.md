---
id: scan-bench
title: Random drawn rooms with known answers tell whether a change made scans better
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/scan/closer/mod.rs, .claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/shift.rs, crates/lumap-session/src/follow.rs, crates/lumap-vision/src/align/tests.rs, crates/lumap-vision/src/studio.rs]
depends: []
added: 2026-12-15
---
Nothing in this pipeline can be judged without it, and its first third is enough to start: the 3D
room, new noise in every photo, the score. It shares its room with drawn-room-with-people: whoever
comes second adds to the first one's.

Weak points.

**It is not part of the scan [code].** The check works only on surfaces that already exist, when
somebody presses a button or the lab asks. Found surfaces are never proved. The close-up pass is
off by default too (`scan_closeups: false` in `settings.rs`), although the comment at the top of
`closer/mod.rs` says it is on.

**The object's edge is the weak half [real].** From the saved wall-check photos of two runs on one
phone camera (1280x720, outlines of level 255 on grey 40):

| | Run A | Run B |
| --- | --- | --- |
| Sides usable | 20 | 5 |
| Width of the line in the photo, at half height | 1.75 camera px | 2.5 camera px |
| Line: scatter of one sample about a straight line | 0.11 px | 0.12 px |
| Line: two halves of the same side's samples differ by | 0.02 px | 0.03 px |
| Object's edge: scatter of one sample | 0.22 px | 0.38 px |
| Object's edge: same edge in two photos minutes apart (one common shift removed) | 0.33 px, worst 1.4 | 0.63 px, worst 0.8 |

Noise in those photos: 1.2 to 2 levels a pixel, and the whole picture drifting 0.7 to 1.6 levels
between photos. 69 % of the picture read below level 30 under the grey 40 field, so the edge is
being looked for in the dark. That explains the rig note in `fitting.md` that a third round moved
nothing: the light was right, the edge it was compared with was not.

**A thin line fails at depth edges [sim, and seen on the rig].** Part of the line misses the
object and lands far away, so its middle is pulled inwards. `fitting.md` reports readings there
flipping by 1.4 to 4 camera px. See the table in section 2.

**The edge is measured in the photo's own brightness scale [code, sim].** `Prepared::grey` uses
the gamma-coded photo. A blurred edge between a light and a dark thing then appears 0.15 to 0.3 px
too far towards the dark side. The same holds for every other stage that snaps to edges.

**It proves "on an edge", not "on the right edge" [code].** `Settings::default` looks 8 px either
way for any edge (`Step::Either`). The skill's own rule, learned on the rig, is 3.5 to 4, because
a wider search locked onto a neighbouring moulding and asked for false 17 to 23 px moves.

**The correction trusts itself [code].** `tick_align` applies the full move and measures again.
`history` is shown on the sheet but never acted on: a round that made things worse is not undone.
No side is weighted by how well it was seen, and a corner between a measured and an unmeasured
side moves anyway.

**"Aligned" is too generous [code].** `Report::aligned` is `off == 0 && within > 0`. One good side
and three unseen ones pass, and auto mode stops there.

**Nothing checks spill in the loop [code].** `glare.rs` looks at stray light separately, above 12
% lift, and does not move a surface's side.

**Moved things are handled as one sideways shift [code].** `shift.rs` and `follow.rs` know no
turning, zoom or keystone. `shift.rs` is only tested to 0.6 px. `placed.rs` calls up to 4 camera
px (about 12 projector px on this rig) "not moved".

**Following a moved projector flattens curved surfaces [code].** In
`crates/lumap-session/src/follow.rs`, `evaluate_slide` and the manual re-fit below it both replace
a Bezier warp with a four-corner quad made from its outer corners. `apply_refit_shift` also clamps
each corner to the picture on its own, which bends a surface near the border.

**The synthetic room is too kind [code].**
- `box_on_wall` builds its box faces with the wall's own homography, so the box has no depth: no
  step, no hidden part, no shadow, no light landing behind.
- The noise depends only on the pixel and one seed, so it is identical in every photo and cancels
  in every pattern-minus-inverse.
- No compression, sharpening, changing exposure, lens bend, gloss or bounced light. Lag exists
  only in session tests, with a projector of 64x36.
- `align/tests.rs` paints its own photos and never goes through `photograph`.
- No test compares the surfaces found in a scan with the true ones.

---

The plan: Scan bench: random rooms with known truth, and a table CI guards.

What: Turn the synthetic room into a real 3D one with a phone camera's faults, make many random
rooms from seeds, run the whole pipeline on each, and compare with the truth.
Why: No test today can tell whether a change made surfaces better. Every other proposal from every
stage needs this to be judged. The user notices that versions stop getting worse. Gain: none by
itself; it makes all the others measurable.
How:
1. **3D room** (metres). Projector and camera are pinholes with a lens shift and one bend term.
   Things: wall, side wall, door with one or two mouldings, boxes on a table, open shelf, picture
   frame, disc, cylinder, near-black and glossy white items, plain and patterned paint. One ray
   per projector and camera pixel gives the hit point, then a shadow test between the two. Compute
   this map once a room: each photo is then a table lookup.
2. **Light.** Projector blur by distance from its focus; colour times light; one mirror bounce for
   gloss; bounced light solved once on a 32x18 patch grid.
3. **Camera faults, in this order**: lens bend, blur, exposure that follows the picture's mean
   with a delay and is slightly wrong per photo, read and shot noise **with a new seed every
   frame**, response curve, sharpening, clipping, then compression: 8x8 DCT with a quality table,
   and blocks that keep the previous picture when they changed little (how a video stream leaves a
   ghost of the pattern before). Then lag with jitter, and now and then a frozen frame.
4. **Random rooms** from one number: choose things, sizes, poses, paint, daylight and camera
   place. Reject rooms no camera could do. Keep every room that ever broke something as a named
   case.
5. **Truth**: each visible face's outline in camera and projector pixels, its size in cm, its kind
   of edge (colour, depth, frame, hidden), and what the projector lights behind it.
6. **Table**, one row per metric: sides found within 1, 2 and 5 camera px; corner error, middle
   and worst tenth; false surfaces a room; size error in %; spill width in mm; **share of sides
   called "proven" that really are within the stated distance**; share of bad sides marked unsure;
   photos taken. Also split by edge kind and by fault.
7. **Guard**: the baseline is a file in the repository. Compare the *same rooms* before and after.
   Fail when a metric drops by more than its allowance, or when more than two rooms that passed
   now fail. Raising the baseline is part of the change that earns it, like the coverage floors.
8. **Two sizes**: 12 small rooms (camera 320x180, projector 480x270) in the normal test run, and
   200 full-size rooms on demand and nightly through `cargo xtask scan-bench`, table printed to
   the job summary. Time [guess]: seconds for the small set in release, 20 to 40 minutes for the
   large. Debug builds may need the small set to run optimised.
Files: `crates/lumap-vision/src/studio.rs` becomes
`studio/{mod,scene,light,faults,rooms,truth,score}.rs` (old functions kept); new
`crates/lumap-vision/tests/scan_bench.rs`, `tests/bench/scan-baseline.toml`,
`xtask/src/scan_bench.rs`; `.github/workflows/ci.yml`.
Needs: nothing. Every stage gets a ruler.
Risk and fallback: tuning to the simulator. Guards: faults drawn from wide ranges, a held-back set
of seeds run only nightly, and `scan-tape`'s real scans as a second opinion. Start from the
measured figures above (noise 1.2 to 2 levels, drift about 1 %, blur 1.75 to 2.5 px wide).
Done when: the table prints for today's pipeline; turning the noise off, or giving the box no
depth, visibly changes it; a deliberately broken `snap` fails CI. On the wall: nothing to see.
Size: large (useful after its first third: 3D scene, fresh noise, score). Value: 5. Sure: 5.

What the other stages need from the room, so that a test cannot pass while the real rig fails:

- The projector's picture squashed (0.85 to 1.15), leaning (up to 4 degrees) and off to one side,
  as on the owner's rig; the camera at 1/5 to 1/30 of the wall's distance from the projector;
  pairs of scans where the camera only turned, where it moved, and where the projector moved.
- A picture that slides smoothly by 0 and by 0.45 camera px from pair to pair, an exposure of its
  own for each photo, blur that changes over the picture, one bounce of light, a brightness curve
  the test does not know, and compression that keeps a ghost of the picture before.
- Rounded corners, a shadow from a room lamp, prints, paints of equal brightness, gloss and things
  that glow.
- For planes a tiny version comes first: the readings made directly, with bands, misreads and
  holes, and no photos (`pinhole_room`).

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Note (2026-12-15, room-parts): A drawn room with real depth exists since room-parts: lumap-vision testroom.rs (shelves, a doorway, a bare painted wall; the projector may hang askew; judge() counts found, missed and invented edges). Start from it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-scan-bench.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576): 2026-12-22: the first third is built (lumap-vision scan_bench, cargo xtask scan-bench): rooms with depth, fresh noise, the score. Left, in order: a saved baseline CI compares the same rooms with, and proof that a broken snap fails; the faults of a video stream (compression ghosts, sharpening, lag, frozen frames, sliding picture, following exposure); bounced light, gloss, lamp shadows; side wall, mouldings, disc, cylinder, patterned and near-black paint; size in cm, spill in mm, honesty of proven; the nightly 200 full-size rooms; pairs of scans with something moved.

Note (2026-12-22, lumap-todos): The bench could not have seen either failure of the real scans (2026-12-22): it draws no burnt wall, no exposure that follows the picture, no compression, no glow and no light that fills only a tenth of the picture. Draw those first.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/bench-real-camera at d039d02a in the repository at the clone on the owner's PC (not pushed, not in PR 65). A bench of the scan on made-up real cameras: needs lumap-vision example scan_bench built; compares with base, writes photos to Downloads\lumap visuals\scan-audit\bench-cameras.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, lumap-todos): 2026-12-22 later: the bench draws six real cameras, on refs/heads/todo/bench-real-camera 77b46dc3 (tests never run; no base program existed to compare with). Rooms 1 to 4, share of the lit wall read: good webcam 99.3, phone sideways 96.8, phone upright 12.7, action camera 30.4, burnt wall 89.9, dim projector 99.5 per cent. Cause found by switching things off: few camera pixels plus a soft lens (a sharp lens lifts upright from 9 to 87 and the action camera from 11 to 95 per cent); compression, noise, glow, bounce and grain hardly matter. Fix first: the decoder's reach test on blurred fine stripes in graycode_direct.rs (the agent's untested guess: estimate_noise counts blurred stripes as noise). Today's finder finds 6 of 78 faces even where reading is near perfect: merge todo/finder and rerun. Burnt walls read coarsely. Photos: Downloads/lumap visuals/scan-audit/bench-cameras.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.

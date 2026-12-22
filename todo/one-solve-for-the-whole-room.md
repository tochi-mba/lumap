---
id: one-solve-for-the-whole-room
title: One solve makes every plane, edge and corner of the room agree
status: open
priority: 1
area: scan
files: [crates/lumap-render/src/software.rs, crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/align/surface.rs]
depends: [creases-and-steps-meet-exactly, one-line-for-each-side, planes-that-count-themselves]
added: 2026-12-15
---
One solver, not two. The first part brings the planes and the rules between them (parallel,
square, level), the second the shared lines that surfaces are cut from. A crease is never a free
line: it is where its two planes meet. A door open by one degree must stay open: the photo's level
edges may object to a snap.

The plan: One solve that makes planes perfect together.

What: All planes, creases and relations in a single fit, where a relation is used only if the
readings do not object.
Why: "Planes perfect": walls truly square, a box truly a box, door panels level, floor and shelf
level. Gives the sizes stage clean numbers. It also steadies weak faces through strong ones.
How:
1. Unknown: 3 numbers per plane, up to 40 planes; the readings of a plane are already squeezed
   into its 3x3 sums, so the fit is tiny (milliseconds).
2. Residuals: `(m - m_fit)` in those sums; crease against photo edge at both ends / 0.3 px;
   corners.
3. Relations, with the 3D of stage three: parallel and right angle, in degrees / 0.5; same plane;
   equal depth of a pair of shelves; upright and level from the main vertical direction.
4. Propose a relation when the angle is within 3 times its own error plus 2 degrees. Add one at a
   time, strongest first. Keep it if (a) the score rises by less than 9 and (b) no point of any
   face moves the light more than 0.3 camera px. Otherwise drop it and remember the true angle.
5. Finish with all kept relations at once, 5 rounds.
6. Say what was kept: "square to the wall" or "stands open by 4 degrees".
Files: new `crates/lumap-vision/src/planes/{solve,relations}.rs`.
Needs: `depth-for-every-reading` (done), `planes-that-count-themselves`, `creases-and-steps-meet-exactly`
and stage three's `m_inf`, focal length; scale for "equal depth". Without 3D: creases, same-plane
and photo edges only, which is still useful. Gives stage three its right angles back.
Risk and fallback: a crooked old wall: relations fail test (b) and are dropped one by one. An open
door is not shut: 1 degree over an 80 cm door is 1.4 cm, about 1.1 camera px with the camera 0.5 m
away at 2.5 m. Rule (b) refuses that. Where a lean cannot be seen, snapping it is harmless.
Done when: on the bench, boxes and rooms built square come out within 0.2 degrees, and a wall
built 3 degrees off stays 3 (within 0.5) in every room. On the wall: a grid runs round a box's
corner unbroken.
Size: medium. Value: 4. Sure: 4.

The plan: Shared lines: fit the room, not each surface.

What: Make the room's edges the unknowns. A door's right side and the wall's cut-out are one line;
a corner is where two lines cross. Fit all lines together, then cut the surfaces out of them.
Why: Removes the faults listed at the end. The user notices that nothing overlaps, no dark or
double line runs between neighbours, and corners are sharp. Gain [sim]: a 300 px side of which
each neighbour sees only a third. Fitted twice, the two disagree by 1.4 camera px (worst tenth
2.6) and an end is 0.9 px off (2.1). Fitted as one, 0.4 (0.8). For narrow faces [sim], a slab 200
by 50 camera px, worst corner in projector px, middle value of 300 tries:

| Readings on the slab | Fitted alone (8 numbers) | Through the shared crease (3) | And the camera's place known (1) |
| --- | --- | --- | --- |
| 120, all over | 1.5 | 1.2 | 1.2 |
| 40, all over | 2.7 | 1.7 | 1.3 |
| 30, middle only | 10 | 3.1 | 1.5 |
| 12, middle only | 21 | 4.9 | 1.8 |

(The guide reports 22 px of error when a neighbour's plane was stretched over such a slab [doc].)
How:
1. **Inputs**: edge points with an error `s_k` each, and a plane label, from the edge and plane
   stages. All in camera pixels with the lens bend removed.
2. **Unknowns**: for each line, an angle and an offset: `x cos a + y sin a = r`. A room has
   perhaps 30 to 100 lines.
3. **Data**: for each point, `(n . p_k - r) / s_k` with a Huber limit of 1.5. Neighbouring points
   are not independent: count one for every 3 px, and never let a side's own error fall below 0.3
   px until the proof stage has measured it.
4. **Same line?** Two pieces within 3 px and 1 degree over their shared length become one unknown
   if the total misfit (squared, in units of the error) rises by less than `2 ln(n)`, `n` being
   the number of points. That is the Bayesian rule: two fewer unknowns must pay for the extra
   misfit.
5. **Rules, only if the data agree**: (a) these sides run to one vanishing point, *per plane* (the
   rig showed that one for the whole room goes 1 to 2 degrees wrong [doc]); (b) two directions on
   a plane are square: `v1x v2x + v1y v2y + f^2 v1z v2z = 0`, measured from the picture's middle;
   (c) three lines meet at a box corner: `det[l1 l2 l3] = 0`; (d) twin panels have equal sizes on
   their plane. Each enters as a soft row. Keep it if the misfit rises by less than `k ln(n)` for
   the `k` unknowns it saves; otherwise drop it and write that down.
6. **Solve** by damped Gauss-Newton, dense Cholesky, 10 to 20 rounds. 200 unknowns cost about 3
   million multiplications a round: milliseconds [worked out, not timed]. The inverse matrix gives
   the error of each line, and so of each corner.
7. **Corners** are `l1 x l2`. A corner hidden behind a lamp is then as good as its two lines.
8. **To the projector.** One map `H` per plane, fitted to its readings. For a face `G` joined to
   `F` along crease `l`: `H_G = H_F + e l^T`. On the crease `l . x = 0`, so both faces send it to
   the very same projector points. Solve for the three numbers of `e`; when the camera's place in
   the projector's picture is known, only for its length.
9. **Depth steps.** In the projector's picture the front object's outline and the cut in the wall
   behind are one line: light that misses the box lands on the wall. The camera sees two lines,
   the box's edge and the shadow's. Use the box's, carried by the box's own `H`, for both.
10. Write the **same numbers** into both surfaces. `software.rs` (`covers`) already draws each
    pixel on an exactly shared edge once, so there is neither gap nor double light.
Files: new `crates/lumap-vision/src/room_model/{mod,lines,solve,rules,planes}.rs`; `lens.rs`,
`square.rs`, `facets/` (readings per plane) in the same crate.
Needs: edges as points with errors, not finished outlines; planes with their readings. Gives the
proof stage lines and errors to correct, and every proposal below its geometry.
Risk and fallback: two different edges 6 px apart taken as one (a door and its frame). The
same-line test catches it when the points are good. When they are poor, keep both lines, use the
one with more evidence and mark the side "check". Fewer than three good lines round a face:
today's snapped outline for that face, marked "guess".
Done when: on the bench's doors with panels and boxes, neighbouring sides differ by exactly 0, 90
% of visible corners are within 1 camera px, and hidden corners within 2. On the wall: light every
second surface white. No dark line and no bright line between neighbours.
Size: large. Value: 5. Sure: 4.

The faults:

- **The candidates are wrong, not just their order.** [scan] I copied the finder's method into a
  script and ran it on four saved scans whose shows were later mapped by hand (25 surfaces,
  leaving out those that fill the picture). Overlap is shared area over joint area; 1 is perfect.
- **Suggestions are ragged.** [scan] 46 of the 48 top suggestions are outlines of 63 to 418
  points. Nobody would accept one.
- **Neighbours do not share an edge.** [code] Every surface has its own four corners. Nothing
  links them, and `align/surface.rs` moves each alone, so a fix on one opens a gap to the next.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. `crates/lumap-vision/src/room_model/` exists (`mod.rs`, `build.rs`,
`model.rs` with `RoomLine`, `RoomPlane`, `RoomRule`, `RoomCorner`, and `validate.rs`); it has
no `lines.rs`, `solve.rs`, `rules.rs` or `planes.rs`, and there is no
`crates/lumap-vision/src/planes/`. Read what `build.rs` does before adding a solver beside
it. `align/surface.rs` moves each surface alone, as the faults say.
`depth-for-every-reading` is no longer on the list.

UI/UX. No new control.
- What a person notices: neighbouring surfaces share their edge exactly, so there is no dark
  line and no double-bright line between them, corners are sharp, and a grid runs round a
  box's corner unbroken.
- What the solve decided is said in plain words where the surface is listed, with the number
  for the expert on hover: "Square to the wall", "Stands open by 4 degrees". A door that
  stands open stays open.
- A side that needs a look says so: "Check this side: two edges are close together here"; a
  face fitted from too little says "A guess: drag the corners if it is off".
- Moving one corner of a shared edge by hand: decide and say what happens to the neighbour
  (it follows, with one undo step for both), since today each surface moves alone.
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- The words are text, not colour alone.
- Words to update: `docs/rig/scan.md`, `docs/rig/alignment.md`, `docs/plans/one-scan.md`,
  `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. A render test lights every second surface white in the made-up
room and finds no dark and no doubly lit pixel on a shared edge (`covers` in
`crates/lumap-render/src/software.rs` is why that can hold).

Split when taken. Two plans share this file, and the first line says they are one solver:
1. Shared lines: the room's edges as unknowns, the same-line test, corners as crossings, the
   same numbers written into both surfaces.
2. Planes and the relations between them (parallel, square, level), each kept only if the
   readings do not object, and what was kept said in words.
3. Dragging a shared corner by hand.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-one-solve-for-the-whole-room.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs planes-that-count-themselves; added to depends.

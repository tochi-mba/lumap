---
id: flat-or-curved-the-readings-decide
title: A bowed panel gets a curve only when the readings prove it
status: open
priority: 2
area: scan
files: [crates/lumap-core/src/warp/mod.rs, crates/lumap-session/src/outline_surface.rs, crates/lumap-app/src/editor/scan/align/run.rs]
depends: [planes-that-count-themselves]
added: 2026-12-15
---

One test of flat against curved, used by both: the smoothest mesh that explains the readings, and
the grid photo that proves it. Use the lens bend of depth-for-every-reading, not today's flat-wall
fit.

The plan: The smoothest mesh that explains the readings.

What: When no plane or round shape fits, fit a Bezier mesh to relief, as stiff as the noise
allows.
Why: Curtains, bowed panels, cushions, rounded walls. Must not make flat walls wavy.
How:
1. Only when the plane's leftovers are real: an 8x8 average of them shows a pattern (F-test 1 %)
   and it moves the light by over 0.5 camera px on 5 % of the face. At 0.5 m spacing and 2.5 m
   that is about 6 mm of bow, so ordinary walls stay four corners.
2. Fit **one** number, `k`, not two coordinates: `k = m.X + spline(s, t)` on the face's own frame,
   cubic, starting with 4x4 patches, with a bending penalty. Full stiffness is exactly the plane,
   so flat to curved is one smooth scale, and points cannot leave their line.
3. Stiffness: the largest at which the miss equals the known noise (chi-square per reading about
   1). No hand knob. If the noise is doubtful, hold back every fifth cell and take the best there.
4. Solve with capped losses; 16x16 patches are at most 361 unknowns, banded, milliseconds.
5. Never across a step or a crease: those split first. Holes follow the stiffness; a hole wider
   than two patches is marked unsure.
6. To projector px, then least squares to `BezierMesh` control points. Double the patches until
   the mesh is within 0.3 projector px of the fit, most 16 each way. Outer edge on the photo's
   outline.
7. Content spacing along the surface (length, not projector px) when 3D is known.
Files: new `crates/lumap-vision/src/mesh_fit.rs`; `crates/lumap-core/src/warp/mod.rs`
(`BezierMesh::fit`); `outline_surface.rs`; `follow.rs`, which today turns a mesh into four corners
when the projector moves (found by stage eight).
Needs: `depth-for-every-reading` (done), `planes-that-count-themselves`.
Risk and fallback: coarse scans cannot show the shape: chi-square is 1 already for the plane, so
the plane wins and that is right.
Done when: on the bench a flat wall never becomes a mesh in 200 rooms; a 3 cm bow on 1 m is drawn
within 0.5 camera px. On the wall: a ruled grid on a curtain looks even, and on a plain wall
ruled.
Size: medium. Value: 3. Sure: 4.

The plan: Flat and straight, from readings the scan already has.

What: Decide whether each face is truly flat from the thousands of scan readings on it, then
confirm all faces with one grid photo.
Why: "Planes perfect" needs a test, and a bowed panel drawn as flat shows as bent lines. No new
photos for the first part.
How: straighten the lens, fit the face's homography robustly (`facets`, `square::seen_with_lens`),
keep the leftovers. Average them on an 8x8 grid over the face; fit a quadratic; call it flat when
the quadratic lowers the squared error by less than chance would (F-test at 1 %) **and** its size
is under 0.3 camera px. What that means in depth: `dz = Z^2 * px / (f * b)`. With the camera 0.5 m
from the projector, 2.5 m from the wall and a focal length of 1000 px, 0.3 px is about 4 mm. The
grid photo (lines every 5 cm on each face) checks that lines fitted over a whole face are straight
within 0.3 px, and that its squares are square as far as the camera can tell. Verdicts: flat,
gently curved (offer a mesh), two faces (split at the crease).
Files: new `crates/lumap-vision/src/flatness.rs`; `square.rs`; `editor/scan/align/run.rs`.
Needs: lens from a flat wall (exists); the size stage for centimetres. Gives the fitting stage a
split or curve decision.
Risk and fallback: camera close to the projector: depth hardly shows. Then say "looks flat from
here". Few readings: no verdict.
Done when: on the bench a 10 mm bow on a 1 m panel is called curved and a flat one flat, 95 %
each, at that 0.5 m spacing. On the wall: the grid looks ruled on doors and boxes.
Size: small. Value: 3. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Added 2026-12-22 (to-do review).

Checked: `BezierMesh` is in `crates/lumap-core/src/warp/mod.rs`; `crates/lumap-session/src/outline_surface.rs`
and `crates/lumap-app/src/editor/scan/align/run.rs` exist; `mesh_fit.rs` and `flatness.rs` do not yet.
`depth-for-every-reading`, named under Needs, is done (`docs/adr/0010-depth-for-every-reading.md`).

UI/UX:
- The person sees a verdict per surface where the scan lists what it found: "Flat", "Gently
  curved" or "Two faces", in words. "Gently curved" offers one button, "Follow the curve",
  which turns the surface into a mesh; "Two faces" offers "Split it here". Neither is done
  without the click, and each is one undo step.
- When the camera stands too close to the projector to tell: "Looks flat from here." With
  too few readings nothing is said.
- The mesh made this way is an ordinary mesh: the person can still drag its points, and the
  card says "Shaped from the scan" until they do.
- The grid photo is part of the alignment check (`docs/rig/alignment.md`): the wall shows a
  ruled grid for a moment, so it is refused during a show and during blackout with the
  reason.
- No numbers in the main line; the bow in millimetres is in the details for the expert.
- Guide: `docs/rig/scan.md` (what the three words mean), `scan-details.md` (the tests and
  their numbers); `CHANGELOG.md` line; a `tryout/` card for the curtain and the plain wall.

Split when taken (the text holds two plans; the small one first):
1. `flatness.rs`: flat, curved or two faces from readings the scan has, with the bench.
2. The grid photo that confirms it in the alignment run.
3. `mesh_fit.rs` and `BezierMesh::fit`: the smoothest mesh, offered by "Follow the curve".
4. `follow.rs` keeps a mesh a mesh when the projector moves.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-flat-or-curved-the-readings-decide.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

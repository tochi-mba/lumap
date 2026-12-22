---
id: depth-from-one-scan
title: True depth and angles from one scan with one phone
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/depth.rs, crates/lumap-session/src/scan/data.rs]
depends: [planes-that-count-themselves, know-what-kind-of-room-it-is, the-phones-focal-length]
added: 2026-12-15
---
Never assume a normal projector lens: on the owner's rig the picture is squashed to 0.90 and leans
by 2.4 to 3 degrees, and a plain model fitted well and was wrong by 17 to 25 degrees. Depth from
two scans (stereo_pose.rs) is the second source; both must pass the two checks of
`know-what-kind-of-room-it-is`.

The plan: Where infinity is: four equations, no search.

What: Turn the two-view rule and two fitted faces into true 3D with one small set of linear
equations, with the projector left completely free. Then polish everything together.
Why: The faults listed at the end. Depth, angles and shapes from **one** scan with **one** phone.
The user notices that faces come out square and text is not squeezed. Gain [real]: wall and door
at 89 degrees instead of 17 to 25; projector numbers within about 1 % of two other routes, apart
from the axis height (4 %).
How: Straighten the lens first. Camera points `X = (x, y, 1)` from the picture's middle, divided
by half the width. Stage four's form: projector point `~ (S + e m^T) X`, `e` the camera's place in
the projector's picture, `S = [e]x F`, `m` three numbers per face.
1. Take `F`, `S`, `e` and `m_i` with its 3x3 error from stage four. Only one such rule in the app.
2. Take edge directions as vanishing points `v` (`straight-on-by-the-rooms-own-edges`): up for all
   faces, level for each face.
3. Each direction lying in a face gives **one linear equation**: `(m_i - m_inf) . v = 0`. Scale
   `v` to length 1, weigh by the error of `m_i` and of `v`. Two non-parallel faces with up and
   level each: 4 equations, 3 unknowns. The one left over is the check.
4. 3D, with camera focal `f` and `K = diag(f, f, 1)`: distance along the camera's axis is `Z = 1 /
   (s (m - m_inf) . X)`, a face's direction is `K (m_i - m_inf)`, and the angle between two faces
   is the angle between those. Fix the sign so that all `Z > 0`.
5. The projector is the 3x3 matrix `(S + e m_inf^T) K` and the point `e`. **Store that, not a
   focal and a turn.** Split it into focal, squash, lean and axis only for
   `projector-is-reshaping-the-picture`'s message.
6. Polish: unknowns `f` (held by its guess), k1, the two-view rule, `m_inf`, all `m_i`, up, one
   level angle per face. Residuals in units of their own error: readings against their face,
   readings against the rule, lines against their direction, right angles as a weak vote (1
   degree, dropped if over 3 errors). Loss `log(1 + r^2/9)`, starting wide and narrowing: 100, 30,
   10, 3. `stereo_fit.rs` has the matrix solve and the refinement loop; move them to one shared
   file.
Files: new `crates/lumap-vision/src/calib/{mod,upgrade,polish}.rs`; `stereo_fit.rs` (share the
solver); `depth.rs` `CameraPose`; `crates/lumap-session/src/scan/room3d.rs` (a third way to a
room: one scan); `scan/data.rs` is at 945 of 1000 lines, so a new `scan/calib.rs` there.
Needs: `depth-for-every-reading` (done) and `planes-that-count-themselves`, stage five lines,
`depth-for-every-reading` (done), `the-phones-focal-length`, `straight-on-by-the-rooms-own-edges` (done). Gives
stage four its `m_inf` and focal, stage seven the faces' true shape, stage eight its depths.
Risk and fallback: faces nearly parallel: the equations say so by their smallest eigenvalue; go
down the ladder of `know-what-kind-of-room-it-is`. Leftover of the fourth equation over 3 errors:
a wrong line or face; leave each out in turn, keep the set that agrees, else say "depth not sure".
A leaning wall or sloped ceiling: its level edges still hold, only "up lies in it" fails; drop
that equation.
Done when: in a test room with a *reshaped* projector (squash 0.90, lean 2.5 degrees, axis at 114
%), 0.5 px noise, 5 % misreads and the camera at 1/20 of the distance, faces at 90 degrees come
out within 1 degree and the projector matrix puts points within 1 px, in 95 of 100 rooms. The same
test with a plain-projector solver must fail. On the wall: a circle on the door and one on the
wall both measure round within 2 %.
Size: medium. Value: 5. Sure: 4.

The faults:

- **One scan gives no 3D at all [code].** Nothing turns one camera and one projector into depth.
  That is the normal case: one phone.
- **The projector is taken for a plain lens [code].** `stereo_fit.rs` `views` gives the projector
  one focal length, its middle column fixed, its axis free only up and down. The real one needs
  three more numbers (below). Its tests use the same plain projector, so they cannot see this.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Added 2026-12-22 (to-do review).

Checked: `crates/lumap-vision/src/calib/` exists already; read it before adding `upgrade.rs`
and `polish.rs`. `CameraPose` is in `crates/lumap-vision/src/depth.rs`. Of the tasks named
under Needs, `depth-for-every-reading` and `straight-on-by-the-rooms-own-edges` are not on
the list any more and have ADRs (`docs/adr/0010-...`, `0001-...`), so they are done;
`the-phones-focal-length` and `projector-is-reshaping-the-picture` are still open.

UI/UX: the person does nothing new; one scan with one phone now gives depth. What they
notice: faces come out square. What must be written for them: when the equations disagree
the scan result says "Depth not sure" with a reason and a next step in plain words ("The two
walls are nearly side by side, so depth cannot be told. Include a corner of the room in the
picture and scan again."), where the scan lists what it found (`crates/lumap-app/src/editor/panels/scan/`). The
projector's split into focal, squash, lean and axis is shown only in the expert's details
(`docs/rig/scan-details.md`), never as the main message. Nothing here runs during a show.
Guide: `docs/rig/scan.md` loses any line that says depth needs two scans.

Done looks like, added: besides the bench in the text, a session test runs a made-up scan
through the real scan path (`crates/lumap-session/src/scan/room3d.rs`) and finds a room with depth from one scan;
the "depth not sure" sentence is asserted in a UI test with a fake scan of two parallel faces.

Split when taken (this is more than one change):
1. `calib/upgrade.rs`: the four equations and the check, with the bench test.
2. `calib/polish.rs`: the joint refinement, sharing the solver with `stereo_fit.rs`.
3. `scan/room3d.rs` and a new `scan/calib.rs`: the one-scan room reaches the app, with the
   message and the docs.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-from-one-scan.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs the-phones-focal-length; added to depends.

Note (2026-12-22, w4/know-what-kind-of-room-it-is): calib/trust.rs (written 2026-12-22, not built: docs/plans/untested/know-what-kind-of-room-it-is.md) already fits each face's relief plane and solves the linear equations of step 3 for where infinity is, in camera rays (Trust::infinity). Build upgrade.rs on that solve instead of writing it again. `judge` never calls a room with two faces known (nothing checks their level edges), so the 95 of 100 rooms here need a third face or another check.

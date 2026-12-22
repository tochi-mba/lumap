---
id: planes-with-three-numbers
title: Small and dark things get a true flat face from a dozen readings
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/doubt.rs, crates/lumap-session/src/scan/surface/mod.rs, crates/lumap-session/src/scan/data.rs]
depends: [planes-that-count-themselves]
added: 2026-12-15
---

The second part is the same idea from the walkaround's side: several looks at one face are added
to one plane.

The plan: Three-number planes, few readings, and an honest error.

What: Fit each face with 3 numbers, fall back step by step to fewer, and work out from the fit
itself how wrong the corners may be.
Why: Small and dark things have few readings. Corner error over a 90 px patch, middle / worst
tenth, projector px [real], judged against the 8-number fit of the whole face:

| Readings | scan A: 3 / today's 8 | scan B | daylight scan |
| --- | --- | --- | --- |
| 8 | 2.1 / 7.7 against 7.0 / 95 | 1.1 / 4.0 against 2.4 / 17 | 2.2 / 7.0 against 17.8 / 230 |
| 12 | 1.7 / 6.5 against 4.6 / 75 | 0.9 / 3.4 against 1.6 / 11 | 1.9 / 4.9 against 12.2 / 179 |
| 40 | 1.0 / 4.6 against 2.0 / 18 | 0.8 / 3.1 against 0.9 / 6 | 1.2 / 3.1 against 4.7 / 133 |

(The 8 numbers here were already fitted the good way of `scan-planes-fitted-properly`.)
How: treat it as one fit with a starting belief instead of cases. `m` minimises `sum w (k - m.X)^2
+ (m - m0)^T P (m - m0)`:
- `m0` = the plane of whatever it stands on or hangs on; `P` allows a free offset within 30 cm and
  a small lean (5 degrees) when 3D is known, otherwise a weak pull only.
- Many readings: the belief vanishes. 3 to 12: it steadies the lean. 1 to 2: only the offset
  moves. None (a switch, a dark plate): it is the parent's plane, marked "placed by the photo
  only".
- Error: `C = (sum w X X^T + P)^-1`; at a corner `sigma = g sqrt(X^T C X)`, in camera px. Add the
  edge stage's error. Quote twice that.
- Readings from just outside the outline are used only to say which side of the edge they are on.
Files: `crates/lumap-vision/src/planes/fit.rs`; `doubt.rs` (new reason "plane not sure", with the
box to read closer); `scan/surface/mod.rs` `Seen` (the sentence a user reads).
Needs: `depth-for-every-reading` (done), `planes-that-count-themselves`, outlines. Gives: expected error
per corner to proof and to the close-up pass.
Risk and fallback: a wrong parent. If the few readings sit over 3 sigma from the belief, drop it.
Done when: on the bench, 12 readings on a 10x10 cm plate 2 cm off the wall give corners within 1.5
projector px in 90 % of cases, and the quoted error holds in 90 to 98 %. On the wall: a light
switch frame sits on its switch.
Size: small after `depth-for-every-reading`. Value: 5. Sure: 5.

The plan: A flat thing has three numbers.

**What:** once the places of camera and projector are known, fit each flat face as a real plane in
the room.
**Why you would notice:** corners land on corners, also on faces the camera read only in part;
square things are square; one measured length gives every size in centimetres.
**How:** every pixel the scan read now gives a point in space (the camera's line and the
projector's line crossed). For each found region fit `n . X = 1` by least squares on projector
pixels, strays dropped: three unknowns. That face's camera-to-projector map follows from the
plane, `K_p (R + t n^T) K_c^-1`, so its corners are still measured in the sharp photo and only
carried across by the plane. Two neighbouring planes cross in an exact line: use it as their
shared edge. Proportions come from the plane, not from a guess that the thing is a rectangle. Try
"parallel to the wall", "square to the wall" and "upright", and keep each only when the error does
not grow by more than chance. Where the plane fits worse than today's eight-number fit by the same
test, the thing is not flat: keep today's result.
**Files:** new `lumap-vision/src/planes3d.rs`; `lumap-session/src/scan/{data,room3d}.rs`,
`lumap-session/src/scan/surface/mod.rs`.
**Needs:** a solved pose (from `tags-while-you-carry-the-camera`,
`one-more-look-only-when-it-helps` or `lenses-remembered`). It works for two fixed cameras at
once.
**Risk and fallback:** a wrong pose bends every plane the same way. Guard: use planes only when
the solver's error is under 2 px and the wall itself comes out flat to its noise. Otherwise
today's fit.
**Done when:** on the synthetic room, with a face read to a third, the far corner is within 1.5
projector px in half the cases and 4 px in nine of ten (eight free numbers: about 5 and 12);
proportions are within 1 %. On the wall: a grid on a half-hidden box lines up at its far edge.
**Size:** medium. **Value** 5. **Sure** 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15. Paths are under crates/ unless they start with docs/ or todo/. Read
from the code of 0.14.0 and 11 saved scans of one room on 2026-12-15. Proved: the code can only do
that. Measured: a script over saved scans. Worked out: a made-up room, best case. Stages 1 to 8,
their order and who owns what are in docs/plans/one-scan.md.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the reasons a reading is doubted are `Reason` in
`crates/lumap-vision/src/doubt.rs` (71); the sentence a person reads comes from `Seen` in
`crates/lumap-session/src/scan/surface/mod.rs` (26); `crates/lumap-session/src/scan/room3d.rs`
and `scan/data.rs` exist. `crates/lumap-vision/src/planes/fit.rs` and `planes3d.rs` do not
exist yet: they are new.

This file holds two plans (a fit with a starting belief; a true plane in the room once the
poses are known). They are two changes.

UI/UX: the person does nothing new; small and dark things simply sit right. What they can see:
- on the surface's line in the scan result and in the Map, a plain sentence about how sure
  lumap is: "Placed to within about 2 mm" or "Not sure of this one (few readings): look
  closer" with the button that starts the close-up, or "Placed by the photo only" for a thing
  with no readings (a light switch).
- for an expert, the corner error in projector px on hover.
- a size in centimetres appears only after one length was measured; before that, no made-up
  centimetres.
- when the fit is dropped (wrong parent, or the thing is not flat) nothing is said: today's
  result is kept. The person never has to choose between fits.
- no colour-only marks; the sentence carries the meaning. Scan results never show during a
  live show.
- Guide: `docs/rig/scan-details.md`, `docs/rig/alignment.md`; CHANGELOG line.

Done looks like, by the real way in: the bench figures in the task, plus a session test that
scans a drawn room with a 10 x 10 cm plate and reads the sentence and the corner error from
the result, plus a UI test that finds "look closer" by name on an unsure surface.

Split when taken: 1. the three-number fit with a belief and its error (`planes/fit.rs`, the new
`Reason`, the sentence); 2. true planes in the room from solved poses (`planes3d.rs`, shared
edges, proportions, centimetres).

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-planes-with-three-numbers.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

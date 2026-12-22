---
id: a-step-is-placed-by-its-shares
title: Where a box ends is read from the light alone, even white on white
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/depth.rs, crates/lumap-session/src/scan/data.rs]
depends: [hold-the-picture-still, one-sided-stripe-pair-gets-its-true-exposure]
added: 2026-12-15
---

Did not beat today's method on a real scan yet. Try it on tapes after the slide is out; if it
fails its own test, do not ship it and delete this task.

The plan: Place a step by the share of each side.

What: At a jump in the map, work out for each edge pixel how much of it sees the front and how
much the back. The sum of shares across the edge is the edge's place.
Why: The faults listed at the end. "Where does this surface end" is the question of the whole
project, and the map can answer it even when front and wall have the same colour. Error in camera
px, root mean square and worst twentieth [sim, 12 edges each]:

| | First pixel that decodes as the other side | By shares |
| --- | --- | --- |
| Alike | 0.29, 0.77 | 0.13, 0.31 |
| White front, darker wall | 0.88, 1.43 (leans 0.80 to one side) | 0.14, 0.28 |
| Same, brightness curve unknown | 0.78, 1.51 | 0.13, 0.29 |
| Same, picture slides 0.4 | 0.90, 1.73 | 0.20, 0.38 |
| Small step (12 projector px) | 0.86, 1.47 | 0.16, 0.28 |

**On a real scan it did not win.** Along the four longest edges I could follow in `room.scan`,
edge points lay 0.65 to 1.74 camera px off a straight line today and 0.78 to 1.97 by shares; only
one short edge improved, by little (0.84 to 0.79). My test found just one usable pair a row, so
each row carried one pair's whole slide. `hold-the-picture-still` must come first, and then this
must be tried again on real photos before it ships.
How:
1. Candidates: neighbours whose refined places differ by more than 3 sigma plus the slope. Follow
   them along the edge.
2. Extend the front's and the back's readings to the edge with a short one-sided fit (5 to 14
   camera px, at least 5 readings). Now `m_b` is known for both sides in every pair.
3. For pixel `x` in a window of 11 across the edge, and all pairs: `o_b(x) = S(x) A_F m_b(p_F) +
   (1 - S(x)) A_B m_b(p_B)`. `A_F, A_B` come from the flat parts. Solve for the share `S(x)`, 0 to
   1, by weighted least squares. The pairs that decide are those where both sides are well inside
   a stripe (`|m| > 0.9`) and differ in sign.
4. Place: `x_e = x_0 + sum S(x)`, with `x_0` the window's start on the front's side. Error from
   the spread between pairs.
5. Shadow strip: if a third kind of pixel (`d` near zero) lies between, there are two edges: front
   to shadow and shadow to wall. Give both. The second is the front's outline *as the projector
   sees it* (`outline-from-the-shadow`).
6. Output: a list of edge points with camera place, projector place on each side, which side is in
   front, sigma.

Files: new `crates/lumap-vision/src/step_edge.rs`; `depth.rs` (`steps` uses the list where there
is one); `scan/data.rs`.
Needs: `read-the-greys` (done), `hold-the-picture-still`, the error of a reading (built, ADR 0013; nothing builds on it before the bench passes: `one-sided-stripe-pair-gets-its-true-exposure`). Gives stage
five measured steps, so a side can be right with no edge in the photo.
Risk and fallback: steps under about 8 projector px, or no pair that tells the sides apart: no
answer, photo edge as today. A soft cushion is not a step: the shares then fit badly, and it says
so.
Done when: on the bench, steps of 12 projector px or more are placed within 0.35 camera px in 90 %
of rows, with a slide of 0.45 in the photos. On the saved photos: points along an edge lie
straighter than today's by at least a third. If that fails, do not ship it. On the wall: light
ends at a box's side with no strip on the wall behind.
Size: medium. Value: 5. Sure: 3.

The faults:

- **A step is located to a grid, not to an edge [code].** `depth::steps` compares small planes 18
  camera px apart. The edge pixels themselves, which hold the answer, come out unread or as a
  wrong mix.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `steps` is in `crates/lumap-vision/src/depth.rs` (about
line 92); `step_edge.rs` does not exist yet. `read-the-greys` is no longer on the list (done
or renamed). `outline-from-the-shadow` is named and is on the list.

Done looks like, added: the bench number and the saved-photo number are printed by a test
that anybody can run again (name it in the pull request), beside today's numbers from the
same run. The rule at the top stands: if the saved photos do not get straighter by a third,
nothing ships and this file is deleted with a line in `docs/plans/one-scan.md` saying it was
tried and why it lost.

UI/UX: no new control. What a person sees: after a scan, light ends at a box's side with no
strip on the wall behind. Where the method gives no answer, the edge is the photo's as
today, and nothing is said. The scan must not get slower by more than 1 s on the bench room:
measure and write it down. If a "soft, not a step" reading reaches the surface list, say it
in the words the list already uses for unsure edges, not a new term.

Size: medium, one change once `hold-the-picture-still` is in.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-a-step-is-placed-by-its-shares.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

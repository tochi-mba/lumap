---
id: the-proof-pass
title: The scan checks its own work on the wall, and undoes what did not help
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/align/surface.rs, crates/lumap-app/src/editor/scan/align/mod.rs, crates/lumap-app/src/editor/scan/align/run.rs, crates/lumap-session/src/scan/session_tick.rs]
depends: [proof-light-with-a-code, one-line-for-each-side]
added: 2026-12-15
---

Surfaces that share a line are solved and kept or undone together, as rows in
one-solve-for-the-whole-room; a surface alone keeps its own small solve. The line and the object's
edge are compared within one photo pair, because the picture slides between pairs.

The plan: The proof pass: one solve, keep or undo, inside the scan.

What: After surfaces are fitted, the scan itself measures all sides, solves for all corners
together, applies the result, checks, keeps what got better and undoes what did not.
Why: Today a person must ask for the check, each side is corrected alone, and a bad reading is
applied for good. The user notices that the first reveal is already on the edges.
How:
1. Unknowns: the corners of each surface (projector px; curve points for masks and meshes).
2. For sample `i`, a share `t` along side `k`: `r = n . (light - edge)` in camera px. Its slope on
   the side's two corners is `(1 - t) * n'M` and `t * n'M`, with `M` the 2x2 camera px per
   projector px from the two insets or the scan.
3. Weight each by `1/(light error^2 + edge error^2)` with a Huber limit at 1.5 errors. Hold every
   corner to its scanned place with a soft prior, as loose as the fit stage says. A side nobody
   measured then stays where the scan put it and is not dragged by its neighbour.
4. **A moving camera.** Register each pair's A + B to the clean photo by ECC and remove that move
   before solving. It must come from the room, not from the sides: a camera shift and all surfaces
   being off alike look the same. Take pairs in the order A B, B A, so slow drift cancels.
5. Solve by Gauss-Newton with damping. Each surface is its own 8x8 system: microseconds. Its
   inverse gives the **error of every corner**.
6. Apply, measure again, and compare for each surface the gain with the gain predicted. Over a
   quarter: keep. Less: put it back, halve the step. Twice: leave it and mark it.
7. Stop when every side is within its goal or within twice its own error, or the predicted gain is
   under 0.2 camera px, or after three rounds.
8. Shape rules from the fit stage (square, parallel, level) enter as extra soft rows; if they
   fight the readings by more than 3 errors, the rule goes and the side is named. Budget: 8 photos
   a round, normally two rounds, plus 4 for `rim-light`: about 20 photos, 45 to 90 s.
Files: new `crates/lumap-vision/src/align/solve.rs`; `align/surface.rs` (`apply` from corners);
`crates/lumap-app/src/editor/scan/align/{mod,run}.rs`; the end of the scan in
`crates/lumap-session/src/scan/session_tick.rs`, beside the close-ups.
Needs: `proof-light-with-a-code` and `one-line-for-each-side`, and surfaces with an error for each
side. Gives `rim-light` and `proven-score` final corners.
Risk and fallback: if the proof makes the total worse, the scan's own surfaces stay. Stops at once
for a show. One undo step.
Done when: bench rooms with corners up to 8 projector px off end with 95 % of readable sides
within 1 camera px; no surface ends worse than it began by over 0.2 px. On the wall: scan, touch
nothing, and outlines sit on the edges.
Size: medium. Value: 5. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Where it lives (checked 2026-12-22): crates/lumap-vision/src/align/surface.rs,
crates/lumap-app/src/editor/scan/align/mod.rs and run.rs (today's check that a person asks for;
its button is *Re-align* on the finish sheet, crates/lumap-app/src/editor/panels/scan/done.rs),
crates/lumap-session/src/scan/session_tick.rs; UI tests in
crates/lumap-app/src/editor/ui_tests/align_tests.rs. `align/solve.rs` is new. `rim-light` and
`proven-score` are still open and come after.

UI/UX:
- The person presses nothing: the proof runs as the last part of the scan. It adds about 20
  photos, 45 to 90 s. That time must be in what the scan says before it starts
  (crates/lumap-session/src/scan/how_long.rs) and the progress line must say what is happening in
  plain words: "Checking the edges on the wall (1 of 2)". Never "solve", "residual" or
  "Gauss-Newton".
- **Skip the check** is on the progress line the whole time; skipping keeps the scan's own
  surfaces and says "Edges not checked. You can check them later with Re-align."
- When it ends: one sentence. "All 9 outlines sit on their edges." or "7 of 9 outlines sit on
  their edges. Check: Shelf (right side too dark), Lamp (moved)". Each named one is a button that
  selects it. A surface that got worse was put back and is not mentioned as a failure.
- One undo step, named "Check the edges", puts every corner back to where the scan had it.
- It stops at once when a show starts, when blackout is pressed, or when the person presses
  Escape, and leaves the surfaces as they were before that round. Its light is the scan's light:
  it owns the wall as a scan does, so no editor UI can reach the projector, and its patterns stay
  under 3 whole-picture changes a second.
- If the camera stops sending pictures in the middle: "The camera stopped. The scan is kept; the
  edges were not checked." with *Try the check again*.
- The sentence and the named surfaces are text with accessible names; "check" is a word and a
  dashed outline, not a colour.
- The same sentence goes to the phone remote if the scan's progress is shown there today.
- Guide: docs/rig/scan.md and docs/rig/alignment.md; CHANGELOG under Changed ("The scan checks
  its own edges").

Done looks like, added: a UI test runs a synthetic scan to the end with no click and reads the
sentence, presses Undo once and finds the scan's corners; a test that starting a show in the
middle leaves every surface where it was.

Size: one change for the solve and keep-or-undo on the bench (pure, lumap-vision), a second for
running it inside the scan with its words. Say so when taking it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-the-proof-pass.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

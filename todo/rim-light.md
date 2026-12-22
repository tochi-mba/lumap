---
id: rim-light
title: Light that spills past an edge is found and pulled in
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/scan/align/run.rs]
depends: [the-proof-pass]
added: 2026-12-15
---

The plan: Rim light: the spill a viewer would see.

What: Light only a thin band just inside each finished outline, in dashes, then in the opposite
dashes. Anything dashed that shows up off the object is light escaping past its edge.
Why: A side can measure right and still throw a bright line on the wall behind. That is what
people notice. Nothing looks for it in the loop today.
How: band 12 projector px deep, dashes 12 px long. `D = |D1 - D2| / (white - black)` in linear
light is direct light only: bounced light is nearly equal in both photos and cancels. Ignore what
lies within 2.5 blur widths of the object. Group the rest, trace each spot to projector pixels by
the scan, and so to a side and a place along it. Width in projector px, and in mm by the wall's
scale. Pull that side in by its spill plus 1 px, and check once more (two photos). Where the trace
fails, the side is the one whose dashes match.
Files: new `crates/lumap-vision/src/align/spill.rs`; `glare.rs` keeps its own job;
`editor/scan/align/run.rs`.
Needs: `the-proof-pass`. Gives `proven-score` its last test.
Risk and fallback: gloss mirrors dashes sharply: a spot that does not shrink when the side is
pulled in is a reflection; say so and stop pulling. Spill the camera cannot see stays unknown
(`margins-that-know-why`).
Done when: in bench rooms a side 3 projector px too wide at a depth edge is found 95 % of the
time, and rooms with bounced light but no spill raise no alarm in 95 %. On the wall: no bright
line beside a box in the reveal.
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-vision/src/align/` (no `spill.rs`
yet: new), `crates/lumap-vision/src/glare.rs`, the run in
`crates/lumap-app/src/editor/scan/align/run.rs`, the sheet `scan/align/sheet.rs`, UI tests
`ui_tests/align_tests.rs`.

UI/UX:
- Where: inside the alignment check, after the sides are measured. No new button.
- On the wall: two still pictures of thin dashed bands just inside each outline, then, where
  light escaped, two more. Held pictures, low light, no flashing, no full white.
- Words on the sheet: "Looking for light that spills past an edge..." then per side, in plain
  words: "Light was spilling 4 mm past the left side of the box. Pulled in." or "A bright line
  beside the mirror is a reflection, not a spill. Left as it is."
- Pulling a side in is part of the check's one undo step; the sheet has "Put it back as it
  was" for a side the person preferred before.
- What the camera cannot see stays unsaid here (it belongs to `margins-that-know-why`); do
  not claim "no spill" for a side that was not seen: "Not checked: hidden from the camera".
- For an expert: spill width in projector px and in mm in the sheet's details.
- Names for the accessibility tree on each side's line and button; never shown during a live
  show.
- Guide: `docs/rig/alignment.md`; CHANGELOG line.

Done looks like, by the real way in: the bench figures in the task, a test through the fake
camera where a side 3 projector px too wide at a depth edge is pulled in and the second look
finds none, a gloss case that is named a reflection and not pulled, and a UI test that reads
the sentence on the sheet.

Size: one change (medium), after `the-proof-pass`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

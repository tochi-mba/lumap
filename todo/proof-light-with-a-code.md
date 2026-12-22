---
id: proof-light-with-a-code
title: Eight photos check every side of every surface at once
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/align/measure.rs, crates/lumap-app/src/editor/scan/align/run.rs]
depends: [one-clean-photo-in-true-light, scan-bench, one-line-for-each-side]
added: 2026-12-15
---
The plan: Inset light with a code: every side in eight photos.

What: To measure where light lands, light each surface pulled in by a few pixels, and photograph
it with its inverse. Choose which surfaces light up in which photo by a small code, so neighbours
never mix.
Why: Removes the depth-edge failure and the colour-jump bias of the thin line, and the limit on
how many surfaces one photo can hold. Gain [sim]: worst error at a depth edge from 1.6 camera px
or more to 0.26 or less; flat edges 0.35 to 0.25.
How:
1. Flatten the surfaces by stacking order into areas that do not overlap. Make a graph of areas
   closer than 16 projector px.
2. Colour it greedily, always removing the area with the fewest neighbours first. Areas that only
   touch on a plane never need more than 6 colours that way. "Closer than 16 px" can add links
   across tiny areas, so a seventh colour is possible: those areas get one more pair.
3. Four photo pairs. Each colour is lit in exactly two of them: there are 6 ways to pick 2 of 4,
   one per colour. For any two neighbours there is then a pair where the first is lit and the
   second is not. With two or three colours, two or three pairs do, but each area is then lit
   once: one inset, and step 6 has to use the scan's scale instead.
4. In its two pairs a surface is pulled in by 6 and by 14 projector px. The inverse photo lights
   everything else, so the picture's brightness, and the phone's exposure, stay put.
5. For each sample along a side, take both photos to linear light, subtract black, and find where
   `(A - B) / (A + B)` crosses zero. That is the light's edge, on the object's own face.
6. Extend the two positions to an inset of zero: `l0 = (14*l6 - 6*l14) / 8`. This needs no scale
   from the scan. The noise grows 1.9 times, from about 0.02 to 0.04 px.
7. Two free checks: the two edges must be 8 projector px apart by the scan's scale (within a
   factor of 0.5 to 1.5), or the reading is of something else; and inside each surface the on-off
   pattern must be that surface's own code, or its light is landing on the wrong thing. Time:
   photos x (lag + 0.4 s + 3 to 7 frames). Eight photos are about 20 s at 1.5 s lag and 35 s at 3
   s.
Files: new `crates/lumap-vision/src/align/{inset,code}.rs`; `align/measure.rs`;
`crates/lumap-app/src/editor/scan/align/run.rs`.
Needs: surfaces from the fitting stage; linear light (`one-line-for-each-side`). Gives
`the-proof-pass` and `proven-score` a reading with an error for each side.
Risk and fallback: a surface under about 40 projector px wide has no room for the inset: use
insets of 3 and 6, then today's line. A clipped white face: repeat that colour at half level.
Done when: on bench rooms with depth, 95 % of readable sides measure within 0.3 camera px of truth
(today's line as the comparison row). On the wall: a box's side in front of a far wall reads the
same three times running, within 0.3 px.
Size: medium. Value: 5. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-vision/src/align/` holds `correct.rs`,
`measure.rs`, `surface.rs`, `tests.rs`; `inset.rs` and `code.rs` are new. The run is
`crates/lumap-app/src/editor/scan/align/run.rs`, its sheet `scan/align/sheet.rs`, its UI tests
`ui_tests/align_tests.rs`.

UI/UX:
- Where: the alignment check the person already starts (the result's "Re-align", and the check
  after a scan). No new button.
- What they see on the wall: about eight still pictures in 20 to 35 s, each lighting some
  surfaces a little inside their outlines and the rest dimly. Each picture is held, not
  strobed: with a 1.5 s camera that is well under one change a second. No full white: the lit
  level is the one the scan's exposure chose, and a clipped face repeats at half level.
- Words on the sheet while it runs: "Checking every edge: photo 3 of 8", with the time left.
  No codes, colours-of-a-graph or insets are mentioned to the person.
- The result per side keeps today's words; a side that could not be read says why in plain
  words ("too narrow to check", "the light fell on something else") and what to do.
- Cancel ends it at once and leaves the map as it was. It never runs during a live show.
- For an expert: the per-side reading and its error in camera px in the sheet's details.
- Accessible names on Cancel and on each side's line; the marks are words as well as colour.
- Guide: `docs/rig/alignment.md`, `docs/rig/scan-details.md`; CHANGELOG line.

Done looks like, by the real way in: the bench figure in the task, plus a session or app test
that runs the align check on a drawn room with a box in front of a wall through the fake
camera and reads the box side within 0.3 camera px, plus a UI test in `align_tests.rs` that
sees the "photo k of 8" line and that Cancel restores the wall.

Size: one change (medium), after its two depends.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-proof-light-with-a-code.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C26: every scan stage adds photos of its own (six here or eight or nine greys) while scan-at-a-steady-beat wants the scan under half of today's time. Ask for these photos through the door of one-second-pass (at most 20 extra) or say here why not; scan-shot-list is where the one budget of photos and seconds per pass belongs.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs one-line-for-each-side; added to depends.

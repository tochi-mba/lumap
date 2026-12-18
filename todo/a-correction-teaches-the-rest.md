---
id: a-correction-teaches-the-rest
title: One correction by hand moves the neighbours too
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/handles.rs]
depends: [one-solve-for-the-whole-room, the-room-appears-already-mapped]
added: 2026-12-15
---

The plan: A correction teaches the rest.

What: When the user drags a side or a corner, it counts as a strong measurement. The room is
fitted again around it.
Why: A person sees a wrong edge in a second. Today fixing it means dragging the door, then the
wall's cut-out, then each panel. With this, one drag fixes all.
How:
1. A dragged side puts two points on that line with an error of 0.5 camera px. A dragged corner
   puts one on each of its two lines. Solve `one-solve-for-the-whole-room` again from where it
   stands: milliseconds, so it can follow the hand.
2. If a rule now misses by more than 3 errors, the rule goes, not the user's point. Say "no longer
   square".
3. **The other edge.** If the drop lands within 3 px of a rival edge the edge stage had kept
   (moulding or door, frame or glass), snap to that. Then make the same choice for its twins: the
   other panels with the same pair of edges. Show which moved, with one click to put them back.
4. **Everything is off the same way.** After three corrections, if their mean is over twice its
   own error, offer "Everything seems 2 px to the left. Move all?" Corrections that fit a small
   turn or zoom point to a projector that was nudged: offer stage eight's guard check.
5. Keep each act in `[[edit]]`: moved, off, split, join, renamed, margin. They name faces by id
   and places in the face's own frame, so they can be played over a rebuilt model.
6. Faces the user has not touched and that share no line with the changed one never move.
7. Hold a key to move one surface alone, as today.
Files: new `crates/lumap-session/src/scan/teach.rs`;
`crates/lumap-vision/src/room_model/solve.rs`; `crates/lumap-app/src/editor/handles.rs`,
`canvas.rs`.
Needs: `one-solve-for-the-whole-room`, `one-model-of-the-room`; rival edges from the edge stage.
Risk and fallback: something the user liked moves. So neighbours move only by the shared line,
changes are drawn before release, and Escape or Undo takes it all back. Locked surfaces never
move.
Done when: on the bench, with one side of one panel forced 6 px wrong, one drag brings all faces
that share the line within 1 px and no other corner moves by more than 0.3 px. On the wall: drag a
door's side, and the wall's dark edge follows.
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

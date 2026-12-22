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
Needs: `one-solve-for-the-whole-room`, `one-model-of-the-room` (done); rival edges from the edge stage.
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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): dragging is in `crates/lumap-app/src/editor/handles.rs` and
`handles/` (`sides.rs` has `shifted`); `canvas.rs` draws. `scan/teach.rs` and
`room_model/solve.rs` do not exist yet: they come with `one-solve-for-the-whole-room`.
`one-model-of-the-room` is no longer on the list (done or renamed).

Done looks like, added: a UI test in `ui_tests/handle_drag_tests.rs` drags one side of a
surface that shares a line with two others and sees all three move, then presses Ctrl+Z once
and sees all three back. A second holds the key for "this one alone" and sees only one move. A
locked surface in the same test never moves.

UI/UX:
- Found on the canvas in Design, on the handles a person already drags. No new button to
  learn: neighbours follow by default.
- While dragging, the neighbours that will move are drawn in outline before the mouse is let
  go, so nothing moves unseen. After the drop, a status line: "Moved 3 surfaces that share
  this edge. Undo (Ctrl+Z) puts them all back."
- The key for moving one alone must be shown where the drag happens (the hint line under the
  canvas), not only in the shortcut list. Name the key in this task when it is chosen and add
  it to `docs/reference/shortcuts.md`.
- "no longer square" is jargon for a beginner: say "This corner is no longer a right angle"
  on the surface's row, with *Make it square again*.
- "Everything seems 2 px to the left. Move all?" has two buttons, *Move all* and *Leave it*;
  *Leave it* is remembered for this show. One undo takes *Move all* back.
- Snapping to the other edge: say which ("Snapped to the door's frame") and keep Alt as the
  way to drop without snapping, as the handles do today (check in `handles.rs`).
- Keyboard: arrow-key nudges count as corrections too, after 1 s of rest, so a keyboard user
  gets the same help.
- In a show: handles are not on the projector; a drag during show mode moves only the
  dragged surface and teaches nothing, so the wall never jumps in front of guests.

Split when taken: 1. a drag re-solves and neighbours follow, with undo; 2. the other edge and
twins; 3. "everything is off the same way"; 4. `[[edit]]` replayed over a rebuilt model.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

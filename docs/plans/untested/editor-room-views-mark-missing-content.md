# The Stage view and the whole room mark a surface whose content is missing (editor-room-views-mark-missing-content)

Written 2026-12-22 by reading, on `writers-base` at e92a763. Not built, not run, no test run, no picture
looked at. Only `rustfmt --check` has read the code. Site docs not regenerated: run `cargo xtask docs`.

The to-do's claim holds: only `canvas.rs` drew a mark. Its mark had no icon and no accessible name.

## Files changed

- `crates/lumap-app/src/editor/trouble_marks.rs`: one mark for all the views (a warning sign and words in the
  text colour, no longer `WARNING`), its name, its hover text, and what a click on it does. `on_canvas` became
  `on_projector`; `on_stage`, `over` and `clicked` are new. The status line still uses `WARNING`.
- `crates/lumap-app/src/editor/canvas.rs`, `stage.rs`, `stage/dock.rs`, `room_canvas.rs`: they call it.
- `crates/lumap-app/src/editor/ui_tests/trouble_tests.rs`; `wall_sim_tests.rs` only lends its scanned show.
- `docs/design/media.md`, `docs/design/whole-room.md`, `docs/rig/stage-view.md`, `CHANGELOG.md`,
  `docs/reference/whats-new/0-16.md` (its first 0.16.1 heading).

## Tests written

`cargo nextest run -p lumap-app --all-features -E 'test(/trouble_tests/)'`

- `the_canvas_mark_has_a_name_and_keeps_its_size_when_zoomed_out`
- `the_stage_marks_a_lost_photo_in_the_dock_and_on_a_display`
- `the_whole_room_marks_a_lost_photo_and_a_click_on_the_mark_selects_its_surface`

Neighbours:
`cargo nextest run -p lumap-app --all-features -E 'test(/stage|canvas_tests|multicam_map|wall_sim|handle_drag|every_control|a11y|terms/)'`

## To check by hand in the app

1. Put a film on a surface, move its file away: the mark is in the projector's picture, the Stage view and
   *Whole room*. Point at it for the reason. Click it: the surface is selected.
2. Zoom the canvas out: the mark goes from the reason to "No picture" to the sign alone, never smaller.
3. In the Stage view drag a projector by the mark; right-click on the mark: the stage's own menu opens.
4. Put the file back: the marks go by themselves.

## To check on the real rig

- With the projector's window open and a file missing, nothing of the mark is on the wall. The marks are
  painted by the editor's views only and are in no scene, but no test looks at the projector's window.

## Least sure of

- That it compiles, and that `stage::show` stays within clippy's 100 lines (counted by hand: 100).
- The mark only senses hovering, so the view under it should keep its clicks, drags and hover: read in egui
  0.37's `interaction.rs`, and the stage's displays already rely on it.
- "No picture" fits on one line in a surface 104 points wide: estimated, not measured.
- On the projector's canvas a surface under 140 points wide now shows "No picture" or the sign, where the whole
  reason used to spill over it, and a surface wholly out of sight has no mark.
- A click on a locked surface's mark selects it in the Stage view and the whole room; on the projector's canvas
  the click still goes through, as every click there does.

## Left on the to-do

- The practice wall (`wall_sim.rs`) has no mark. It shows what the wall shows, and the to-do's "done" does not
  ask for one there: leave it so, or decide otherwise.
- A mark in the dock is not clicked by itself: a click on the card picks its projector up, as before.
- A surface the scan read nothing of has no place in *Whole room*, so no mark; the status bar still says it.

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run. Verdict: **ready to build**.

Checked:

- **Never on the wall.** `trouble_marks::{over, on_projector, on_stage}` paint only with the painter they are
  handed. Their callers are `canvas::show`, `room_canvas::show` (called by `canvas::show` only), `stage::show` and
  `stage::dock::paint_card`, and all of those start in `LumapApp::editor_workspace_panels` (`frame.rs`), the main
  window's central panel. `outputs::show_output_windows` (projector windows and *Edit on the wall*) and the practice
  wall call none of them, and nothing goes into a `Scene`, so the phone's preview and a recording cannot have it.
- **A click is not an edit.** `Editor::select_surface` sets `selection` and `extra_selected` only: no undo step, and
  the lock is not touched. The mark is `Sense::hover()`, and egui 0.37's `hit_test` gives clicks and drags only to
  widgets that sense them, so the view under it gets the click, the drag and the right-click.
- **Names.** A surface is on one projector, so its mark is there once in a view. No `get_by_label` or
  `query_by_label_contains` in `ui_tests` matches "<surface>: no picture, ...", and none pins the old canvas words.
- **Lengths.** `stage::show` has 100 lines as clippy counts (no blank or comment lines), and the lint fires above
  100: one more line trips it. The longest file touched is `canvas.rs`, 875.
- **Colour.** The mark is `TEXT` on `INK`; the outline is `TEXT`, or `SIGNAL` for a selected surface.
- **Tests.** Each looks the mark up by a name that did not exist before, in the real app frame.

Fixed:

- `room_canvas.rs`: a surface with sides longer than 0.6 of the camera's picture had no mark, because every piece
  of its outline was left out as a jump (12 pieces a side, 0.05 at most) before it was counted in `bounds`. The
  whole-room test's `wall-left` is such a surface, so that test would have failed. The bounds are now taken first.
- `docs/reference/whats-new/0-16.md`: the heading was `## 0.16.1`, it is `## New in 0.16.1`.

Doubts:

- The outline and name of such a big surface are still not drawn in *Whole room*. That is older than this change:
  to-do `editor-whole-room-outlines-big-surfaces`.
- `stage/dock.rs:180`: pointing at a mark on a card may show the card's tip and the mark's together. Look at it.
- No test right-clicks a mark, or checks that a click on one adds no undo step.

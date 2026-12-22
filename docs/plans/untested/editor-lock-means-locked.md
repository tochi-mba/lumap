# A locked surface cannot be changed (editor-lock-means-locked)

Written 2026-12-22 by reading. Not built, not run, no test run. Site docs not regenerated.

## Files changed

- `crates/lumap-session/src/state/locks.rs` (new): the one place that refuses, and its sentence. Asked by
  `set_warp`, `set_masks`, `set_param` (corners), Delete, Align, moving several, squaring, levelling,
  snapping to edges and cutting out (`state/editor_ops.rs`, `objects.rs`, `objects_layout.rs`,
  `selection.rs`, `pad_pointer_state.rs`, `square.rs`, `outline_surface.rs`).
- `crates/lumap-app/src/editor/handles.rs`, `handles/drag.rs`, `room_canvas.rs`: clicks, drags and the
  selection box go through a locked surface; the arrow keys say why.
- `crates/lumap-app/src/editor/panels/steps/`: `map_actions.rs`, `map_inspector.rs`, `surface_shape.rs`,
  `surface_precise.rs`, `surface_masks.rs`: greyed controls with the reason, the padlock on the card.
- `crates/lumap-app/src/editor/lab/act.rs`, `lab/editor_ops.rs`: a refused edit answers an error, not ok.
- `docs/design/align-lock-order.md`, `docs/developers/lab.md`, `CHANGELOG.md`.

Two tests pinned the fault and were changed: `show_mode_screen_and_shortcuts` deleted a locked surface,
and `editor_ops_mutate_project_and_viewpoints` curved and masked one. Both now try it locked, see it
refused, unlock, and go on as before. A comment in `canvas_tests.rs` was corrected.

## Tests written

- `cargo nextest run -p lumap-session --all-features -E 'test(/state::locks::tests/)'`: every edit in the
  session, Delete of a cut-out and of several, Align of several, what a lock does not hold, one undo step.
- `cargo nextest run -p lumap-app --all-features -E 'test(/handle_drag_tests/)'`: drag and click through a
  locked surface, the selection box, the arrow keys and a drag on a locked one.
- `cargo nextest run -p lumap-app --all-features -E 'test(/a_locked_surfaces_card_says_so/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/show_mode_screen_and_shortcuts|editor_ops_mutate_project|snapping_locking_and_click/)'`
- Also touched by this: `-E 'test(/disabled_reason_tests|missing_tick_tests|multicam_map_tests|surface_inspector_tests/)'`

## To check by hand in the app

- Lock a large surface over a small one: click, drag and box-select the small one through it.
- Click where only the locked one is: the status line says how to unlock it. Right-click still finds it.
- Its card: the padlock, the sentence, **Unlock this surface**, and the reason over each greyed control.
- The same clicks in the whole-room view, which has no test of its own.

## To check on the real rig

- A cue with a fade plays on a locked surface as before.
- With a projector window open, handles and clicks on it treat a locked surface as the canvas does.

## Least sure of

- That it compiles, and the borrow in `surface_precise.rs` where the greyed group wraps the `match`.
- The hover part of the card's UI test (the tooltip's timing).
- That a click through a locked surface is what people expect when they meant to choose it.

## Left on the to-do

- A corner sent by OSC, MIDI, the phone, a rule, MCP or the assistant (`state/control.rs`) still moves a
  locked surface: those are network doors and can change a live wall.
- Whether deleting a projector may take its locked surfaces along.

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run; `rustfmt --check` is clean.

Checked:
- Every refusal comes before the undo step and the unsaved mark: `set_warp`, `set_masks`, `set_param`,
  `delete_selection`, `add_mask`, the convert, level, snap, square and cut-out edits, moving and aligning several.
- Every caller of those functions, and every direct write of `.warp` and `.masks`. Undo, opening a show, scan
  rematch, camera follow and the alignment check do not ask the lock, so they still move a locked surface. Cues
  and live values do not go through `set_param`. The hands, the pads and the whole-room view skipped locked
  surfaces already, or do now.
- The borrow in `surface_precise.rs` holds: `editor` is reborrowed by the closure and free again after it, both
  arms give `()`, and `surface` is not borrowed from `editor`.
- Right-click (`canvas_menu.rs`) and the Surfaces list still choose a locked surface. `shortcuts.rs`,
  `lab/mod.rs`, `lab/batch.rs` and `lab/rig.rs` are untouched.
- The two changed tests did pin the fault (Delete, Curve and Mask on a locked surface), and still test the
  unlocked case.

Fixed:
- `lab/editor_ops.rs`: deleting a selection of locked and unlocked surfaces answered an error although the
  unlocked ones were gone. It now answers ok with `locked` naming what stayed; an error only when nothing went.
- `lab/glare.rs`, `mask_glare_spot`: the one-press cut-out of a glare spot still changed a locked surface.
- `align-lock-order.md` and `lab.md` said less than the code does (alignment check, arrow keys, other actions).

More tests to run: `-E 'test(/deleting_the_selection_names|mask_glare_spot|act_tests|canvas_tests|core_tests/)'`

Doubts:
- `lab` `align_check` with `apply` moves a locked surface (`scan/align/mod.rs`, near line 425), while *Fit all to
  scan* leaves it. Kept, as scan-driven; the owner may want them the same.
- `handles.rs` `interact`: with several chosen and the locked one chosen last, the arrow keys move none.
- `mask_pin_menu.rs`: a cut-out's right-click menu is not greyed on a locked surface; its items are refused.
- `objects.rs`: another branch renames the label in `convert_room_view_surface_to_quad`, three lines under the
  check added here. Expect a small merge conflict; keep both.
- `site/` is stale until `cargo xtask docs` runs.

Build and test before it lands, not after: Delete and the undo steps (`state/locks.rs`, `editor_ops.rs`,
`objects.rs`, `selection.rs`) and the lab actions (`lab/act.rs`, `editor_ops.rs`, `glare.rs`). They are of the
never-written-first kind (undo, a door for other programs). The canvas and the greyed controls are not.

Verdict: ready to build.

# editor-lock-means-locked: a locked surface keeps its shape, place and layer against every way in

## Files changed
`lumap-session/src/state/`: `lock.rs` (new: the one rule and its words), `lock_tests.rs` (new), `editor_ops.rs` (`set_warp`, `set_masks`, `set_param`), `control.rs` (one guard before `apply_patch`: OSC, MIDI, phone, rules), `game_switch.rs` (the reason in the answer), `objects.rs`, `selection.rs`, `objects_layout.rs`, `groups.rs`, `delete.rs`, `pad_pointer_state.rs`, `mod.rs`.
`lumap-session/src/`: `square.rs`, `outline_surface.rs`.
`lumap-app/src/editor/`: `handles.rs`, `handles/drag.rs`, `room_canvas.rs`, `canvas.rs`, `canvas_menu.rs`, `scan/align/mod.rs`, `lab/{act,editor_ops,glare}.rs`, `panels/steps/lock_ui.rs` (new), `panels/steps/{map_actions,map_inspector,mask_pin_menu,outliner,surface_masks,surface_precise,surface_shape,mod}.rs`, `lab/act_tests.rs`, `ui_tests/`.
`docs/design/align-lock-order.md`, `docs/design/canvas.md`, `CHANGELOG.md`. Regenerate the site pages: `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)
`cargo nextest run -p lumap-session --all-features -E 'test(/state::lock::tests/)'`: Fill, each Align choice alone and for all, a Precise field, several moved together, cut-outs, Delete, each layer edit, a group, a corner and a layer over OSC; opacity and level over OSC still work; several with a locked one; one undo step each.
`cargo nextest run -p lumap-app --all-features -E 'test(/handle_drag_tests/)'`: `a_locked_surface_lets_the_press_through_to_the_one_under_it`, `a_drag_and_an_arrow_key_on_a_locked_surface_say_that_it_is_locked`.
Changed because they pinned the fault: `show_tests` deleted a locked surface with the key; `act_tests` (`editor_ops_mutate_project_and_viewpoints`) bent one. `map_tests` now counts the word *Locked* on the row and on the card.
Also run: `test(/map_tests|canvas_tests|context_menu|canvas_menu|missing_tick|surface_inspector|multicam_map|groups|selection|square|glare|align|layout_tests|control/)`.

## To check by hand in the app
Lock the top one of two surfaces and drag through it. Hover *Fill the whole picture* and *Delete* on the locked one: the reason shows. Look at the padlock line on the card in a narrow window.

## To check on the real rig
With *Edit on the wall* on, drag through a locked surface in the projector's window.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)
- `lock_ui::unless_locked` puts the hover reason on the whole greyed block, as `borrow_colour_ui.rs` does; that the tooltip shows over a disabled button inside it is not seen.
- Crop, fit, content, pins and pasting a picture on it are not shape or place, so they stay free.
- A selection box on the canvas leaves locked surfaces out, as Ctrl+A does.
- A new group may still take in a locked surface (`create_group`), and packing it can change its layer; joining an existing group is refused.
- *Put the picture back* after a camera bump, a new scan's own matching and a thing being followed still move locked surfaces: they repair or play the show, they are not a hand.
- Moving text to a place keeps its own longer sentence about the lock.

## Left on the to-do
Nothing but the proof.

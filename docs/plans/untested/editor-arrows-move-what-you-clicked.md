# editor-arrows-move-what-you-clicked: arrows move the clicked surface, copies land beside the old one, Ctrl+C/V, F2, zoom buttons, Undo in words

## Files changed

- `crates/lumap-session/src/state/`: new `beside.rs` (where new and copied surfaces land, `paste_surfaces`), `beside_tests.rs`, `step_words.rs` (undo labels); `objects.rs`, `selection.rs`, `editor_ops.rs`, `mod.rs`.
- `crates/lumap-app/src/editor/`: new `surface_keys.rs` (Ctrl+C, Ctrl+V, F2, `+`, `-`), `canvas_zoom.rs`, `panels/steps/rename_row.rs`; `handles.rs`, `canvas.rs`, `canvas_menu.rs`, `file_drop.rs`, `frame.rs`, `missing_go.rs`, `mod.rs`, `shortcuts.rs` (two small hunks), `panels/shell.rs`, `panels/widgets.rs`, `panels/steps/outliner.rs`, `panels/steps/mod.rs`.
- Tests: `ui_tests/canvas_tests.rs`, `ui_tests/shortcut_tests.rs`, `ui_tests/show_tests/live_keys.rs` (three keys added to its list).
- `docs/reference/shortcuts.md` (by hand), `docs/design/canvas.md`, `docs/design/align-lock-order.md`, `CHANGELOG.md`, the to-do. `cargo xtask docs` must still make the site's pages.

## Tests written (name, and the exact command that runs them)

- `cargo test -p lumap-session beside`: `a_new_surface_lands_beside_the_one_it_would_cover_and_is_the_only_one_selected`, `copies_land_beside_the_originals`, `pasted_surfaces_go_beside_the_originals_in_one_step_and_are_selected`, `undo_steps_are_named_in_words`.
- `cargo test -p lumap-app canvas_zoom`: `a_piece_of_the_picture_stays_in_view_however_far_it_is_moved`.
- `cargo test -p lumap-app canvas_tests`: `the_arrow_keys_move_the_surface_that_was_clicked`, `after_a_corner_of_one_surface_the_arrows_move_all_of_the_next`, `new_and_duplicated_surfaces_do_not_hide_the_old_ones`, `the_zoom_buttons_and_keys_zoom_and_the_picture_stays_in_view`.
- `cargo test -p lumap-app shortcut_tests`: `ctrl_c_and_ctrl_v_copy_the_selected_surfaces`, `ctrl_v_with_no_picture_and_no_surface_copied_says_what_to_do`, `f2_renames_in_the_list_and_escape_keeps_the_old_name`.

None of them has been run.

## To check by hand in the app

- Click a surface, press the arrows, with Shift and with Alt; read the status line after the first click.
- Ctrl+C a surface, Ctrl+V; then copy a picture in another program and Ctrl+V: the picture goes on the selected surface. Do it on Windows, where the system's clipboard is read.
- Mark words in a panel with the mouse and press Ctrl+C: the words are copied, not the surface.
- Double-click a name in the list; Enter, Escape, a click elsewhere. Escape in the inspector's *Name* field too.
- The zoom buttons, and the *Locked* tag above them. Drag the picture far off: a piece stays.
- *Menu*: "Undo: move ...".

## To check on the real rig

- *Edit on the wall*: a click in the projector's own window does not give the arrows to that surface yet (see the second reading). Check that arrows pressed there move nothing by surprise.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `surface_keys.rs`: the marker text `lumap surface` on the system's clipboard decides whether Ctrl+V means surfaces; whether words are marked is asked of egui's label plugin (`with_plugin`), read from its source, not compiled.
- `rename_row.rs`: a double-click asks for the focus in the same frame as the release; egui could take it away again, which would end the field at once.
- `shortcuts.rs`: Escape in a name field reaches `give_up_rename` only because egui drops the focus before the keys are read.
- `canvas_zoom.rs`: the buttons are drawn after the canvas's own click area and should win the click; nothing else was checked for lying in that corner (the magnifier).
- A new full-frame surface over another one now reaches 24 px past the right and bottom edge of the picture.
- `handles.rs`: rapid arrow presses on several selected surfaces are now one undo step (they were one each).
- Choosing another surface now lets go of a corner chosen on the one before.
- `+` and `=` both zoom in; a keyboard on which `+` arrives as another key was not considered.

## Left on the to-do

- Names apart from ids, *Paste surface here* for several surfaces, a small picture on each row of the list, and F2 in a narrow window.

## Second reading 2026-12-22

Read only: nothing was built or run.

Checked: during a show copy, F2, zoom and the arrows do nothing to the surfaces, and Ctrl+V is refused
as before. The clipboard's text is only compared with `lumap surface`, never parsed; what is pasted
comes from lumap's own memory. Text made by someone else can at most paste a copy of a surface that
was copied in lumap in this session, in one undo step. A rename rewrites the references inside the
project (cues, groups, addresses), and refuses an empty, wrong or taken name. `shortcuts.rs` for the
hand merge: the paste line of `handle` and the first line of Escape.

Fixed: `LabelSelectionState::load` does not exist in egui 0.37 (a certain compile error); it is a
plugin and is now asked with `with_plugin`. A test for Ctrl+C and Ctrl+V during a show. This plan
claimed that arrows work after a click in the projector's own window; `arrows_move` is set only for the
editor's canvas, so they do not.

Not decided by reading: the name is still the id, so F2 changes the OSC address of a surface, and
a controller outside lumap that sends to the old one stops working; the focus of the field after a
double-click; whether a plain text copied in another program should win over a surface copied before.

For the lane, first: `cargo nextest run -p lumap-session --all-features -E 'test(/beside|step_words/)'`,
then `cargo nextest run -p lumap-app --all-features -E 'test(/canvas_zoom|canvas_tests|shortcut_tests|live_keys/)'`.
Most likely to fail: `with_plugin` in `surface_keys.rs`, the focus in `rename_row.rs`
(`f2_renames_in_the_list_...`), and the borrows of the canvas in `canvas_zoom.rs`.

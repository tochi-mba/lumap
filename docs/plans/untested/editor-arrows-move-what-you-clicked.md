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

- *Edit on the wall*: click a surface in the projector's window and press an arrow; it moves by one real pixel.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `surface_keys.rs`: the marker text `lumap surface` on the system's clipboard decides whether Ctrl+V means surfaces; `LabelSelectionState::load(ctx)` is read from egui's source, not compiled.
- `rename_row.rs`: a double-click asks for the focus in the same frame as the release; egui could take it away again, which would end the field at once.
- `shortcuts.rs`: Escape in a name field reaches `give_up_rename` only because egui drops the focus before the keys are read.
- `canvas_zoom.rs`: the buttons are drawn after the canvas's own click area and should win the click; nothing else was checked for lying in that corner (the magnifier).
- A new full-frame surface over another one now reaches 24 px past the right and bottom edge of the picture.
- `handles.rs`: rapid arrow presses on several selected surfaces are now one undo step (they were one each).
- Choosing another surface now lets go of a corner chosen on the one before.
- `+` and `=` both zoom in; a keyboard on which `+` arrives as another key was not considered.

## Left on the to-do

- Names apart from ids, *Paste surface here* for several surfaces, a small picture on each row of the list, and F2 in a narrow window.

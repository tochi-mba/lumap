# library-a-tile-does-what-you-expect

Written 2026-12-22, not built, not run. Only `rustfmt` has read the code.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/content.rs`: a click that is the rest of a double-click is
  ignored; `is_on`; `put_kind` taken out of `apply_to_all`, unchanged, so a new surface uses it too.
- `crates/lumap-app/src/editor/panels/steps/tile_drop.rs` (new): a tile over the canvas and let go there.
- `crates/lumap-app/src/editor/panels/steps/library_list.rs` (new): the name of every tile, as a list.
- `crates/lumap-app/src/editor/panels/steps/content_drop.rs`: `canvas_drop` hands over to `tile_drop.rs`; its
  own copy of the search for the surface under the pointer is gone; `own_content` taken out.
- `crates/lumap-app/src/editor/file_drop.rs`: `on_canvas` and `light_place` can be used by tiles.
- `crates/lumap-app/src/editor/canvas.rs`, `stage.rs`: `CanvasState::area`, where the canvas was drawn.
- `crates/lumap-app/src/editor/panels/command_palette.rs`, `command_palette/library.rs` (new): Ctrl+K.
- `crates/lumap-app/src/editor/panels/looks.rs`: `lay`, one look on one surface, taken out of `put_on`.
- `crates/lumap-app/src/editor/panels/steps/bundled_library.rs`: a double-click adds a film once.
- `crates/lumap-session/src/state/dropped.rs`: `Editor::put_on_new_surface`.
- `CHANGELOG.md`, `docs/design/library.md`, `docs/get-started/top-bar.md`. Site docs not regenerated: run
  `cargo xtask docs`.

## Tests written

`cargo nextest run -p lumap-app --all-features -E 'test(/library_press_tests/)'`

- `a_double_click_leaves_the_tile_on_and_a_later_click_takes_it_off`
- `a_press_without_the_pointer_is_never_the_rest_of_a_double_click` (second reading)
- `quick_clicks_on_two_tiles_are_two_presses` (second reading)
- `a_tile_let_go_on_empty_canvas_gets_a_surface_there_and_one_undo_takes_both_away`
- `in_the_stage_view_a_tile_goes_on_a_surface_or_makes_one`
- `a_tile_that_cannot_go_where_it_was_let_go_says_what_to_do`
- `ctrl_k_puts_on_a_look_a_light_and_a_file_by_name_and_leaves_on_what_is_on`
- `everything_ctrl_k_offers_from_the_library_has_a_tile_of_that_name_there`

`cargo nextest run -p lumap-session --all-features -E 'test(a_new_surface_that_nothing_goes_on)'`

- `a_new_surface_that_nothing_goes_on_is_not_made_and_a_live_show_makes_none`

Neighbours that touch the same code:
`cargo nextest run -p lumap-app --all-features -E 'test(/content|library|drop|palette|shortcut|room_fx|every_control|a11y|looks|borrow_ring|stage/)'`

## To check by hand in the app

1. Double-click a tile in the top row, slowly and quickly. It stays on, though *Take off the last library
   choice* comes in above and moves the tiles down. One click later takes it off.
2. Drag a look between two surfaces: the outline and the words by the pointer say a new surface; let go, and
   one `Ctrl+Z` takes surface and look away. The same in the Stage view.
3. Zoom the canvas in until the picture reaches under the Library, drag a tile a little and let go on the
   Library: nothing is made.
4. Drag *Hidden Strip Lights* onto empty canvas and read what it says. Drag *Screen or window* onto a surface:
   the picker opens (before, nothing happened).
5. In the whole-room view, let go on a surface and on bare wall.
6. `Ctrl+K`, type *halloween*: looks come up. Type a photo's name.
7. A film under *Included VJ loops*, double-clicked, is in the show once.

## To check on the real rig

- A tile let go in the Stage view appears on the right projector, at the place where it was let go.
- *Borrow a Colour* let go on empty canvas puts its ring up on the new surface.

## Least sure of

- That it compiles: names and signatures were read, not checked by the compiler.
- Pressing and releasing in one frame, as `double_click` in the tests does, counts as a click in egui 0.37.
- `egui::DragAndDrop` still holds the tile in the frame of the release when `canvas_drop` runs; the old code
  relied on it too.
- `CanvasState::area` and `FileDrop::canvas` hold the same rectangle. The second is set in `frame.rs`, which this
  change had to leave alone; one of them can go.
- With more lines in the palette a short query could bring another line to the top than before; it still shows the
  best forty. The tiles are left out until something is typed.
- *Included VJ loops* use egui's own double-click (0.3 s), the tiles 0.5 s.

## Left on the to-do

The words on a tile that is on, hearts, the first row of own and recent things, and the scanned room's edges in
Ctrl+K.

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run but `rustfmt --check` and
`scripts/todo.py check`, both clean.

Checked against the source: names, signatures, visibility and borrows of every changed file; the callers of what was
moved (`light_place`, `on_canvas`, `put_kind`, `own_content`, `lay`); the new modules' declarations; file lengths
(`content.rs` 990 of 1000, so the next change there has to split it); egui 0.37 and egui_kittest 0.37.

- **New surface.** `put_on_new_surface` goes through `edit_named`, with the shape from `new_surface_at` and the surface
  from `surface_for`, both shared with dropped files. A live show refuses it. It leaves Blackout alone, and *Borrow a
  Colour*'s ring refuses to go up in Blackout (`borrow_refused`).
- **A press and a release in one frame** are a click: `PointerState::begin_pass` keeps both events and `interact` walks
  them in order (egui `input_state/mod.rs`, `interaction.rs`). A frame without a time of its own is a quarter of a
  second in the harness, and the guard reads egui's input time, so tests can drive it.
- **Ctrl+K.** No existing test pins an order the new lines change (`shortcut_tests`, `ambient_tests`, `room_fx_tests`).
- **`library-warm-amber-has-two-names`** is right: `put_kind` looks for the id `Warm amber`, `Project::fresh_id` makes
  `Warmamber`, and `source_to_tile` compares with the name. A second press straight after the first does take it off.
- **`CanvasState::area`**: no smaller way without `frame.rs`, which owns the other copy; written on the to-do.

Fixed:

- The guard swallowed keyboard and screen-reader presses: a second Enter on a tile, and Enter on the next tile, within
  half a second. It now counts only clicks of the pointer (`content.rs`, `rest_of_a_double_click`). Two tests added,
  the second for quick clicks on two tiles.
- The double-click test clicked again before the tiles had moved; it now draws a frame between, with its own clock.
- A tile let go while a test pattern or a scan hides the picture made a surface nobody could see being made: refused,
  with the reason. A live show is refused before anything is lit up (`tile_drop.rs`, `refusal`).
- A room effect let go on the Library, over a zoomed picture that reaches under it, was put on (`content_drop.rs`,
  `drop_whole_room_effect`; older than this change).
- A test let go 4 points from the rail's edge, where the rail's width is saved; now 10.

Doubts:

- With Game Mode on, `yield_stage_for_content` after the edit (`tile_drop.rs`, `put_on_new`) turns it off as a step of
  its own, so the first Undo brings Game Mode back and the second takes the surface away. A tile let go on a surface
  has always done the same (`content.rs`, `apply_to_all`).
- `refusal` knows of a scan by `scan_pattern` only; other checks that hide the picture (`optical_scan_active`) are seen
  once the two rectangles are one.
- Ctrl+K also matches a line's sort, so "light" or "look" puts tiles above commands; on the to-do.

Not in the class that is never written first: no change to light limits, Blackout, live keys, saving, the undo code or
the show file.

Verdict: **ready to build**.

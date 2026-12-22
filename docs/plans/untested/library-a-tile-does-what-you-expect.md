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

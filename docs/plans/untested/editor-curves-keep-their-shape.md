# editor-curves-keep-their-shape

Written 2026-12-22. Not built and not run: only `rustfmt` and `scripts/todo.py check` were run.

What the to-do said, checked against the code: *Apply patches* did not flatten the curve all at
once. It used places read off the curve as control points, which pulls every bend in a little at
each press. The other three claims hold.

## Files changed

- `crates/lumap-core/src/warp/mod.rs`: `BezierMesh::resampled`.
- `crates/lumap-app/src/editor/panels/steps/surface_shape.rs`: *Apply patches* uses it, the two
  numbers load the chosen curve's size, the room-scan card in plain words.
- `crates/lumap-app/src/editor/handles.rs`, `handles_draw.rs`, `handles/sides.rs`: `shown` picks the
  handles that are drawn and can be grabbed; bend handles have names for a screen reader; the lines
  to bend handles are drawn for the chosen point only (they were on every surface).
- `crates/lumap-app/src/editor/canvas_menu.rs`: a right-click finds only handles that show.
- `crates/lumap-session/src/state/objects.rs`: the words of one undo step ("Move X by hand").
- `docs/design/bezier-mesh.md`, `docs/design/design-on-the-room.md`, `CHANGELOG.md`. Site docs not
  regenerated: run `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-core --all-features -E 'test(/a_finer_net_keeps|a_net_that_does_not_divide|a_net_of_no_size/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/a_curve_shows_its_points|a_right_click_finds_a_handle/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/only_the_chosen_point_of_a_curve|a_bend_handle_is_dragged_only/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/apply_patches_twice|the_steppers_open_at/)'`
- Changed for the new words: `room_view_badge_converts_to_quad_and_add_surface_defaults_to_current_projector`.
- Neighbours to run too: `cargo nextest run -p lumap-app --all-features -E 'test(/handle|canvas|curve|context_menu|bezier/)'`

## To check by hand in the app

- Bend a surface, pull its middle, ask for 4 x 4 and then 8 x 8: the picture does not move.
- On a 16 x 16 curve the points read as small dots, and a clicked point shows eight bend handles.
- Dots on a bright picture: big enough to see and to hit?
- Put content over the whole room, choose its surface, *Transform*: the card wraps in a narrow panel.

## To check on the real rig

- *Edit on the wall* draws with the same code, so the wall shows the dots and only the chosen
  point's bend handles. Nothing is drawn there that was not before, except that a dot replaces a
  square. Can the dots be seen from beside the wall?

## Least sure of

- The limit in `apply_patches_twice` (the picture may differ by 3 % of what the bend changes) is
  worked out on paper, not measured. The places on the surface are held to one pixel separately.
- That `press` in `handle_drag_tests.rs` counts as a click in the harness.
- From 2 x 2 to 3 x 3, or to fewer points, no net can keep the shape exactly, so the hover line says
  "fewer points follow it less closely" instead of only "The shape stays".
- After a curve, a four-corner surface's two numbers go back to 2 x 2 so that a 16 x 16 curve looked
  at before does not make the next *Bend it* 16 x 16.

## Left on the to-do

Nothing to write. It is open until the tests above pass and someone who did not write it has read it.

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
- From 2 x 2 to 3 x 3, or to fewer points, no net can keep the shape exactly, so the hover line says
  "fewer points follow it less closely" instead of only "The shape stays".
- After a curve, a four-corner surface's two numbers go back to 2 x 2 so that a 16 x 16 curve looked
  at before does not make the next *Bend it* 16 x 16.

## Left on the to-do

The camera and whole-room views still draw every bend handle (see the second reading). Otherwise
nothing to write: it is open until the tests above pass.

## Second reading

2026-12-22, by an agent that did not write it. Read against the source; nothing built, no test run.

Checked:

- The maths. A cubic through `a, b, c, d` at 0, 1/3, 2/3 and 1 has control points
  `(18b - 5a - 9c + 2d) / 6` and its mirror, which is what `bend_through` does, across and then down.
  A copy of `resampled` in Python on the core test's own mesh: 2 x 2 to 4 x 4 equals de Casteljau
  halving to 3e-16 on the top edge, and the 200 places differ by 1e-12 pixels (then 8 x 12: 1e-12;
  back to 2 x 2: 3e-15 on the points). The 1e-6 pixel and 1e-9 limits are safe. The old way moves that
  mesh 9 pixels, and the one in the UI test 15, so both tests fail without the change.
- The 3 % limit, which was a guess: a Python copy of the software renderer's triangle and sampling
  steps, without the projector's soft right edge, gives 0.8 % for the new way and 10 % for the old,
  the same at three source sizes. 3 % sits between them.
- Core coverage by reading: every line and both error returns of `resampled` are used by the tests.
- *Edit on the wall*: the same outline, white marks and line colour as before, and fewer of them. The
  names for a screen reader paint nothing. Lines to bend handles are gone from surfaces that are not
  chosen, from locked ones and while a cut-out is edited.
- On the projector canvas and in the output windows drawing, the pointer, clicks, drags and the
  right-click all use the list `shown` makes, so a hidden bend handle cannot be hit. Tab and the
  arrow keys use the whole list on purpose, and what Tab stops at shows.
- `FIT_NEEDS_SCAN` and its test are untouched. Names, types, imports, egui 0.37 and kittest 0.5 calls,
  every caller of `hit`, `tell` and `draw_wireframe`, file lengths, `rustfmt` (edition 2021).

Fixed:

- `docs/ordinary-names.txt`: *Already this size* and *Let me move it myself* added and *Convert to
  Quad* taken out; `cargo xtask check-site-docs` would have failed on all three.
- `press` in `handle_drag_tests.rs` was a copy of `click_at`: it is used instead.
- Where the 3 % comes from is said beside it; the `updated` day of `design-on-the-room.md`.

Doubts:

- `crates/lumap-app/src/editor/panels/steps/map_views.rs:672` (`draw_surface_view_handles`): seen from
  the camera, a seat or in the whole room, a curve still shows and takes hold of every bend handle, up
  to 2401. That view keeps no chosen point, so it is a change of its own. Until then the changelog and
  the guide are true of the projector's own view only.
- *Apply patches*, Undo and *Back to four corners* leave `HandleState::active` as a number in the old
  net, so another point is then the chosen one and the arrow keys move that. This was so before, but
  the bend handles now jump to it where it can be seen. Out of range it does nothing.
- `crates/lumap-app/src/editor/lab/editor_ops.rs:122` bends with the panel's two numbers, which now
  follow the last curve looked at: the lab's curve action can make a 16 x 16 curve after one was
  open in the inspector.
- `site/` is stale until `cargo xtask docs` is run.

Class: written-first is fine by what it does (it adds nothing on the wall and no save, undo or file
format changes; `objects.rs` only renames an undo step). It does touch drawing shared with the output
windows, so build it and look at *Edit on the wall* once before it lands.

Verdict: ready to build.
